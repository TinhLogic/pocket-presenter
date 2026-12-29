use crate::pptx_parser::parse_pptx_bytes;
use crate::types::{RawSlide, ScreenMode, SlideData, SlideShowLaunchMode};
use sha1::{Digest, Sha1};
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};
use tokio::process::Command;
use tokio::sync::Mutex;
use tokio::time::timeout;

#[derive(Debug, Clone)]
pub struct PowerPointLiveStatus {
    pub running: bool,
    pub has_presentation: bool,
    pub presentation_name: String,
    pub presentation_path: String,
    pub total_slides: usize,
    pub slide_show_active: bool,
    pub current_slide: usize,
    pub screen_mode: ScreenMode,
}

struct CachedDeckEntry {
    source_path: Option<PathBuf>,
    deck_id: String,
    slides: Vec<RawSlide>,
}

pub struct LoadedLiveDeck {
    pub deck_id: String,
    pub slides: Vec<SlideData>,
}

fn map_raw_slide_state(raw: &str, slide_show_active: bool) -> ScreenMode {
    if !slide_show_active {
        return ScreenMode::Editor;
    }
    let lower = raw.to_ascii_lowercase();
    if lower.contains("black") {
        ScreenMode::Black
    } else if lower.contains("white") {
        ScreenMode::White
    } else if lower.contains("paused") {
        ScreenMode::Paused
    } else {
        ScreenMode::Running
    }
}

fn normalize_presentation_path(raw_path: &str) -> String {
    let trimmed = raw_path.trim();
    #[cfg(target_os = "macos")]
    {
        if trimmed.is_empty() || trimmed.starts_with('/') {
            return trimmed.to_string();
        }
        if trimmed.contains(':') && !trimmed.starts_with("http") {
            if let Some(colon_idx) = trimmed.find(':') {
                let candidate = format!("/{}", trimmed[colon_idx + 1..].replace(':', "/"));
                if Path::new(&candidate).exists() {
                    return candidate;
                }
            }
        }
    }
    trimmed.to_string()
}

#[cfg(target_os = "macos")]
async fn is_powerpoint_process_running() -> bool {
    let fut = Command::new("pgrep")
        .arg("-x")
        .arg("Microsoft PowerPoint")
        .output();
    matches!(timeout(Duration::from_millis(1500), fut).await, Ok(Ok(out)) if out.status.success())
}

#[cfg(target_os = "macos")]
async fn run_applescript(script: &str, timeout_ms: u64) -> Result<String, String> {
    let fut = Command::new("osascript").arg("-e").arg(script).output();
    let out = timeout(Duration::from_millis(timeout_ms), fut)
        .await
        .map_err(|_| "APPLESCRIPT_TIMEOUT".to_string())?
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[cfg(target_os = "windows")]
async fn is_powerpoint_process_running() -> bool {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut cmd = Command::new("tasklist");
    cmd.args(["/FI", "IMAGENAME eq POWERPNT.EXE", "/NH", "/FO", "CSV"]);
    cmd.creation_flags(CREATE_NO_WINDOW);
    let fut = cmd.output();
    match timeout(Duration::from_millis(1500), fut).await {
        Ok(Ok(out)) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
            text.contains("powerpnt.exe")
        }
        _ => false,
    }
}

#[cfg(target_os = "windows")]
fn encode_powershell_utf16_base64(script: &str) -> String {
    use base64::{engine::general_purpose::STANDARD as BASE64_STANDARD, Engine as _};
    let utf16_bytes: Vec<u8> = script
        .encode_utf16()
        .flat_map(|u| u.to_le_bytes())
        .collect();
    BASE64_STANDARD.encode(utf16_bytes)
}

#[cfg(target_os = "windows")]
async fn run_powershell_com(script: &str, timeout_ms: u64) -> Result<String, String> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let full_script = format!(
        "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8\n{}",
        script
    );
    let encoded = encode_powershell_utf16_base64(&full_script);
    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-WindowStyle",
        "Hidden",
        "-EncodedCommand",
        &encoded,
    ]);
    cmd.creation_flags(CREATE_NO_WINDOW);
    let fut = cmd.output();
    let out = timeout(Duration::from_millis(timeout_ms), fut)
        .await
        .map_err(|_| "POWERSHELL_TIMEOUT".to_string())?
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[cfg(target_os = "windows")]
fn escape_ps_single_quoted(value: &str) -> String {
    value.replace('\'', "''")
}

pub struct MacPowerPointBridge {
    cached_deck: Mutex<Option<CachedDeckEntry>>,
}

impl MacPowerPointBridge {
    pub fn new(_cache_root: PathBuf) -> Self {
        Self {
            cached_deck: Mutex::new(None),
        }
    }

    pub async fn poll_status(&self) -> PowerPointLiveStatus {
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            return PowerPointLiveStatus {
                running: false,
                has_presentation: false,
                presentation_name: String::new(),
                presentation_path: String::new(),
                total_slides: 0,
                slide_show_active: false,
                current_slide: 1,
                screen_mode: ScreenMode::Standalone,
            };
        }

        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            if !is_powerpoint_process_running().await {
                return PowerPointLiveStatus {
                    running: false,
                    has_presentation: false,
                    presentation_name: String::new(),
                    presentation_path: String::new(),
                    total_slides: 0,
                    slide_show_active: false,
                    current_slide: 1,
                    screen_mode: ScreenMode::Standalone,
                };
            }

            #[cfg(target_os = "macos")]
            let out_result = {
                let script = r#"
tell application "Microsoft PowerPoint"
  if (count of presentations) is 0 then
    return "NO_DECK"
  end if
  set p to active presentation
  set pName to name of p
  set pPath to ""
  try
    set pPath to full name of p
  end try
  set totalCnt to count of slides of p
  set isShow to false
  set curPos to 1
  set stText to "editor"
  if (count of slide show windows) > 0 then
    set isShow to true
    try
      set ssv to slideshow view of slide show window 1
      set curPos to current show position of ssv
      set stText to (slide state of ssv) as text
    end try
  else if (count of document windows) > 0 then
    try
      set curPos to slide index of slide of view of active window
    end try
  end if
  set sep to character id 31
  return "OK" & sep & pName & sep & pPath & sep & (totalCnt as text) & sep & (isShow as text) & sep & (curPos as text) & sep & stText
end tell"#;
                run_applescript(script, 3000).await
            };

            #[cfg(target_os = "windows")]
            let out_result = {
                let script = r#"
try {
  $app = [System.Runtime.InteropServices.Marshal]::GetActiveObject("PowerPoint.Application")
} catch {
  Write-Output "NO_DECK"
  exit 0
}
if (-not $app -or $app.Presentations.Count -eq 0) {
  Write-Output "NO_DECK"
  exit 0
}
$p = $app.ActivePresentation
$pName = [string]$p.Name
$pPath = ""
try { $pPath = [string]$p.FullName } catch {}
$totalCnt = [int]$p.Slides.Count
$isShow = "false"
$curPos = 1
$stText = "editor"
if ($app.SlideShowWindows.Count -gt 0) {
  $isShow = "true"
  try {
    $ssv = $app.SlideShowWindows.Item(1).View
    $curPos = [int]$ssv.CurrentShowPosition
    $stateCode = [int]$ssv.State
    if ($stateCode -eq 3) { $stText = "black" }
    elseif ($stateCode -eq 4) { $stText = "white" }
    elseif ($stateCode -eq 2) { $stText = "paused" }
    else { $stText = "running" }
  } catch { $stText = "running" }
} elseif ($app.Windows.Count -gt 0) {
  try {
    $curPos = [int]$app.ActiveWindow.View.Slide.SlideIndex
  } catch {}
}
$sep = [string][char]31
Write-Output ("OK" + $sep + $pName + $sep + $pPath + $sep + $totalCnt + $sep + $isShow + $sep + $curPos + $sep + $stText)
"#;
                run_powershell_com(script, 3000).await
            };

            let Ok(out) = out_result else {
                return PowerPointLiveStatus {
                    running: true,
                    has_presentation: false,
                    presentation_name: String::new(),
                    presentation_path: String::new(),
                    total_slides: 0,
                    slide_show_active: false,
                    current_slide: 1,
                    screen_mode: ScreenMode::Editor,
                };
            };

            if out.is_empty() || out == "NO_DECK" {
                return PowerPointLiveStatus {
                    running: true,
                    has_presentation: false,
                    presentation_name: String::new(),
                    presentation_path: String::new(),
                    total_slides: 0,
                    slide_show_active: false,
                    current_slide: 1,
                    screen_mode: ScreenMode::Editor,
                };
            }

            let parts: Vec<&str> = out.split('\u{001f}').collect();
            if parts.first().copied() != Some("OK") {
                return PowerPointLiveStatus {
                    running: true,
                    has_presentation: false,
                    presentation_name: String::new(),
                    presentation_path: String::new(),
                    total_slides: 0,
                    slide_show_active: false,
                    current_slide: 1,
                    screen_mode: ScreenMode::Editor,
                };
            }

            let presentation_name = parts
                .get(1)
                .copied()
                .filter(|s| !s.is_empty())
                .unwrap_or("Untitled Presentation")
                .to_string();
            let presentation_path = normalize_presentation_path(parts.get(2).copied().unwrap_or(""));
            let total_slides = parts
                .get(3)
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(0);
            let slide_show_active = parts.get(4).copied() == Some("true");
            let raw_slide = parts
                .get(5)
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(1);
            let current_slide = if total_slides > 0 {
                raw_slide.clamp(1, total_slides)
            } else {
                1
            };
            let screen_mode = map_raw_slide_state(parts.get(6).copied().unwrap_or(""), slide_show_active);

            PowerPointLiveStatus {
                running: true,
                has_presentation: total_slides > 0,
                presentation_name,
                presentation_path,
                total_slides,
                slide_show_active,
                current_slide,
                screen_mode,
            }
        }
    }

    /// Tệp .pptx trên đĩa ứng với deck đang mở, nếu tìm được.
    pub async fn deck_source_path(&self, deck_id: &str) -> Option<PathBuf> {
        let guard = self.cached_deck.lock().await;
        guard
            .as_ref()
            .filter(|c| c.deck_id == deck_id)
            .and_then(|c| c.source_path.clone())
    }

    pub async fn ensure_deck_loaded(
        &self,
        status: &PowerPointLiveStatus,
        fallback_file_path: Option<&Path>,
    ) -> LoadedLiveDeck {
        let mut resolved_pptx: Option<PathBuf> = None;
        if !status.presentation_path.is_empty()
            && status.presentation_path.to_ascii_lowercase().ends_with(".pptx")
            && Path::new(&status.presentation_path).exists()
        {
            resolved_pptx = Some(PathBuf::from(&status.presentation_path));
        } else if let Some(fb) = fallback_file_path {
            if fb.exists()
                && fb
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .ends_with(".pptx")
            {
                let clean_live = status
                    .presentation_name
                    .trim_end_matches(".pptx")
                    .trim()
                    .to_lowercase();
                let clean_fb = fb
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                if !clean_fb.is_empty()
                    && (clean_live == clean_fb
                        || clean_live.contains(&clean_fb)
                        || clean_fb.contains(&clean_live))
                {
                    resolved_pptx = Some(fb.to_path_buf());
                }
            }
        }

        let mtime_ms = resolved_pptx
            .as_ref()
            .and_then(|p| std::fs::metadata(p).ok())
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        let identity_key = if let Some(ref p) = resolved_pptx {
            format!("{}:{}:{}", p.display(), mtime_ms, status.total_slides)
        } else {
            format!("ram:{}:{}", status.presentation_name, status.total_slides)
        };

        let mut sha = Sha1::new();
        sha.update(identity_key.as_bytes());
        let hash_hex: String = sha
            .finalize()
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect();
        let deck_id = format!("ppt-{}", &hash_hex[..10]);

        let mut guard = self.cached_deck.lock().await;
        let need_reload = guard
            .as_ref()
            .map(|c| c.deck_id != deck_id)
            .unwrap_or(true);

        if need_reload {
            let mut raw_slides = Vec::new();
            if let Some(ref p) = resolved_pptx {
                if let Ok(bytes) = tokio::fs::read(p).await {
                    if let Ok(parsed) = parse_pptx_bytes(&bytes) {
                        raw_slides = parsed;
                    }
                }
            }
            if raw_slides.is_empty() {
                raw_slides = self
                    .extract_slides_via_applescript(status.total_slides)
                    .await;
            }
            *guard = Some(CachedDeckEntry {
                source_path: resolved_pptx,
                deck_id: deck_id.clone(),
                slides: raw_slides,
            });
        }

        let entry = guard.as_ref().unwrap();
        let slides = entry
            .slides
            .iter()
            .map(|s| SlideData {
                index: s.index,
                title: s.title.clone(),
                body_lines: s.body_lines.clone(),
                notes: s.notes.clone(),
                preview_url: format!("/api/slides/{}/{}.svg", entry.deck_id, s.index),
            })
            .collect();

        LoadedLiveDeck {
            deck_id: entry.deck_id.clone(),
            slides,
        }
    }

    async fn extract_slides_via_applescript(&self, expected_count: usize) -> Vec<RawSlide> {
        let fallback = || {
            (0..expected_count)
                .map(|idx| RawSlide {
                    index: idx + 1,
                    title: format!("Slide {}", idx + 1),
                    body_lines: Vec::new(),
                    notes: String::new(),
                })
                .collect::<Vec<_>>()
        };

        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            return fallback();
        }

        #[cfg(target_os = "macos")]
        let raw_res = {
            let script = r#"
tell application "Microsoft PowerPoint"
  if (count of presentations) is 0 then return ""
  set p to active presentation
  set slideCnt to count of slides of p
  set recSep to character id 30
  set fldSep to character id 31
  set outList to ""
  repeat with i from 1 to slideCnt
    set s to slide i of p
    set slideTitle to ""
    set bodyAcc to ""
    repeat with shp in shapes of s
      if has text frame of shp then
        if has text of text frame of shp then
          set txt to content of text range of text frame of shp
          if slideTitle is "" then
            set slideTitle to txt
          else
            set bodyAcc to bodyAcc & txt & linefeed
          end if
        end if
      end if
    end repeat
    set noteAcc to ""
    try
      set np to notes page of s
      repeat with nshp in shapes of np
        if has text frame of nshp then
          if has text of text frame of nshp then
            set ntxt to content of text range of text frame of nshp
            if ntxt is not (i as text) then
              set noteAcc to noteAcc & ntxt & linefeed
            end if
          end if
        end if
      end repeat
    end try
    set outList to outList & (i as text) & fldSep & slideTitle & fldSep & bodyAcc & fldSep & noteAcc & recSep
  end repeat
  return outList
end tell"#;
            run_applescript(script, 10000).await
        };

        #[cfg(target_os = "windows")]
        let raw_res = {
            let script = r#"
try {
  $app = [System.Runtime.InteropServices.Marshal]::GetActiveObject("PowerPoint.Application")
} catch {
  exit 0
}
if (-not $app -or $app.Presentations.Count -eq 0) { exit 0 }
$p = $app.ActivePresentation
$slideCnt = [int]$p.Slides.Count
$recSep = [string][char]30
$fldSep = [string][char]31
$sb = New-Object System.Text.StringBuilder
for ($i = 1; $i -le $slideCnt; $i++) {
  $s = $p.Slides.Item($i)
  $slideTitle = ""
  $bodyAcc = ""
  foreach ($shp in $s.Shapes) {
    try {
      if (([int]$shp.HasTextFrame) -ne 0 -and ([int]$shp.TextFrame.HasText) -ne 0) {
        $txt = [string]$shp.TextFrame.TextRange.Text
        if ($slideTitle -eq "") { $slideTitle = $txt }
        else { $bodyAcc += $txt + "`n" }
      }
    } catch {}
  }
  $noteAcc = ""
  try {
    $np = $s.NotesPage
    foreach ($nshp in $np.Shapes) {
      try {
        if (([int]$nshp.HasTextFrame) -ne 0 -and ([int]$nshp.TextFrame.HasText) -ne 0) {
          $ntxt = [string]$nshp.TextFrame.TextRange.Text
          if ($ntxt.Trim() -ne [string]$i) {
            $noteAcc += $ntxt + "`n"
          }
        }
      } catch {}
    }
  } catch {}
  [void]$sb.Append(([string]$i) + $fldSep + $slideTitle + $fldSep + $bodyAcc + $fldSep + $noteAcc + $recSep)
}
Write-Output $sb.ToString()
"#;
            run_powershell_com(script, 10000).await
        };

        let Ok(raw) = raw_res else {
            return fallback();
        };
        if raw.is_empty() {
            return fallback();
        }

        raw.split('\u{001e}')
            .filter(|r| !r.trim().is_empty())
            .enumerate()
            .map(|(idx, rec)| {
                let fields: Vec<&str> = rec.split('\u{001f}').collect();
                let index = fields
                    .first()
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(idx + 1);
                let title_raw = fields
                    .get(1)
                    .copied()
                    .unwrap_or("")
                    .replace('\r', "\n")
                    .trim()
                    .to_string();
                let title = if title_raw.is_empty() {
                    format!("Slide {}", index)
                } else {
                    title_raw
                };
                let body_lines = fields
                    .get(2)
                    .copied()
                    .unwrap_or("")
                    .replace('\r', "\n")
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .take(6)
                    .map(ToString::to_string)
                    .collect();
                let notes = fields
                    .get(3)
                    .copied()
                    .unwrap_or("")
                    .replace('\r', "\n")
                    .trim()
                    .to_string();
                RawSlide {
                    index,
                    title,
                    body_lines,
                    notes,
                }
            })
            .collect()
    }

    pub async fn next_slide(&self) {
        #[cfg(target_os = "macos")]
        {
            let script = r#"
tell application "Microsoft PowerPoint"
  if (count of slide show windows) > 0 then
    go to next slide (slideshow view of slide show window 1)
  else if (count of document windows) > 0 and (count of presentations) > 0 then
    set totalCnt to count of slides of active presentation
    set curIdx to slide index of slide of view of active window
    if curIdx < totalCnt then
      go to slide (view of active window) number (curIdx + 1)
    end if
  end if
end tell"#;
            let _ = run_applescript(script, 3000).await;
        }
        #[cfg(target_os = "windows")]
        {
            let script = r#"
try {
  $app = [System.Runtime.InteropServices.Marshal]::GetActiveObject("PowerPoint.Application")
  if ($app.SlideShowWindows.Count -gt 0) {
    $app.SlideShowWindows.Item(1).View.Next()
  } elseif ($app.Windows.Count -gt 0 -and $app.Presentations.Count -gt 0) {
    $total = [int]$app.ActivePresentation.Slides.Count
    $cur = [int]$app.ActiveWindow.View.Slide.SlideIndex
    if ($cur -lt $total) { $app.ActiveWindow.View.GotoSlide($cur + 1) }
  }
} catch {}
"#;
            let _ = run_powershell_com(script, 3000).await;
        }
    }

    pub async fn prev_slide(&self) {
        #[cfg(target_os = "macos")]
        {
            let script = r#"
tell application "Microsoft PowerPoint"
  if (count of slide show windows) > 0 then
    go to previous slide (slideshow view of slide show window 1)
  else if (count of document windows) > 0 then
    set curIdx to slide index of slide of view of active window
    if curIdx > 1 then
      go to slide (view of active window) number (curIdx - 1)
    end if
  end if
end tell"#;
            let _ = run_applescript(script, 3000).await;
        }
        #[cfg(target_os = "windows")]
        {
            let script = r#"
try {
  $app = [System.Runtime.InteropServices.Marshal]::GetActiveObject("PowerPoint.Application")
  if ($app.SlideShowWindows.Count -gt 0) {
    $app.SlideShowWindows.Item(1).View.Previous()
  } elseif ($app.Windows.Count -gt 0) {
    $cur = [int]$app.ActiveWindow.View.Slide.SlideIndex
    if ($cur -gt 1) { $app.ActiveWindow.View.GotoSlide($cur - 1) }
  }
} catch {}
"#;
            let _ = run_powershell_com(script, 3000).await;
        }
    }

    pub async fn goto_slide(&self, target_slide: usize) {
        let safe_target = target_slide.max(1);
        #[cfg(target_os = "macos")]
        {
            let script = format!(
                r#"
tell application "Microsoft PowerPoint"
  if (count of presentations) is 0 then return
  set totalCnt to count of slides of active presentation
  set targetNum to {safe_target}
  if targetNum > totalCnt then set targetNum to totalCnt
  if (count of slide show windows) > 0 then
    set ssv to slideshow view of slide show window 1
    if targetNum is 1 then
      go to first slide ssv
    else if targetNum is totalCnt then
      go to last slide ssv
    else
      repeat with guardStep from 1 to 250
        set curPos to current show position of ssv
        if curPos is targetNum then exit repeat
        if curPos < targetNum then
          go to next slide ssv
        else
          go to previous slide ssv
        end if
      end repeat
    end if
  end if
  if (count of document windows) > 0 then
    try
      go to slide (view of active window) number targetNum
    end try
  end if
end tell"#
            );
            let _ = run_applescript(&script, 6000).await;
        }
        #[cfg(target_os = "windows")]
        {
            let script = format!(
                r#"
try {{
  $app = [System.Runtime.InteropServices.Marshal]::GetActiveObject("PowerPoint.Application")
  if ($app.Presentations.Count -eq 0) {{ exit 0 }}
  $total = [int]$app.ActivePresentation.Slides.Count
  $targetNum = [Math]::Min({safe_target}, [Math]::Max(1, $total))
  if ($app.SlideShowWindows.Count -gt 0) {{
    $app.SlideShowWindows.Item(1).View.GotoSlide($targetNum)
  }}
  if ($app.Windows.Count -gt 0) {{
    try {{ $app.ActiveWindow.View.GotoSlide($targetNum) }} catch {{}}
  }}
}} catch {{}}
"#
            );
            let _ = run_powershell_com(&script, 5000).await;
        }
    }

    pub async fn toggle_screen_state(&self, black: bool) {
        #[cfg(target_os = "macos")]
        {
            let (enum_val, match_word) = if black {
                ("slide show state black screen", "black")
            } else {
                ("slide show state white screen", "white")
            };
            let script = format!(
                r#"
tell application "Microsoft PowerPoint"
  if (count of slide show windows) > 0 then
    set ssv to slideshow view of slide show window 1
    set stText to ((slide state of ssv) as text)
    if stText contains "{match_word}" then
      set slide state of ssv to slide show state running
    else
      set slide state of ssv to {enum_val}
    end if
  end if
end tell"#
            );
            let _ = run_applescript(&script, 3000).await;
        }
        #[cfg(target_os = "windows")]
        {
            // PpSlideShowState: 1=ppSlideShowRunning, 3=ppSlideShowBlackScreen, 4=ppSlideShowWhiteScreen
            let target_code = if black { 3 } else { 4 };
            let script = format!(
                r#"
try {{
  $app = [System.Runtime.InteropServices.Marshal]::GetActiveObject("PowerPoint.Application")
  if ($app.SlideShowWindows.Count -gt 0) {{
    $ssv = $app.SlideShowWindows.Item(1).View
    if ([int]$ssv.State -eq {target_code}) {{
      $ssv.State = 1
    }} else {{
      $ssv.State = {target_code}
    }}
  }}
}} catch {{}}
"#
            );
            let _ = run_powershell_com(&script, 3000).await;
        }
    }

    pub async fn start_slide_show(&self, mode: SlideShowLaunchMode, start_slide: usize) {
        #[cfg(target_os = "macos")]
        {
            let show_type = match mode {
                SlideShowLaunchMode::Window => "slide show type window",
                SlideShowLaunchMode::Fullscreen => "slide show type speaker",
            };
            let script = format!(
                r#"
tell application "Microsoft PowerPoint"
  activate
  if (count of presentations) > 0 then
    if (count of slide show windows) is 0 then
      set sss to slide show settings of active presentation
      set show type of sss to {show_type}
      run slide show sss
      repeat 25 times
        if (count of slide show windows) > 0 then exit repeat
        delay 0.1
      end repeat
    end if
  end if
end tell"#
            );
            let _ = run_applescript(&script, 8000).await;
        }
        #[cfg(target_os = "windows")]
        {
            // PpSlideShowType: 1=ppShowTypeSpeaker (Fullscreen), 2=ppShowTypeWindow (Window)
            let show_type = match mode {
                SlideShowLaunchMode::Window => 2,
                SlideShowLaunchMode::Fullscreen => 1,
            };
            let script = format!(
                r#"
try {{
  $app = [System.Runtime.InteropServices.Marshal]::GetActiveObject("PowerPoint.Application")
  if ($app.Presentations.Count -gt 0 -and $app.SlideShowWindows.Count -eq 0) {{
    $sss = $app.ActivePresentation.SlideShowSettings
    $sss.ShowType = {show_type}
    $null = $sss.Run()
    for ($k = 0; $k -lt 25; $k++) {{
      if ($app.SlideShowWindows.Count -gt 0) {{ break }}
      Start-Sleep -Milliseconds 100
    }}
  }}
}} catch {{}}
"#
            );
            let _ = run_powershell_com(&script, 8000).await;
        }
        if start_slide > 1 {
            self.goto_slide(start_slide).await;
        }
    }

    pub async fn open_file_and_start_slide_show(
        &self,
        file_path: &Path,
        start_slide: usize,
        mode: SlideShowLaunchMode,
    ) -> bool {
        if !file_path.exists() {
            return false;
        }
        #[cfg(target_os = "macos")]
        {
            let _ = Command::new("open")
                .arg("-a")
                .arg("Microsoft PowerPoint")
                .arg(file_path)
                .status()
                .await;
        }
        #[cfg(target_os = "windows")]
        {
            let abs_path = std::fs::canonicalize(file_path)
                .unwrap_or_else(|_| file_path.to_path_buf())
                .to_string_lossy()
                .trim_start_matches(r"\\?\")
                .to_string();
            let escaped = escape_ps_single_quoted(&abs_path);
            let script = format!(
                r#"
$app = $null
try {{
  $app = [System.Runtime.InteropServices.Marshal]::GetActiveObject("PowerPoint.Application")
}} catch {{
  $app = New-Object -ComObject PowerPoint.Application
}}
if ($app) {{
  $app.Visible = -1
  $null = $app.Presentations.Open('{escaped}', 0, 0, -1)
}}
"#
            );
            let _ = run_powershell_com(&script, 12000).await;
        }

        let mut ready = false;
        for _ in 0..32 {
            tokio::time::sleep(Duration::from_millis(320)).await;
            let st = self.poll_status().await;
            if st.running && st.has_presentation {
                ready = true;
                break;
            }
        }
        if !ready {
            return false;
        }
        self.start_slide_show(mode, start_slide).await;
        true
    }

    pub async fn exit_slide_show(&self) {
        #[cfg(target_os = "macos")]
        {
            let script = r#"
tell application "Microsoft PowerPoint"
  if (count of slide show windows) > 0 then
    exit slide show (slideshow view of slide show window 1)
  end if
end tell"#;
            let _ = run_applescript(script, 3000).await;
        }
        #[cfg(target_os = "windows")]
        {
            let script = r#"
try {
  $app = [System.Runtime.InteropServices.Marshal]::GetActiveObject("PowerPoint.Application")
  if ($app.SlideShowWindows.Count -gt 0) {
    $app.SlideShowWindows.Item(1).View.Exit()
  }
} catch {}
"#;
            let _ = run_powershell_com(script, 3000).await;
        }
    }
}
