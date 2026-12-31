//! Module trình chiếu: bài đang mở, đồng hồ, ảnh slide và đồng bộ hai chiều với PowerPoint.

use crate::i18n::Lang;
use crate::powerpoint_bridge::MacPowerPointBridge;
use crate::pptx_parser::parse_pptx_bytes;
use crate::slide_render::render_pptx_slide_svg;
use crate::types::{
    ClientActionMessage, PresenterState, ScreenMode, SlideData, SlideShowLaunchMode, SourceKind,
    TimerState, TimerStatus,
};
use axum::body::Bytes;
use serde_json::json;
use sha1::{Digest, Sha1};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::sync::Mutex;

const UPLOAD_RETENTION: Duration = Duration::from_secs(7 * 24 * 60 * 60);
const MAX_SLIDE_VISUAL_CACHE_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone)]
struct StandaloneDeck {
    deck_id: String,
    deck_name: String,
    file_path: PathBuf,
    slides: Vec<SlideData>,
    current_slide: usize,
    screen_mode: ScreenMode,
}

struct MutablePresenterCore {
    standalone_deck: Option<StandaloneDeck>,
    timer: TimerState,
    current_state: PresenterState,
    last_state_signature: String,
}

fn empty_presenter_state(
    powerpoint_running: bool,
    timer: TimerState,
    server_time_ms: u64,
) -> PresenterState {
    PresenterState {
        deck_id: "empty".to_string(),
        deck_name: String::new(),
        source: SourceKind::Empty,
        powerpoint_running,
        slide_show_active: false,
        can_launch_power_point: false,
        current_slide: 0,
        total_slides: 0,
        screen_mode: ScreenMode::Standalone,
        slides: Vec::new(),
        timer,
        server_time_ms,
    }
}

/// Slide đã dựng của deck hiện tại. `None` nghĩa là đã thử nhưng không dựng được.
#[derive(Default)]
struct SlideVisualCache {
    deck_id: String,
    bytes: usize,
    slides: HashMap<(usize, Lang), Option<Bytes>>,
}

pub struct PresenterModule {
    enable_powerpoint_polling: bool,
    uploads_dir: PathBuf,
    ppt_bridge: MacPowerPointBridge,
    core: Mutex<MutablePresenterCore>,
    slide_visuals: Mutex<SlideVisualCache>,
    poll_in_flight: AtomicBool,
    clock_fn: Arc<dyn Fn() -> u64 + Send + Sync>,
}

impl PresenterModule {
    pub async fn new(
        cache_dir: &Path,
        enable_powerpoint_polling: bool,
        clock_fn: Arc<dyn Fn() -> u64 + Send + Sync>,
    ) -> Self {
        let uploads_dir = cache_dir.join("uploads");
        let _ = tokio::fs::create_dir_all(&uploads_dir).await;
        remove_stale_uploads(&uploads_dir).await;

        let timer = TimerState {
            status: TimerStatus::Idle,
            target_seconds: 15 * 60,
            accumulated_ms: 0,
            started_at_ms: None,
        };
        let current_state = empty_presenter_state(false, timer.clone(), clock_fn());
        Self {
            enable_powerpoint_polling,
            uploads_dir,
            ppt_bridge: MacPowerPointBridge::new(cache_dir.join("slides")),
            core: Mutex::new(MutablePresenterCore {
                standalone_deck: None,
                timer,
                current_state,
                last_state_signature: String::new(),
            }),
            slide_visuals: Mutex::new(SlideVisualCache::default()),
            poll_in_flight: AtomicBool::new(false),
            clock_fn,
        }
    }

    fn now_ms(&self) -> u64 {
        (self.clock_fn)()
    }

    pub async fn state(&self) -> PresenterState {
        let mut core = self.core.lock().await;
        core.current_state.timer = core.timer.clone();
        core.current_state.server_time_ms = self.now_ms();
        core.current_state.clone()
    }

    /// Gói tin trạng thái để gửi cho thiết bị; `None` khi không có gì đổi so với lần gửi trước.
    pub async fn changed_payload(&self, force: bool) -> Option<String> {
        let state = self.state().await;
        let sig = compute_state_signature(&state);
        let mut core = self.core.lock().await;
        if !force && sig == core.last_state_signature {
            return None;
        }
        core.last_state_signature = sig;
        Some(state_payload(&state))
    }

    /// Dựng slide từ tệp .pptx gốc (có cache). Trả `None` khi không có tệp hoặc không dựng được.
    pub async fn slide_visual(&self, deck_id: &str, slide_idx: usize, lang: Lang) -> Option<Bytes> {
        {
            let cache = self.slide_visuals.lock().await;
            if cache.deck_id == deck_id {
                if let Some(hit) = cache.slides.get(&(slide_idx, lang)) {
                    return hit.clone();
                }
            }
        }
        let standalone_path = {
            let core = self.core.lock().await;
            core.standalone_deck
                .as_ref()
                .filter(|d| d.deck_id == deck_id)
                .map(|d| d.file_path.clone())
        };
        let source_path = match standalone_path {
            Some(p) => p,
            None => self.ppt_bridge.deck_source_path(deck_id).await?,
        };
        let svg = tokio::task::spawn_blocking(move || {
            let file = std::fs::File::open(source_path).ok()?;
            render_pptx_slide_svg(std::io::BufReader::new(file), slide_idx, lang)
        })
        .await
        .ok()
        .flatten()
        .map(Bytes::from);

        let mut cache = self.slide_visuals.lock().await;
        let added = svg.as_ref().map_or(0, |s| s.len());
        if cache.deck_id != deck_id || cache.bytes + added > MAX_SLIDE_VISUAL_CACHE_BYTES {
            *cache = SlideVisualCache {
                deck_id: deck_id.to_string(),
                ..Default::default()
            };
        }
        cache.bytes += added;
        cache.slides.insert((slide_idx, lang), svg.clone());
        svg
    }

    /// Cập nhật trạng thái từ PowerPoint. Trả `false` khi đang có một lượt cập nhật khác chạy dở.
    pub async fn refresh(&self) -> bool {
        if self
            .poll_in_flight
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return false;
        }

        if self.enable_powerpoint_polling {
            let live = self.ppt_bridge.poll_status().await;
            if live.running && live.has_presentation {
                let fallback_path = {
                    let core = self.core.lock().await;
                    core.standalone_deck.as_ref().map(|d| d.file_path.clone())
                };
                let loaded = self
                    .ppt_bridge
                    .ensure_deck_loaded(&live, fallback_path.as_deref())
                    .await;
                let total_slides = if loaded.slides.is_empty() {
                    live.total_slides
                } else {
                    loaded.slides.len()
                };

                {
                    let mut core = self.core.lock().await;
                    let timer = core.timer.clone();
                    core.current_state = PresenterState {
                        deck_id: loaded.deck_id,
                        deck_name: live.presentation_name,
                        source: SourceKind::PowerpointLive,
                        powerpoint_running: true,
                        slide_show_active: live.slide_show_active,
                        can_launch_power_point: true,
                        current_slide: live.current_slide,
                        total_slides,
                        screen_mode: live.screen_mode,
                        slides: loaded.slides,
                        timer,
                        server_time_ms: self.now_ms(),
                    };
                }
                self.poll_in_flight.store(false, Ordering::SeqCst);
                return true;
            }

            {
                let mut core = self.core.lock().await;
                let timer = core.timer.clone();
                if let Some(deck) = core.standalone_deck.clone() {
                    core.current_state = PresenterState {
                        deck_id: deck.deck_id,
                        deck_name: deck.deck_name,
                        source: SourceKind::PptxFile,
                        powerpoint_running: live.running,
                        slide_show_active: false,
                        can_launch_power_point: deck.file_path.exists(),
                        current_slide: deck.current_slide,
                        total_slides: deck.slides.len(),
                        screen_mode: deck.screen_mode,
                        slides: deck.slides,
                        timer,
                        server_time_ms: self.now_ms(),
                    };
                } else {
                    core.current_state =
                        empty_presenter_state(live.running, timer, self.now_ms());
                }
            }
            self.poll_in_flight.store(false, Ordering::SeqCst);
            return true;
        }

        {
            let mut core = self.core.lock().await;
            let timer = core.timer.clone();
            if let Some(deck) = core.standalone_deck.clone() {
                core.current_state = PresenterState {
                    deck_id: deck.deck_id,
                    deck_name: deck.deck_name,
                    source: SourceKind::PptxFile,
                    powerpoint_running: false,
                    slide_show_active: false,
                    can_launch_power_point: false,
                    current_slide: deck.current_slide,
                    total_slides: deck.slides.len(),
                    screen_mode: deck.screen_mode,
                    slides: deck.slides,
                    timer,
                    server_time_ms: self.now_ms(),
                };
            } else {
                core.current_state = empty_presenter_state(false, timer, self.now_ms());
            }
        }
        self.poll_in_flight.store(false, Ordering::SeqCst);
        true
    }

    /// Trả `true` khi cần gửi ngay trạng thái mới cho mọi thiết bị.
    pub async fn handle_action(&self, msg: ClientActionMessage) -> bool {
        match msg {
            ClientActionMessage::TimerStart => {
                let mut changed = false;
                {
                    let mut core = self.core.lock().await;
                    if core.timer.status != TimerStatus::Running {
                        core.timer.status = TimerStatus::Running;
                        core.timer.started_at_ms = Some(self.now_ms());
                        changed = true;
                    }
                }
                changed
            }
            ClientActionMessage::TimerPause => {
                let mut changed = false;
                {
                    let mut core = self.core.lock().await;
                    if core.timer.status == TimerStatus::Running {
                        if let Some(started) = core.timer.started_at_ms {
                            core.timer.accumulated_ms += self.now_ms().saturating_sub(started);
                        }
                        core.timer.started_at_ms = None;
                        core.timer.status = TimerStatus::Paused;
                        changed = true;
                    }
                }
                changed
            }
            ClientActionMessage::TimerReset => {
                {
                    let mut core = self.core.lock().await;
                    core.timer.status = TimerStatus::Idle;
                    core.timer.accumulated_ms = 0;
                    core.timer.started_at_ms = None;
                }
                true
            }
            ClientActionMessage::TimerTarget { target_seconds } => {
                let raw = target_seconds.unwrap_or(900);
                let sec = raw.clamp(60, 180 * 60) as u64;
                {
                    let mut core = self.core.lock().await;
                    core.timer.target_seconds = sec;
                }
                true
            }
            ClientActionMessage::Refresh => {
                self.refresh().await
            }
            ClientActionMessage::StartShow { mode } => {
                let launch_mode = mode.unwrap_or(SlideShowLaunchMode::Fullscreen);
                let (source, cur_slide, standalone_info) = {
                    let core = self.core.lock().await;
                    (
                        core.current_state.source,
                        core.current_state.current_slide,
                        core.standalone_deck
                            .as_ref()
                            .map(|d| (d.file_path.clone(), d.current_slide)),
                    )
                };
                if source == SourceKind::PowerpointLive {
                    self.ppt_bridge
                        .start_slide_show(launch_mode, cur_slide)
                        .await;
                    self.refresh().await;
                } else if let Some((path, slide_idx)) = standalone_info {
                    self.ppt_bridge
                        .open_file_and_start_slide_show(&path, slide_idx, launch_mode)
                        .await;
                    self.refresh().await;
                }
                true
            }
            ClientActionMessage::ExitShow => {
                let is_live = {
                    let core = self.core.lock().await;
                    core.current_state.source == SourceKind::PowerpointLive
                };
                if is_live {
                    self.ppt_bridge.exit_slide_show().await;
                    self.refresh().await
                } else {
                    false
                }
            }
            ClientActionMessage::Next => {
                let is_live = {
                    let mut core = self.core.lock().await;
                    if core.current_state.source == SourceKind::PowerpointLive {
                        true
                    } else {
                        if let Some(ref mut deck) = core.standalone_deck {
                            deck.current_slide = (deck.current_slide + 1).min(deck.slides.len());
                        }
                        false
                    }
                };
                if is_live {
                    self.ppt_bridge.next_slide().await;
                }
                self.refresh().await
            }
            ClientActionMessage::Prev => {
                let is_live = {
                    let mut core = self.core.lock().await;
                    if core.current_state.source == SourceKind::PowerpointLive {
                        true
                    } else {
                        if let Some(ref mut deck) = core.standalone_deck {
                            deck.current_slide = deck.current_slide.saturating_sub(1).max(1);
                        }
                        false
                    }
                };
                if is_live {
                    self.ppt_bridge.prev_slide().await;
                }
                self.refresh().await
            }
            ClientActionMessage::Goto { slide } => {
                let req_raw = slide.unwrap_or(1).max(1) as usize;
                let (is_live, clamped) = {
                    let mut core = self.core.lock().await;
                    let total = core.current_state.total_slides.max(1);
                    let target = req_raw.clamp(1, total);
                    if core.current_state.source == SourceKind::PowerpointLive {
                        (true, target)
                    } else {
                        if let Some(ref mut deck) = core.standalone_deck {
                            deck.current_slide = target;
                        }
                        (false, target)
                    }
                };
                if is_live {
                    self.ppt_bridge.goto_slide(clamped).await;
                }
                self.refresh().await
            }
            ClientActionMessage::ToggleBlack | ClientActionMessage::ToggleWhite => {
                let is_black = matches!(msg, ClientActionMessage::ToggleBlack);
                let target_mode = if is_black {
                    ScreenMode::Black
                } else {
                    ScreenMode::White
                };
                let is_live = {
                    let mut core = self.core.lock().await;
                    if core.current_state.source == SourceKind::PowerpointLive {
                        true
                    } else {
                        if let Some(ref mut deck) = core.standalone_deck {
                            deck.screen_mode = if deck.screen_mode == target_mode {
                                ScreenMode::Standalone
                            } else {
                                target_mode
                            };
                        }
                        false
                    }
                };
                if is_live {
                    self.ppt_bridge.toggle_screen_state(is_black).await;
                }
                self.refresh().await
            }
        }
    }

    /// Mở một tệp .pptx do người dùng thả vào. Trả tên bài và số slide, `None` nếu không đọc được.
    pub async fn open_pptx(&self, file_name: &str, body: &Bytes) -> Option<(String, usize)> {
        let clean_name = Path::new(file_name)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "uploaded-deck.pptx".to_string());
        let parsed_slides = parse_pptx_bytes(body).ok().filter(|s| !s.is_empty())?;

        let mut sha = Sha1::new();
        sha.update(clean_name.as_bytes());
        sha.update(body);
        let hash_hex: String = sha
            .finalize()
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect();
        let deck_id = format!("file-{}", &hash_hex[..10]);

        let safe_disk_name: String = clean_name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | ' ') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let final_disk_name = if safe_disk_name.to_ascii_lowercase().ends_with(".pptx") {
            safe_disk_name
        } else {
            format!("{}.pptx", safe_disk_name)
        };

        let saved_path = self.uploads_dir.join(final_disk_name);
        let _ = tokio::fs::create_dir_all(&self.uploads_dir).await;
        let _ = tokio::fs::write(&saved_path, body).await;
        remove_stale_uploads(&self.uploads_dir).await;

        let slides: Vec<SlideData> = parsed_slides
            .into_iter()
            .map(|s| SlideData {
                index: s.index,
                title: s.title,
                body_lines: s.body_lines,
                notes: s.notes,
                note_paragraphs: s.note_paragraphs,
                preview_url: format!("/api/slides/{}/{}.svg", deck_id, s.index),
            })
            .collect();
        let total_slides = slides.len();

        {
            let mut core = self.core.lock().await;
            core.standalone_deck = Some(StandaloneDeck {
                deck_id,
                deck_name: clean_name.clone(),
                file_path: saved_path,
                slides,
                current_slide: 1,
                screen_mode: ScreenMode::Standalone,
            });
        }

        self.refresh().await;
        Some((clean_name, total_slides))
    }
}

pub fn state_payload(state: &PresenterState) -> String {
    json!({ "type": "state", "state": state }).to_string()
}

fn compute_state_signature(st: &PresenterState) -> String {
    json!({
        "deckId": st.deck_id,
        "deckName": st.deck_name,
        "source": st.source,
        "powerpointRunning": st.powerpoint_running,
        "slideShowActive": st.slide_show_active,
        "canLaunchPowerPoint": st.can_launch_power_point,
        "currentSlide": st.current_slide,
        "totalSlides": st.total_slides,
        "screenMode": st.screen_mode,
        "timer": st.timer,
    })
    .to_string()
}

/// Xóa các bản sao .pptx lâu không đụng tới. Không xóa hết mỗi lần khởi động vì PowerPoint có thể
/// vẫn đang mở, hoặc người dùng đã sửa và lưu ngay trên bản sao đó.
async fn remove_stale_uploads(uploads_dir: &Path) {
    let Ok(mut entries) = tokio::fs::read_dir(uploads_dir).await else {
        return;
    };
    while let Ok(Some(entry)) = entries.next_entry().await {
        let Ok(meta) = entry.metadata().await else {
            continue;
        };
        let is_stale = meta
            .modified()
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > UPLOAD_RETENTION);
        if meta.is_file() && is_stale {
            let _ = tokio::fs::remove_file(entry.path()).await;
        }
    }
}
