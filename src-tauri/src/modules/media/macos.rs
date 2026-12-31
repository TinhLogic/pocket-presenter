//! Spotify, Apple Music và tab trình duyệt trên macOS qua AppleScript.
//!
//! Mỗi ứng dụng có script riêng và chỉ chạy khi ứng dụng đó đang mở: AppleScript không biên dịch
//! được lệnh của ứng dụng chưa cài, và `tell` tới ứng dụng đang tắt sẽ tự mở nó lên.

use super::{Artwork, Reading, Sample};
use crate::types::{MediaAction, MediaIssue, MediaIssueKind, PlaybackStatus};
use serde::Deserialize;
use std::{collections::HashSet, time::Duration};
use tokio::{process::Command, time::timeout};

const FIELD: char = '\u{1f}';
const ROW: char = '\u{1e}';
const SCRIPT_TIMEOUT: Duration = Duration::from_secs(4);
/// Hỏi nhiều tab hơn mức này sẽ chậm mà hiếm khi cần.
const MAX_PROBED_TABS: usize = 4;

const TAB_JS: &str = include_str!("browser_tab.js");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum App {
    Spotify,
    Music,
    Chrome,
    Safari,
}

impl App {
    const ALL: [App; 4] = [App::Spotify, App::Music, App::Chrome, App::Safari];

    fn process_name(self) -> &'static str {
        match self {
            App::Spotify => "Spotify",
            App::Music => "Music",
            App::Chrome => "Google Chrome",
            App::Safari => "Safari",
        }
    }

    fn label(self) -> &'static str {
        match self {
            App::Spotify => "Spotify",
            App::Music => "Apple Music",
            App::Chrome => "Chrome",
            App::Safari => "Safari",
        }
    }
}

/// Cửa sổ và tab. Chrome dùng mã tab, Safari dùng thứ tự tab trong cửa sổ.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TabRef {
    window: String,
    tab: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Target {
    app: App,
    tab: Option<TabRef>,
}

struct Found {
    target: Target,
    sample: Sample,
}

#[derive(Default)]
pub(super) struct Player {
    current: Option<Target>,
    /// macOS chưa cho app giả lập phím media.
    media_keys_denied: bool,
}

impl Player {
    pub async fn read(&mut self) -> Reading {
        let (running, volume) = tokio::join!(running_processes(), read_volume());

        // Hỏi trình phát đang dùng trước: nó còn phát thì không cần làm phiền các ứng dụng khác
        let previous = self.current.as_ref().map(|t| t.app);
        let mut order = App::ALL.to_vec();
        order.sort_by_key(|app| Some(*app) != previous);

        let mut issue = None;
        let mut best: Option<Found> = None;
        for app in order {
            if !running.contains(app.process_name()) {
                continue;
            }
            let found = match self.read_app(app, &mut issue).await {
                Ok(found) => found,
                Err(e) => {
                    if e.is_permission_denied() {
                        issue.get_or_insert(MediaIssue {
                            kind: MediaIssueKind::Automation,
                            app: app.label().to_string(),
                        });
                    }
                    None
                }
            };
            let Some(found) = found else { continue };
            if found.sample.status == PlaybackStatus::Playing {
                best = Some(found);
                break;
            }
            best.get_or_insert(found);
        }

        if self.media_keys_denied && issue.is_none() {
            issue = Some(MediaIssue {
                kind: MediaIssueKind::Accessibility,
                app: String::new(),
            });
        }
        self.current = best.as_ref().map(|f| f.target.clone());
        Reading {
            sample: best.map(|f| f.sample),
            volume,
            issue,
        }
    }

    async fn read_app(
        &self,
        app: App,
        issue: &mut Option<MediaIssue>,
    ) -> Result<Option<Found>, ScriptError> {
        match app {
            App::Spotify => {
                let out = run_script(SPOTIFY_READ, &[]).await?;
                Ok(parse_player_row(app, &out))
            }
            App::Music => {
                let out = run_script(MUSIC_READ, &[]).await?;
                Ok(parse_player_row(app, &out))
            }
            App::Chrome | App::Safari => self.read_browser(app, issue).await,
        }
    }

    async fn read_browser(
        &self,
        app: App,
        issue: &mut Option<MediaIssue>,
    ) -> Result<Option<Found>, ScriptError> {
        let list_script = if app == App::Chrome {
            CHROME_TABS
        } else {
            SAFARI_TABS
        };
        let previous = self
            .current
            .as_ref()
            .filter(|t| t.app == app)
            .and_then(|t| t.tab.as_ref());
        let tabs = pick_media_tabs(&run_script(list_script, &[]).await?, previous);
        if tabs.is_empty() {
            return Ok(None);
        }

        let js = format!("{}('read')", TAB_JS.trim_end());
        let replies = self.run_in_tabs(app, &js, &tabs).await?;
        // Danh sách tab đọc được mà tab nào cũng từ chối JavaScript: người dùng chưa bật quyền đó.
        // Không dò theo câu báo lỗi vì nội dung thay đổi theo ngôn ngữ của trình duyệt.
        if replies.iter().all(Option::is_none) {
            issue.get_or_insert(MediaIssue {
                kind: MediaIssueKind::BrowserJavascript,
                app: app.label().to_string(),
            });
            let tab = &tabs[0];
            return Ok(Some(Found {
                target: Target {
                    app,
                    tab: Some(tab.reference.clone()),
                },
                sample: Sample {
                    source: app.label().to_string(),
                    status: PlaybackStatus::Unknown,
                    title: clean_tab_title(&tab.title),
                    artist: String::new(),
                    album: String::new(),
                    position_ms: None,
                    duration_ms: None,
                    artwork: youtube_thumbnail_url(&tab.url)
                        .map(Artwork::Url)
                        .unwrap_or(Artwork::None),
                },
            }));
        }

        let mut best: Option<Found> = None;
        for (tab, reply) in tabs.iter().zip(replies) {
            let Some(mut sample) = reply.and_then(|r| parse_tab_reply(app, &tab.title, &r)) else {
                continue;
            };
            if sample.artwork == Artwork::None {
                if let Some(url) = youtube_thumbnail_url(&tab.url) {
                    sample.artwork = Artwork::Url(url);
                }
            }
            let found = Found {
                target: Target {
                    app,
                    tab: Some(tab.reference.clone()),
                },
                sample,
            };
            if found.sample.status == PlaybackStatus::Playing {
                return Ok(Some(found));
            }
            best.get_or_insert(found);
        }
        Ok(best)
    }

    /// Chạy một đoạn JavaScript trong các tab. Tab nào không chạy được thì trả `None`.
    async fn run_in_tabs(
        &self,
        app: App,
        js: &str,
        tabs: &[Tab],
    ) -> Result<Vec<Option<String>>, ScriptError> {
        let script = if app == App::Chrome {
            CHROME_RUN_JS
        } else {
            SAFARI_RUN_JS
        };
        let mut args = vec![js];
        for tab in tabs {
            args.push(&tab.reference.window);
            args.push(&tab.reference.tab);
        }
        let out = run_script(script, &args).await?;
        Ok(parse_js_replies(&out, tabs.len()))
    }

    pub async fn act(&mut self, action: MediaAction) {
        if let MediaAction::MediaVolume { percent } = action {
            let level = percent.min(100).to_string();
            let _ = run_script(SET_VOLUME, &[&level]).await;
            return;
        }
        let handled = match self.current.clone() {
            Some(Target {
                app: app @ (App::Spotify | App::Music),
                ..
            }) => {
                self.act_on_player(app, action).await;
                true
            }
            Some(Target {
                app,
                tab: Some(tab),
            }) => self.act_on_tab(app, tab, action).await,
            _ => false,
        };
        if !handled {
            self.press_media_key(action).await;
        }
    }

    async fn act_on_player(&self, app: App, action: MediaAction) {
        let body = match action {
            MediaAction::MediaPlayPause => "playpause".to_string(),
            MediaAction::MediaNext => "next track".to_string(),
            MediaAction::MediaPrev => "previous track".to_string(),
            MediaAction::MediaSeek { position_ms } => {
                format!("set player position to {}", position_ms / 1000)
            }
            MediaAction::MediaSeekRelative { delta_seconds } => format!(
                "set targetPos to (player position) + ({delta_seconds})\n  if targetPos < 0 then set targetPos to 0\n  set player position to targetPos"
            ),
            MediaAction::MediaVolume { .. } => return,
        };
        let script = format!(
            "tell application \"{}\"\n  {body}\nend tell",
            app.process_name()
        );
        let _ = run_script(&script, &[]).await;
    }

    async fn act_on_tab(&self, app: App, reference: TabRef, action: MediaAction) -> bool {
        let call = match action {
            MediaAction::MediaPlayPause => "('toggle')".to_string(),
            MediaAction::MediaNext => "('next')".to_string(),
            MediaAction::MediaPrev => "('prev')".to_string(),
            MediaAction::MediaSeek { position_ms } => {
                format!("('seek', {})", position_ms as f64 / 1000.0)
            }
            MediaAction::MediaSeekRelative { delta_seconds } => {
                format!("('seekBy', {delta_seconds})")
            }
            MediaAction::MediaVolume { .. } => return true,
        };
        let js = format!("{}{call}", TAB_JS.trim_end());
        let tab = Tab {
            reference,
            url: String::new(),
            title: String::new(),
        };
        matches!(
            self.run_in_tabs(app, &js, &[tab]).await.as_deref(),
            Ok([Some(reply)]) if reply == "ok"
        )
    }

    async fn press_media_key(&mut self, action: MediaAction) {
        // Mã phím NX_KEYTYPE_* trong IOKit/hidsystem/ev_keymap.h
        let key = match action {
            MediaAction::MediaPlayPause => "16",
            MediaAction::MediaNext => "17",
            MediaAction::MediaPrev => "18",
            MediaAction::MediaSeek { .. }
            | MediaAction::MediaSeekRelative { .. }
            | MediaAction::MediaVolume { .. } => return,
        };
        let reply = run_osascript(&["-l", "JavaScript", "-e", PRESS_MEDIA_KEY, key]).await;
        if let Ok(reply) = reply {
            self.media_keys_denied = reply == "denied";
        }
    }

    pub async fn load_artwork(&mut self) -> Option<Vec<u8>> {
        if self.current.as_ref()?.app != App::Music {
            return None;
        }
        decode_applescript_data(&run_script(MUSIC_ARTWORK, &[]).await.ok()?)
    }
}

const SPOTIFY_READ: &str = r#"
tell application "Spotify"
  if player state is playing then
    set playState to "playing"
  else if player state is paused then
    set playState to "paused"
  else
    return ""
  end if
  try
    set t to current track
  on error
    return ""
  end try
  set sep to character id 31
  return playState & sep & (name of t) & sep & (artist of t) & sep & (album of t) & sep & (player position as text) & sep & (((duration of t) / 1000) as text) & sep & (artwork url of t)
end tell
"#;

const MUSIC_READ: &str = r#"
tell application "Music"
  if player state is playing then
    set playState to "playing"
  else if player state is paused then
    set playState to "paused"
  else
    return ""
  end if
  try
    set t to current track
    set trackName to name of t
  on error
    return ""
  end try
  set art to ""
  try
    if (count of artworks of t) > 0 then set art to "player"
  end try
  set dur to ""
  try
    set dur to (duration of t) as text
  end try
  set sep to character id 31
  return playState & sep & trackName & sep & (artist of t) & sep & (album of t) & sep & (player position as text) & sep & dur & sep & art
end tell
"#;

const MUSIC_ARTWORK: &str =
    r#"tell application "Music" to get raw data of artwork 1 of current track"#;

// Bỏ qua cửa sổ ẩn danh: màn hình phụ thường đặt ở chỗ người khác nhìn thấy
const CHROME_TABS: &str = r#"
set fieldSep to character id 31
set rowSep to character id 30
set out to ""
tell application "Google Chrome"
  repeat with w in windows
    try
      if mode of w is not "incognito" then
        set wid to id of w as text
        set activeId to id of active tab of w as text
        set tabIds to id of tabs of w
        set tabUrls to URL of tabs of w
        set tabTitles to title of tabs of w
        repeat with i from 1 to count of tabIds
          try
            set u to item i of tabUrls
            if u is not missing value then
              set tid to item i of tabIds as text
              set t to item i of tabTitles
              if t is missing value then set t to ""
              set out to out & wid & fieldSep & tid & fieldSep & (tid is activeId) & fieldSep & (u as text) & fieldSep & (t as text) & rowSep
            end if
          end try
        end repeat
      end if
    end try
  end repeat
end tell
return out
"#;

const SAFARI_TABS: &str = r#"
set fieldSep to character id 31
set rowSep to character id 30
set out to ""
tell application "Safari"
  repeat with w in windows
    try
      set wid to id of w as text
      set activeIdx to index of current tab of w
      set tabUrls to URL of tabs of w
      set tabTitles to name of tabs of w
      repeat with i from 1 to count of tabUrls
        try
          set u to item i of tabUrls
          if u is not missing value then
            set t to item i of tabTitles
            if t is missing value then set t to ""
            set out to out & wid & fieldSep & i & fieldSep & (i is activeIdx) & fieldSep & (u as text) & fieldSep & (t as text) & rowSep
          end if
        end try
      end repeat
    end try
  end repeat
end tell
return out
"#;

const CHROME_RUN_JS: &str = r#"
on run argv
  set js to item 1 of argv
  set rowSep to character id 30
  set out to ""
  repeat with i from 2 to (count of argv) by 2
    set widRaw to item i of argv
    set tidRaw to item (i + 1) of argv
    try
      set wid to widRaw as integer
    on error
      set wid to widRaw
    end try
    try
      set tid to tidRaw as integer
    on error
      set tid to tidRaw
    end try
    try
      with timeout of 2 seconds
        tell application "Google Chrome"
          set reply to execute (first tab of (first window whose id is wid) whose id is tid) javascript js
        end tell
      end timeout
      set out to out & "+" & reply & rowSep
    on error
      set out to out & "-" & rowSep
    end try
  end repeat
  return out
end run
"#;

const SAFARI_RUN_JS: &str = r#"
on run argv
  set js to item 1 of argv
  set rowSep to character id 30
  set out to ""
  repeat with i from 2 to (count of argv) by 2
    set wid to (item i of argv) as integer
    set idx to (item (i + 1) of argv) as integer
    try
      with timeout of 2 seconds
        tell application "Safari"
          set reply to do JavaScript js in tab idx of window id wid
        end tell
      end timeout
      set out to out & "+" & reply & rowSep
    on error
      set out to out & "-" & rowSep
    end try
  end repeat
  return out
end run
"#;

const SET_VOLUME: &str = r#"
on run argv
  set volume output volume ((item 1 of argv) as integer)
end run
"#;

// Giả lập phím media trên bàn phím. macOS lặng lẽ bỏ qua nếu app chưa có quyền Trợ năng
// (Accessibility), nên phải hỏi trước để báo lại cho người dùng.
const PRESS_MEDIA_KEY: &str = r#"
ObjC.import('AppKit');
ObjC.import('CoreGraphics');
ObjC.bindFunction('CGPreflightPostEventAccess', ['bool', []]);
ObjC.bindFunction('CGRequestPostEventAccess', ['bool', []]);
function run(argv) {
  if (!$.CGPreflightPostEventAccess()) {
    $.CGRequestPostEventAccess();
    return 'denied';
  }
  const key = Number(argv[0]);
  for (const state of [0xa, 0xb]) {
    const event = $.NSEvent.otherEventWithTypeLocationModifierFlagsTimestampWindowNumberContextSubtypeData1Data2(
      14, { x: 0, y: 0 }, state << 8, 0, 0, $(), 8, (key << 16) | (state << 8), -1
    );
    $.CGEventPost(0, event.CGEvent);
  }
  return 'ok';
}
"#;

#[derive(Debug)]
enum ScriptError {
    Timeout,
    Failed(String),
}

impl ScriptError {
    /// -1743 là mã `errAEEventNotPermitted`: người dùng đã từ chối quyền Automation.
    fn is_permission_denied(&self) -> bool {
        matches!(self, ScriptError::Failed(msg) if msg.contains("(-1743)"))
    }
}

async fn run_script(script: &str, args: &[&str]) -> Result<String, ScriptError> {
    let mut all = vec!["-e", script];
    all.extend_from_slice(args);
    run_osascript(&all).await
}

async fn run_osascript(args: &[&str]) -> Result<String, ScriptError> {
    let run = Command::new("/usr/bin/osascript")
        .args(args)
        .kill_on_drop(true)
        .output();
    let out = timeout(SCRIPT_TIMEOUT, run)
        .await
        .map_err(|_| ScriptError::Timeout)?
        .map_err(|e| ScriptError::Failed(e.to_string()))?;
    if !out.status.success() {
        return Err(ScriptError::Failed(
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .trim_end_matches('\n')
        .to_string())
}

async fn running_processes() -> HashSet<String> {
    let run = Command::new("/bin/ps")
        .args(["-Axco", "comm="])
        .kill_on_drop(true)
        .output();
    match timeout(SCRIPT_TIMEOUT, run).await {
        Ok(Ok(out)) => String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|l| l.trim().to_string())
            .collect(),
        _ => HashSet::new(),
    }
}

async fn read_volume() -> Option<u8> {
    // Thiết bị không cho chỉnh âm lượng trả về `missing value`
    run_script("output volume of (get volume settings)", &[])
        .await
        .ok()?
        .parse()
        .ok()
}

/// Số giây do AppleScript đổi ra chữ, có thể dùng dấu phẩy thập phân theo vùng: `1,5`, `1,2E+4`.
fn parse_seconds_as_ms(raw: &str) -> Option<u64> {
    let seconds: f64 = raw.trim().replace(',', ".").parse().ok()?;
    seconds_to_ms(seconds)
}

fn seconds_to_ms(seconds: f64) -> Option<u64> {
    (seconds.is_finite() && seconds >= 0.0).then(|| (seconds * 1000.0).round() as u64)
}

fn parse_player_row(app: App, out: &str) -> Option<Found> {
    let fields: Vec<&str> = out.split(FIELD).collect();
    let [status, title, artist, album, position, duration, artwork] = fields[..] else {
        return None;
    };
    Some(Found {
        target: Target { app, tab: None },
        sample: Sample {
            source: app.label().to_string(),
            status: if status == "playing" {
                PlaybackStatus::Playing
            } else {
                PlaybackStatus::Paused
            },
            title: title.to_string(),
            artist: artist.to_string(),
            album: album.to_string(),
            position_ms: parse_seconds_as_ms(position),
            duration_ms: parse_seconds_as_ms(duration).filter(|d| *d > 0),
            artwork: match artwork {
                "player" => Artwork::FromPlayer,
                url if url.starts_with("https://") => Artwork::Url(url.to_string()),
                _ => Artwork::None,
            },
        },
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Tab {
    reference: TabRef,
    url: String,
    title: String,
}

/// Lấy thumbnail công khai của YouTube / YouTube Music ngay từ URL tab, kể cả khi trình duyệt chưa bật JS.
fn youtube_thumbnail_url(raw_url: &str) -> Option<String> {
    let url = reqwest::Url::parse(raw_url).ok()?;
    let host = url.host_str()?.trim_start_matches("www.");
    if !matches!(host, "youtube.com" | "m.youtube.com" | "music.youtube.com") {
        return None;
    }
    let id = url
        .query_pairs()
        .find_map(|(k, v)| (k == "v").then(|| v.into_owned()))
        .or_else(|| {
            let mut segs = url.path_segments()?;
            let kind = segs.next()?;
            matches!(kind, "shorts" | "live").then(|| segs.next().map(str::to_string))?
        })?;
    let valid = (6..=32).contains(&id.len())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    valid.then(|| format!("https://i.ytimg.com/vi/{id}/maxresdefault.jpg"))
}

/// Trang chỉ dùng để nghe nhạc hoặc xem video. Các tab khác không bao giờ được đọc nội dung.
fn is_media_page(raw_url: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(raw_url) else {
        return false;
    };
    let host = url.host_str().unwrap_or("").trim_start_matches("www.");
    match host {
        "youtube.com" | "m.youtube.com" => ["/watch", "/live/", "/shorts/"]
            .iter()
            .any(|p| url.path().starts_with(p)),
        "music.youtube.com" | "open.spotify.com" | "soundcloud.com" | "music.apple.com"
        | "listen.tidal.com" | "deezer.com" | "zingmp3.vn" | "nhaccuatui.com" => true,
        _ => host.ends_with(".bandcamp.com"),
    }
}

/// Các tab nghe nhạc: tab đang dùng đứng đầu, rồi tới tab đang hiện trên cửa sổ.
fn pick_media_tabs(out: &str, previous: Option<&TabRef>) -> Vec<Tab> {
    let mut ranked: Vec<(u8, Tab)> = out
        .split(ROW)
        .filter_map(|row| {
            let mut fields = row.splitn(5, FIELD);
            let window = fields.next()?.to_string();
            let tab = fields.next()?.to_string();
            let is_active = fields.next()? == "true";
            let url = fields.next()?;
            let title = fields.next()?.to_string();
            if !is_media_page(url) {
                return None;
            }
            let reference = TabRef { window, tab };
            let rank = if Some(&reference) == previous {
                0
            } else if is_active {
                1
            } else {
                2
            };
            Some((
                rank,
                Tab {
                    reference,
                    url: url.to_string(),
                    title,
                },
            ))
        })
        .collect();
    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.truncate(MAX_PROBED_TABS);
    ranked.into_iter().map(|(_, tab)| tab).collect()
}

fn parse_js_replies(out: &str, expected: usize) -> Vec<Option<String>> {
    let mut replies: Vec<Option<String>> = out
        .split(ROW)
        .take(expected)
        .map(|r| r.strip_prefix('+').map(str::to_string))
        .collect();
    replies.resize(expected, None);
    replies
}

#[derive(Deserialize)]
struct TabReply {
    status: String,
    title: String,
    artist: String,
    album: String,
    artwork: String,
    position: Option<f64>,
    duration: Option<f64>,
}

fn parse_tab_reply(app: App, tab_title: &str, reply: &str) -> Option<Sample> {
    let r: TabReply = serde_json::from_str(reply).ok()?;
    let status = match r.status.as_str() {
        "playing" => PlaybackStatus::Playing,
        "paused" => PlaybackStatus::Paused,
        "unknown" => PlaybackStatus::Unknown,
        _ => return None,
    };
    Some(Sample {
        source: app.label().to_string(),
        status,
        title: if r.title.is_empty() {
            clean_tab_title(tab_title)
        } else {
            r.title
        },
        artist: r.artist,
        album: r.album,
        position_ms: r.position.and_then(seconds_to_ms),
        duration_ms: r.duration.and_then(seconds_to_ms).filter(|d| *d > 0),
        artwork: if r.artwork.is_empty() {
            Artwork::None
        } else {
            Artwork::Url(r.artwork)
        },
    })
}

/// Bỏ số thông báo ở đầu và tên trang ở cuối: `(3) Bài hát - YouTube` thành `Bài hát`.
fn clean_tab_title(raw: &str) -> String {
    let mut title = raw.trim();
    if let Some((count, rest)) = title.strip_prefix('(').and_then(|t| t.split_once(") ")) {
        if !count.is_empty() && count.chars().all(|c| c.is_ascii_digit() || c == '+') {
            title = rest;
        }
    }
    for suffix in [" - YouTube Music", " - YouTube", " | Spotify"] {
        if let Some(rest) = title.strip_suffix(suffix) {
            title = rest;
            break;
        }
    }
    title.trim().to_string()
}

/// `osascript` in dữ liệu nhị phân dưới dạng `«data tdta89504E47…»`: bốn ký tự kiểu rồi tới mã hex.
fn decode_applescript_data(out: &str) -> Option<Vec<u8>> {
    let body = out.trim().strip_prefix("«data ")?.strip_suffix('»')?;
    let hex = body.get(4..)?.as_bytes();
    if hex.is_empty() || hex.len() % 2 != 0 {
        return None;
    }
    hex.chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_player_rows_in_any_decimal_locale() {
        let row = "playing\u{1f}Nắng ấm xa dần\u{1f}Sơn Tùng M-TP\u{1f}\u{1f}12,5\u{1f}1,23456E+4\u{1f}https://i.scdn.co/image/x";
        let s = parse_player_row(App::Spotify, row).unwrap().sample;
        assert_eq!(s.status, PlaybackStatus::Playing);
        assert_eq!((s.title.as_str(), s.album.as_str()), ("Nắng ấm xa dần", ""));
        assert_eq!((s.position_ms, s.duration_ms), (Some(12_500), Some(12_345_600)));
        assert_eq!(s.artwork, Artwork::Url("https://i.scdn.co/image/x".into()));

        // Đài phát trực tuyến trong Apple Music không có thời lượng
        let radio = "paused\u{1f}Radio\u{1f}\u{1f}\u{1f}3.0\u{1f}\u{1f}";
        let s = parse_player_row(App::Music, radio).unwrap().sample;
        assert_eq!((s.status, s.duration_ms), (PlaybackStatus::Paused, None));
        assert!(parse_player_row(App::Music, "").is_none());
    }

    #[test]
    fn only_media_tabs_are_considered_and_the_current_one_comes_first() {
        let tab = |id: &str, active: bool, url: &str| {
            format!("1\u{1f}{id}\u{1f}{active}\u{1f}{url}\u{1f}Tiêu đề {id}\u{1e}")
        };
        let out = [
            tab("10", true, "https://mail.example.com/inbox?next=youtube.com/watch"),
            tab("11", false, "https://www.youtube.com/watch?v=a"),
            tab("12", true, "https://open.spotify.com/album/b"),
            tab("13", false, "https://www.youtube.com/"),
            tab("14", false, "https://zingmp3.vn/bai-hat/c"),
        ]
        .concat();
        let ids = |previous: Option<&TabRef>| -> Vec<String> {
            pick_media_tabs(&out, previous)
                .into_iter()
                .map(|t| t.reference.tab)
                .collect()
        };
        assert_eq!(ids(None), ["12", "11", "14"]);
        let current = TabRef {
            window: "1".into(),
            tab: "14".into(),
        };
        assert_eq!(ids(Some(&current)), ["14", "12", "11"]);
        assert!(pick_media_tabs("", None).is_empty());
    }

    #[test]
    fn tab_replies_mark_tabs_that_refused_javascript() {
        assert_eq!(
            parse_js_replies("+ok\u{1e}-\u{1e}", 2),
            [Some("ok".to_string()), None]
        );
        assert_eq!(parse_js_replies("", 1), [None]);

        let live = r#"{"status":"playing","title":"","artist":"","album":"","artwork":"","position":5.25,"duration":null}"#;
        let s = parse_tab_reply(App::Chrome, "(12) Trực tiếp - YouTube", live).unwrap();
        assert_eq!(s.title, "Trực tiếp");
        assert_eq!((s.position_ms, s.duration_ms), (Some(5_250), None));
        let idle = live.replace("playing", "none");
        assert!(parse_tab_reply(App::Chrome, "x", &idle).is_none());
    }

    #[test]
    fn tab_titles_lose_only_known_decorations() {
        assert_eq!(clean_tab_title("(Acoustic) Bài hát - YouTube Music"), "(Acoustic) Bài hát");
        assert_eq!(clean_tab_title("Bài - Ca sĩ"), "Bài - Ca sĩ");
    }

    #[test]
    fn extracts_youtube_thumbnails_from_tab_urls() {
        assert_eq!(
            youtube_thumbnail_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42").as_deref(),
            Some("https://i.ytimg.com/vi/dQw4w9WgXcQ/maxresdefault.jpg")
        );
        assert_eq!(
            youtube_thumbnail_url("https://music.youtube.com/watch?v=abcDEF_1234").as_deref(),
            Some("https://i.ytimg.com/vi/abcDEF_1234/maxresdefault.jpg")
        );
        assert_eq!(
            youtube_thumbnail_url("https://www.youtube.com/shorts/xyz12345678").as_deref(),
            Some("https://i.ytimg.com/vi/xyz12345678/maxresdefault.jpg")
        );
        assert!(youtube_thumbnail_url("https://www.youtube.com/").is_none());
        assert!(youtube_thumbnail_url("https://www.youtube.com/watch?v=../evil").is_none());
    }

    #[test]
    fn decodes_binary_printed_by_osascript() {
        assert_eq!(
            decode_applescript_data("«data tdta89504E47»"),
            Some(vec![0x89, 0x50, 0x4E, 0x47])
        );
        assert_eq!(decode_applescript_data("missing value"), None);
    }

    /// Dùng trình biên dịch AppleScript thật để bắt lỗi cú pháp. Chỉ kiểm tra được ứng dụng đã cài.
    #[test]
    fn scripts_compile_against_installed_apps() {
        let apps = [
            ("/System/Applications/Music.app", vec![MUSIC_READ, MUSIC_ARTWORK]),
            ("/Applications/Google Chrome.app", vec![CHROME_TABS, CHROME_RUN_JS]),
            ("/Applications/Safari.app", vec![SAFARI_TABS, SAFARI_RUN_JS]),
            ("/Applications/Spotify.app", vec![SPOTIFY_READ]),
            ("/", vec![SET_VOLUME]),
        ];
        let dir = std::env::temp_dir().join(format!("pb-scripts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (app, scripts) in apps {
            if !std::path::Path::new(app).exists() {
                continue;
            }
            for script in scripts {
                let out = std::process::Command::new("/usr/bin/osacompile")
                    .args(["-e", script, "-o"])
                    .arg(dir.join("out.scpt"))
                    .output()
                    .unwrap();
                assert!(
                    out.status.success(),
                    "{app}: {}",
                    String::from_utf8_lossy(&out.stderr)
                );
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
