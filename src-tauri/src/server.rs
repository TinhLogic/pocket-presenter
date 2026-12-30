use crate::auth::{
    now_unix_ms, AuthConfig, AuthManager, AuthSnapshot, ConsumeQrOutcome, PairingStatus,
    VerifyOtpOutcome,
};
use crate::i18n::Lang;
use crate::network::{discover_network_endpoints, NetworkEndpoint};
use crate::powerpoint_bridge::MacPowerPointBridge;
use crate::pptx_parser::parse_pptx_bytes;
use crate::slide_render::render_pptx_slide_svg;
use crate::slide_svg::render_slide_preview_svg;
use crate::types::{
    ClientActionMessage, PresenterState, ScreenMode, SlideData, SlideShowLaunchMode, SourceKind,
    TimerState, TimerStatus,
};
use axum::{
    body::Bytes,
    extract::{
        ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade},
        ConnectInfo, DefaultBodyLimit, Path as AxumPath, Query, State,
    },
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{any, get, post},
    Router,
};
use base64::{engine::general_purpose::STANDARD as BASE64_STANDARD, Engine as _};
use futures_util::{SinkExt, StreamExt};
use qrcode::{render::svg, QrCode};
use serde::Deserialize;
use serde_json::json;
use sha1::{Digest, Sha1};
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, RwLock,
    },
    time::{Duration, Instant},
};
use tokio::{
    net::TcpListener,
    sync::{mpsc, oneshot, Mutex},
    task::JoinHandle,
};

const SESSION_COOKIE_NAME: &str = "pp_session";
const QR_CHALLENGE_COOKIE_NAME: &str = "pp_qr_challenge";
const MAX_UPLOAD_BYTES: usize = 80 * 1024 * 1024;
const UPLOAD_RETENTION: Duration = Duration::from_secs(7 * 24 * 60 * 60);
const ACTIVE_POLL_INTERVAL: Duration = Duration::from_millis(350);
const IDLE_POLL_INTERVAL: Duration = Duration::from_secs(2);

// Nhúng toàn bộ giao diện tĩnh public/* và bài mẫu .pptx thẳng vào file binary Rust
const ASSET_INDEX_HTML: &str = include_str!("../../public/index.html");
const ASSET_HOST_HTML: &str = include_str!("../../public/host.html");
const ASSET_STYLES_CSS: &[u8] = include_bytes!("../../public/styles.css");
const ASSET_APP_JS: &[u8] = include_bytes!("../../public/app.js");
const ASSET_I18N_JS: &[u8] = include_bytes!("../../public/i18n.js");
const ASSET_HOST_JS: &[u8] = include_bytes!("../../public/host.js");
const ASSET_MANIFEST: &[u8] = include_bytes!("../../public/manifest.webmanifest");
const ASSET_ICON_SVG: &[u8] = include_bytes!("../../public/icon.svg");
const ASSET_FAVICON_32: &[u8] = include_bytes!("../../public/favicon-32x32.png");
const ASSET_APPLE_ICON: &[u8] = include_bytes!("../../public/apple-touch-icon.png");
const ASSET_ICON_192: &[u8] = include_bytes!("../../public/icon-192.png");
const ASSET_ICON_512: &[u8] = include_bytes!("../../public/icon-512.png");
const ASSET_KEEPAWAKE_MP4: &[u8] = include_bytes!("../../public/keepawake.mp4");

#[derive(Clone)]
pub struct ServerOptions {
    pub port: u16,
    pub auth_config: AuthConfig,
    pub enable_powerpoint_polling: bool,
    pub cache_dir: PathBuf,
    pub clock_fn: Option<Arc<dyn Fn() -> u64 + Send + Sync>>,
    pub on_quit_requested: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Ngôn ngữ của app trên máy tính; thiết bị điều khiển tự theo `Accept-Language` của nó.
    pub language: Lang,
    pub on_language_changed: Option<Arc<dyn Fn(Lang) + Send + Sync>>,
    /// Cửa sổ điều phối có đang hiện không; ẩn và không có thiết bị nào thì giãn nhịp đồng bộ.
    pub host_window_visible: Arc<AtomicBool>,
}

impl Default for ServerOptions {
    fn default() -> Self {
        let cache_dir = std::env::temp_dir().join("pocket-presenter-cache");
        Self {
            port: 4321,
            auth_config: AuthConfig::default(),
            enable_powerpoint_polling: true,
            cache_dir,
            clock_fn: None,
            on_quit_requested: None,
            language: Lang::default(),
            on_language_changed: None,
            host_window_visible: Arc::new(AtomicBool::new(true)),
        }
    }
}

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

const MAX_SLIDE_VISUAL_CACHE_BYTES: usize = 64 * 1024 * 1024;

/// Slide đã dựng của deck hiện tại. `None` nghĩa là đã thử nhưng không dựng được.
#[derive(Default)]
struct SlideVisualCache {
    deck_id: String,
    bytes: usize,
    slides: HashMap<(usize, Lang), Option<Bytes>>,
}

enum WsOut {
    Text(String),
    Close4001(String),
}

type SocketMap = Mutex<HashMap<u64, mpsc::UnboundedSender<WsOut>>>;

async fn close_sockets(sockets: &SocketMap, reason: &str) {
    for tx in sockets.lock().await.values() {
        let _ = tx.send(WsOut::Close4001(reason.to_string()));
    }
}

pub struct AppState {
    actual_port: u16,
    enable_powerpoint_polling: bool,
    uploads_dir: PathBuf,
    ppt_bridge: MacPowerPointBridge,
    auth: Mutex<AuthManager>,
    core: Mutex<MutablePresenterCore>,
    slide_visuals: Mutex<SlideVisualCache>,
    poll_in_flight: AtomicBool,
    next_ws_id: AtomicU64,
    host_sockets: SocketMap,
    device_sockets: SocketMap,
    host_window_visible: Arc<AtomicBool>,
    clock_fn: Arc<dyn Fn() -> u64 + Send + Sync>,
    on_quit_requested: Option<Arc<dyn Fn() + Send + Sync>>,
    host_language: RwLock<Lang>,
    on_language_changed: Option<Arc<dyn Fn(Lang) + Send + Sync>>,
}

impl AppState {
    fn host_lang(&self) -> Lang {
        *self.host_language.read().unwrap_or_else(|e| e.into_inner())
    }

    /// Ngôn ngữ của thiết bị gửi request, mặc định theo app trên máy tính.
    fn request_lang(&self, headers: &HeaderMap) -> Lang {
        let accept = headers
            .get(header::ACCEPT_LANGUAGE)
            .and_then(|v| v.to_str().ok());
        Lang::from_accept_language(accept, self.host_lang())
    }

    fn now_ms(&self) -> u64 {
        (self.clock_fn)()
    }

    /// Dựng slide từ tệp .pptx gốc (có cache). Trả `None` khi không có tệp hoặc không dựng được.
    async fn slide_visual(&self, deck_id: &str, slide_idx: usize, lang: Lang) -> Option<Bytes> {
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

    async fn notify_host_auth_updated(&self, reopen_otp_modal: bool) {
        let payload = json!({
            "type": "auth_updated",
            "reopenOtpModal": reopen_otp_modal,
        })
        .to_string();
        let guard = self.host_sockets.lock().await;
        for tx in guard.values() {
            let _ = tx.send(WsOut::Text(payload.clone()));
        }
    }

    async fn disconnect_all_device_sockets(&self, reason: &str) {
        close_sockets(&self.device_sockets, reason).await;
    }

    /// Socket đã nâng cấp sống ngoài `axum::serve` nên tắt server không tự đóng chúng.
    async fn disconnect_all_sockets(&self, reason: &str) {
        close_sockets(&self.device_sockets, reason).await;
        close_sockets(&self.host_sockets, reason).await;
    }

    /// Không có ai xem trạng thái: chưa thiết bị nào kết nối và cửa sổ trên máy tính đang ẩn.
    async fn is_unwatched(&self) -> bool {
        !self.host_window_visible.load(Ordering::Relaxed)
            && self.device_sockets.lock().await.is_empty()
    }

    async fn broadcast_state(&self, force: bool) {
        let payload = {
            let mut core = self.core.lock().await;
            core.current_state.timer = core.timer.clone();
            core.current_state.server_time_ms = self.now_ms();
            let sig = compute_state_signature(&core.current_state);
            if !force && sig == core.last_state_signature {
                return;
            }
            core.last_state_signature = sig;
            json!({
                "type": "state",
                "state": core.current_state,
            })
            .to_string()
        };

        {
            let hosts = self.host_sockets.lock().await;
            for tx in hosts.values() {
                let _ = tx.send(WsOut::Text(payload.clone()));
            }
        }
        {
            let devs = self.device_sockets.lock().await;
            for tx in devs.values() {
                let _ = tx.send(WsOut::Text(payload.clone()));
            }
        }
    }

    pub async fn sync_presenter_state(&self, force_broadcast: bool) {
        if self
            .poll_in_flight
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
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
                self.broadcast_state(force_broadcast).await;
                self.poll_in_flight.store(false, Ordering::SeqCst);
                return;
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
            self.broadcast_state(force_broadcast).await;
            self.poll_in_flight.store(false, Ordering::SeqCst);
            return;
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
        self.broadcast_state(force_broadcast).await;
        self.poll_in_flight.store(false, Ordering::SeqCst);
    }

    async fn handle_client_action(&self, msg: ClientActionMessage) {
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
                if changed {
                    self.broadcast_state(true).await;
                }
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
                if changed {
                    self.broadcast_state(true).await;
                }
            }
            ClientActionMessage::TimerReset => {
                {
                    let mut core = self.core.lock().await;
                    core.timer.status = TimerStatus::Idle;
                    core.timer.accumulated_ms = 0;
                    core.timer.started_at_ms = None;
                }
                self.broadcast_state(true).await;
            }
            ClientActionMessage::TimerTarget { target_seconds } => {
                let raw = target_seconds.unwrap_or(900);
                let sec = raw.clamp(60, 180 * 60) as u64;
                {
                    let mut core = self.core.lock().await;
                    core.timer.target_seconds = sec;
                }
                self.broadcast_state(true).await;
            }
            ClientActionMessage::Refresh => {
                self.sync_presenter_state(true).await;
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
                    self.sync_presenter_state(true).await;
                } else if let Some((path, slide_idx)) = standalone_info {
                    self.ppt_bridge
                        .open_file_and_start_slide_show(&path, slide_idx, launch_mode)
                        .await;
                    self.sync_presenter_state(true).await;
                }
                self.broadcast_state(true).await;
            }
            ClientActionMessage::ExitShow => {
                let is_live = {
                    let core = self.core.lock().await;
                    core.current_state.source == SourceKind::PowerpointLive
                };
                if is_live {
                    self.ppt_bridge.exit_slide_show().await;
                    self.sync_presenter_state(true).await;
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
                self.sync_presenter_state(true).await;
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
                self.sync_presenter_state(true).await;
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
                self.sync_presenter_state(true).await;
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
                self.sync_presenter_state(true).await;
            }
        }
    }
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

fn is_loopback_addr(addr: SocketAddr) -> bool {
    match addr.ip() {
        IpAddr::V4(v4) => v4.is_loopback(),
        IpAddr::V6(v6) => v6.is_loopback() || v6.to_ipv4_mapped().map(|v4| v4.is_loopback()).unwrap_or(false),
    }
}

fn normalize_client_ip(addr: SocketAddr) -> String {
    match addr.ip() {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => v6
            .to_ipv4_mapped()
            .map(|v4| v4.to_string())
            .unwrap_or_else(|| v6.to_string()),
    }
}

fn parse_cookies(headers: &HeaderMap) -> HashMap<String, String> {
    let mut result = HashMap::new();
    let Some(raw) = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()) else {
        return result;
    };
    for pair in raw.split(';') {
        if let Some(eq_idx) = pair.find('=') {
            if eq_idx == 0 {
                continue;
            }
            let k = pair[..eq_idx].trim();
            let v = pair[eq_idx + 1..].trim();
            let decoded = urlencoding::decode(v)
                .map(|c| c.into_owned())
                .unwrap_or_else(|_| v.to_string());
            result.insert(k.to_string(), decoded);
        }
    }
    result
}

fn build_session_cookie(token: &str) -> String {
    format!(
        "{}={}; HttpOnly; SameSite=Strict; Path=/; Max-Age=43200",
        SESSION_COOKIE_NAME, token
    )
}

fn build_qr_challenge_cookie(token: &str) -> String {
    format!(
        "{}={}; HttpOnly; SameSite=Strict; Path=/; Max-Age=300",
        QR_CHALLENGE_COOKIE_NAME, token
    )
}

fn clear_qr_challenge_cookie() -> String {
    format!(
        "{}=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0",
        QR_CHALLENGE_COOKIE_NAME
    )
}

fn insert_security_headers(headers: &mut HeaderMap) {
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'self'; img-src 'self' data:; media-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self'; connect-src 'self' ipc: http://ipc.localhost ws: wss:; frame-ancestors 'self'",
        ),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
}

fn json_response(status: StatusCode, value: serde_json::Value) -> Response {
    let body = value.to_string();
    let mut res = (status, body).into_response();
    let headers = res.headers_mut();
    insert_security_headers(headers);
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json; charset=utf-8"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

fn qr_rejected_html_response(
    status: StatusCode,
    lang: Lang,
    title: &str,
    description: &str,
) -> Response {
    let lang_code = lang.as_str();
    let open_otp = lang.qr_open_otp();
    let html = format!(
        r#"<!DOCTYPE html>
<html lang="{lang_code}" data-theme="dark">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0, viewport-fit=cover" />
  <title>{title} — Pocket Presenter</title>
  <link rel="stylesheet" href="/styles.css" />
</head>
<body>
  <div class="pin-overlay">
    <div class="pin-card" role="alert">
      <h1 class="pin-title">{title}</h1>
      <p class="pin-desc">{description}</p>
      <a href="/" class="ctrl-btn ctrl-btn-next pin-submit-btn" style="text-decoration:none">
        {open_otp}
      </a>
    </div>
  </div>
</body>
</html>"#
    );
    let mut res = (status, html).into_response();
    let headers = res.headers_mut();
    insert_security_headers(headers);
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

fn static_asset_response(bytes: &'static [u8], content_type: &'static str) -> Response {
    let mut res = (StatusCode::OK, bytes).into_response();
    let headers = res.headers_mut();
    insert_security_headers(headers);
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    res
}

/// Trang HTML gốc viết bằng tiếng Việt; `i18n.js` dịch theo thuộc tính `lang` gắn tại đây.
fn html_page_response(html: &'static str, lang: Lang) -> Response {
    let body = html.replacen(
        r#"<html lang="vi""#,
        &format!(r#"<html lang="{}""#, lang.as_str()),
        1,
    );
    let mut res = (StatusCode::OK, body).into_response();
    let headers = res.headers_mut();
    insert_security_headers(headers);
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    headers.insert(header::VARY, HeaderValue::from_static("Accept-Language"));
    res
}

fn render_qr_svg_data_url(url: &str) -> Option<String> {
    let code = QrCode::new(url.as_bytes()).ok()?;
    // Chuẩn QR module tối trên nền sáng (#F5F3EE) để mọi camera iPhone, iPad & Android đọc ổn định
    let svg_xml = code
        .render::<svg::Color>()
        .min_dimensions(280, 280)
        .quiet_zone(true)
        .dark_color(svg::Color("#141210"))
        .light_color(svg::Color("#F5F3EE"))
        .build();
    let b64 = BASE64_STANDARD.encode(svg_xml.as_bytes());
    Some(format!("data:image/svg+xml;base64,{}", b64))
}

async fn is_authenticated_request(state: &AppState, headers: &HeaderMap, peer: SocketAddr) -> bool {
    let cookies = parse_cookies(headers);
    let client_ip = normalize_client_ip(peer);
    let now_ms = state.now_ms();
    let mut auth = state.auth.lock().await;
    auth.verify_session_token(
        cookies.get(SESSION_COOKIE_NAME).map(String::as_str),
        &client_ip,
        now_ms,
    )
}

#[derive(Deserialize, Default)]
struct RootQuery {
    auth: Option<String>,
}

async fn handle_root(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    method: Method,
    headers: HeaderMap,
    Query(query): Query<RootQuery>,
) -> Response {
    let lang = state.request_lang(&headers);
    if let Some(auth_token) = query.auth {
        if method == Method::HEAD {
            let used = {
                let auth = state.auth.lock().await;
                auth.is_qr_token_already_used(&auth_token)
            };
            let status = if used { StatusCode::GONE } else { StatusCode::OK };
            let mut res = (status, "").into_response();
            insert_security_headers(res.headers_mut());
            res.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            return res;
        }

        if method == Method::GET {
            let client_ip = normalize_client_ip(peer);
            let now_ms = state.now_ms();
            let (outcome, sessions_invalidated) = {
                let mut auth = state.auth.lock().await;
                auth.consume_qr_token(&auth_token, &client_ip, now_ms)
            };
            if sessions_invalidated {
                state.disconnect_all_device_sockets("Session expired").await;
            }

            return match outcome {
                ConsumeQrOutcome::Success {
                    challenge_token, ..
                } => {
                    state.notify_host_auth_updated(false).await;
                    let mut res = (StatusCode::FOUND, "").into_response();
                    let headers = res.headers_mut();
                    insert_security_headers(headers);
                    headers.insert(header::LOCATION, HeaderValue::from_static("/"));
                    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
                    if let Some(token) = challenge_token {
                        if let Ok(hv) = HeaderValue::from_str(&build_qr_challenge_cookie(&token)) {
                            headers.insert(header::SET_COOKIE, hv);
                        }
                    }
                    res
                }
                ConsumeQrOutcome::AlreadyUsed => qr_rejected_html_response(
                    StatusCode::GONE,
                    lang,
                    lang.qr_used_title(),
                    lang.qr_used_desc(),
                ),
                ConsumeQrOutcome::Expired => {
                    state.notify_host_auth_updated(false).await;
                    qr_rejected_html_response(
                        StatusCode::GONE,
                        lang,
                        lang.qr_expired_title(),
                        lang.qr_expired_desc(),
                    )
                }
                ConsumeQrOutcome::Locked {
                    retry_after_seconds,
                } => {
                    let mut res = qr_rejected_html_response(
                        StatusCode::TOO_MANY_REQUESTS,
                        lang,
                        lang.qr_locked_title(),
                        &lang.qr_locked_desc(retry_after_seconds),
                    );
                    if let Ok(hv) = HeaderValue::from_str(&retry_after_seconds.to_string()) {
                        res.headers_mut().insert(header::RETRY_AFTER, hv);
                    }
                    res
                }
                ConsumeQrOutcome::Invalid => qr_rejected_html_response(
                    StatusCode::FORBIDDEN,
                    lang,
                    lang.qr_invalid_title(),
                    lang.qr_invalid_desc(),
                ),
            };
        }
    }

    html_page_response(ASSET_INDEX_HTML, lang)
}

async fn handle_keepawake_mp4(headers: HeaderMap) -> Response {
    let total = ASSET_KEEPAWAKE_MP4.len();
    if let Some(range_str) = headers.get(header::RANGE).and_then(|v| v.to_str().ok()) {
        if let Some(rest) = range_str.strip_prefix("bytes=") {
            let mut parts = rest.splitn(2, '-');
            let start_str = parts.next().unwrap_or("");
            let end_str = parts.next().unwrap_or("");
            let start = if start_str.is_empty() {
                0usize
            } else {
                start_str.parse::<usize>().unwrap_or(0)
            };
            let end = if end_str.is_empty() {
                total.saturating_sub(1)
            } else {
                end_str
                    .parse::<usize>()
                    .unwrap_or(total.saturating_sub(1))
                    .min(total.saturating_sub(1))
            };

            if start <= end && end < total {
                let slice = &ASSET_KEEPAWAKE_MP4[start..=end];
                let mut res = (StatusCode::PARTIAL_CONTENT, slice).into_response();
                let h = res.headers_mut();
                insert_security_headers(h);
                h.insert(header::CONTENT_TYPE, HeaderValue::from_static("video/mp4"));
                h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
                h.insert(
                    header::CACHE_CONTROL,
                    HeaderValue::from_static("public, max-age=3600"),
                );
                if let Ok(cr) =
                    HeaderValue::from_str(&format!("bytes {}-{}/{}", start, end, total))
                {
                    h.insert(header::CONTENT_RANGE, cr);
                }
                return res;
            }
        }
    }

    static_asset_response(ASSET_KEEPAWAKE_MP4, "video/mp4")
}

async fn handle_api_session(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    let cookies = parse_cookies(&headers);
    let now_ms = state.now_ms();
    let is_loopback = is_loopback_addr(peer);
    let client_ip = normalize_client_ip(peer);

    let (authenticated, pin_required, qr_scanned, network_mismatch, snap, invalidated) = {
        let mut auth = state.auth.lock().await;
        let authed = auth.verify_session_token(
            cookies.get(SESSION_COOKIE_NAME).map(String::as_str),
            &client_ip,
            now_ms,
        ) || is_loopback;
        let (has_challenge, inv1, mismatch) = auth.check_qr_challenge_status(
            cookies.get(QR_CHALLENGE_COOKIE_NAME).map(String::as_str),
            &client_ip,
            now_ms,
        );
        let (snap, inv2) = auth.get_snapshot(now_ms);
        (authed, auth.is_enabled(), has_challenge, mismatch, snap, inv1 || inv2)
    };

    if invalidated {
        state.disconnect_all_device_sockets("Session expired").await;
        state.notify_host_auth_updated(false).await;
    }

    json_response(
        StatusCode::OK,
        json!({
            "authenticated": authenticated,
            "pinRequired": pin_required,
            "qrScanned": qr_scanned,
            "networkMismatch": network_mismatch,
            "pairingStatus": snap.pairing_status,
            "otpExpiresAtMs": snap.otp_expires_at_ms,
        }),
    )
}

async fn handle_request_otp_display(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    let cookies = parse_cookies(&headers);
    let client_ip = normalize_client_ip(peer);
    let now_ms = state.now_ms();
    let (valid, invalidated) = {
        let mut auth = state.auth.lock().await;
        auth.has_active_qr_challenge(
            cookies.get(QR_CHALLENGE_COOKIE_NAME).map(String::as_str),
            &client_ip,
            now_ms,
        )
    };
    if invalidated {
        state.disconnect_all_device_sockets("Session expired").await;
        state.notify_host_auth_updated(false).await;
    }
    if !valid {
        return json_response(
            StatusCode::FORBIDDEN,
            json!({
                "error": state.request_lang(&headers).err_scan_before_showing_otp(),
                "qrRequired": true,
            }),
        );
    }
    state.notify_host_auth_updated(true).await;
    json_response(StatusCode::OK, json!({ "ok": true }))
}

#[derive(Deserialize)]
struct AuthRequestBody {
    otp: Option<String>,
    pin: Option<String>,
}

async fn handle_api_auth(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lang = state.request_lang(&headers);
    if body.len() > 4096 {
        return json_response(
            StatusCode::BAD_REQUEST,
            json!({ "error": lang.err_invalid_data() }),
        );
    }
    let Ok(parsed) = serde_json::from_slice::<AuthRequestBody>(&body) else {
        return json_response(
            StatusCode::BAD_REQUEST,
            json!({ "error": lang.err_invalid_data() }),
        );
    };
    let submitted = parsed
        .otp
        .or(parsed.pin)
        .unwrap_or_default()
        .trim()
        .to_string();

    let enabled = { state.auth.lock().await.is_enabled() };
    if enabled && submitted.is_empty() {
        return json_response(
            StatusCode::BAD_REQUEST,
            json!({ "error": lang.err_enter_otp() }),
        );
    }

    let cookies = parse_cookies(&headers);
    let challenge = cookies.get(QR_CHALLENGE_COOKIE_NAME).map(String::as_str);
    let client_ip = normalize_client_ip(peer);
    let now_ms = state.now_ms();

    let (outcome, sessions_invalidated) = {
        let mut auth = state.auth.lock().await;
        auth.verify_otp(&submitted, challenge, &client_ip, now_ms)
    };

    if sessions_invalidated {
        state
            .disconnect_all_device_sockets("Session replaced")
            .await;
        state.notify_host_auth_updated(false).await;
    }

    match outcome {
        VerifyOtpOutcome::Success { session_token, .. } => {
            let mut res = json_response(StatusCode::OK, json!({ "authenticated": true }));
            let h = res.headers_mut();
            if let Ok(c1) = HeaderValue::from_str(&build_session_cookie(&session_token)) {
                h.append(header::SET_COOKIE, c1);
            }
            if let Ok(c2) = HeaderValue::from_str(&clear_qr_challenge_cookie()) {
                h.append(header::SET_COOKIE, c2);
            }
            res
        }
        VerifyOtpOutcome::Locked {
            retry_after_seconds,
        } => {
            let mut res = json_response(
                StatusCode::TOO_MANY_REQUESTS,
                json!({
                    "error": lang.err_too_many_attempts(retry_after_seconds),
                    "retryAfterSeconds": retry_after_seconds,
                }),
            );
            if let Ok(hv) = HeaderValue::from_str(&retry_after_seconds.to_string()) {
                res.headers_mut().insert(header::RETRY_AFTER, hv);
            }
            res
        }
        VerifyOtpOutcome::QrRequired => json_response(
            StatusCode::FORBIDDEN,
            json!({
                "error": lang.err_scan_before_otp(),
                "qrRequired": true,
            }),
        ),
        VerifyOtpOutcome::NetworkMismatch => json_response(
            StatusCode::FORBIDDEN,
            json!({
                "error": lang.err_network_mismatch(),
                "qrRequired": true,
                "networkMismatch": true,
            }),
        ),
        VerifyOtpOutcome::PairLocked => json_response(
            StatusCode::UNAUTHORIZED,
            json!({
                "error": lang.err_pair_locked(),
                "pairLocked": true,
            }),
        ),
        VerifyOtpOutcome::Expired => json_response(
            StatusCode::UNAUTHORIZED,
            json!({
                "error": lang.err_pair_expired(),
                "otpExpired": true,
            }),
        ),
        VerifyOtpOutcome::RotatedAfterFailures => json_response(
            StatusCode::UNAUTHORIZED,
            json!({
                "error": lang.err_otp_rotated(),
                "otpRotated": true,
            }),
        ),
        VerifyOtpOutcome::Invalid { remaining_attempts } => json_response(
            StatusCode::UNAUTHORIZED,
            json!({
                "error": lang.err_wrong_otp(remaining_attempts),
                "remainingAttempts": remaining_attempts,
            }),
        ),
    }
}

async fn handle_host_page(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if !is_loopback_addr(peer) {
        return json_response(
            StatusCode::FORBIDDEN,
            json!({ "error": state.request_lang(&headers).err_host_only() }),
        );
    }
    html_page_response(ASSET_HOST_HTML, state.host_lang())
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct HostInfoQuery {
    base_url: Option<String>,
}

async fn handle_host_info(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<HostInfoQuery>,
) -> Response {
    if !is_loopback_addr(peer) {
        return json_response(
            StatusCode::FORBIDDEN,
            json!({ "error": state.request_lang(&headers).err_host_only() }),
        );
    }

    let now_ms = state.now_ms();
    let (snap, invalidated) = {
        let mut auth = state.auth.lock().await;
        auth.get_snapshot(now_ms)
    };
    if invalidated {
        state.disconnect_all_device_sockets("Session expired").await;
        state.notify_host_auth_updated(false).await;
    }

    let protocol = "http";
    let endpoints: Vec<NetworkEndpoint> =
        discover_network_endpoints(state.actual_port, protocol, state.host_lang());
    // Chỉ giữ baseUrl do giao diện Host chọn nếu card mạng đó vẫn còn hoạt động
    let selected_base_url = query
        .base_url
        .filter(|s| !s.is_empty() && endpoints.iter().any(|e| e.url == *s))
        .or_else(|| endpoints.first().map(|e| e.url.clone()))
        .unwrap_or_else(|| format!("{}://localhost:{}", protocol, state.actual_port));

    let target_url = if snap.enabled && !snap.qr_used {
        Some(format!("{}/?auth={}", selected_base_url, snap.qr_token))
    } else if !snap.enabled {
        Some(selected_base_url.clone())
    } else {
        None
    };

    let qr_data_url = target_url.as_deref().and_then(render_qr_svg_data_url);
    let otp_requested = snap.pairing_status == PairingStatus::QrClaimed;
    let visible_pin = if otp_requested { snap.otp.clone() } else { None };

    let host_ws_cnt = state.host_sockets.lock().await.len();
    let dev_ws_cnt = state.device_sockets.lock().await.len();
    let presenter_state = {
        let core = state.core.lock().await;
        core.current_state.clone()
    };

    json_response(
        StatusCode::OK,
        json!({
            "port": state.actual_port,
            "protocol": protocol,
            "pin": visible_pin,
            "otpRequested": otp_requested,
            "otpEnabled": snap.enabled,
            "pairingStatus": snap.pairing_status,
            "otpExpiresAtMs": snap.otp_expires_at_ms,
            "otpRemainingSeconds": snap.otp_remaining_seconds,
            "qrUsed": snap.qr_used,
            "qrConnected": snap.qr_connected,
            "qrUsedAtMs": snap.qr_used_at_ms,
            "activeSessions": snap.active_sessions,
            "endpoints": endpoints,
            "selectedBaseUrl": selected_base_url,
            "qrTargetUrl": target_url,
            "qrDataUrl": qr_data_url,
            "connectedClients": host_ws_cnt + dev_ws_cnt,
            "externalClients": dev_ws_cnt,
            "state": presenter_state,
            "app": {
                "version": env!("CARGO_PKG_VERSION"),
                "author": env!("CARGO_PKG_AUTHORS"),
            },
        }),
    )
}

async fn handle_host_rotate_pairing(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
) -> Response {
    if !is_loopback_addr(peer) {
        return json_response(StatusCode::FORBIDDEN, json!({ "error": "Forbidden" }));
    }
    let now_ms = state.now_ms();
    let snap = {
        let mut auth = state.auth.lock().await;
        auth.rotate_pairing_pair(now_ms)
    };
    state
        .disconnect_all_device_sockets("Session replaced")
        .await;
    state.notify_host_auth_updated(false).await;

    json_response(
        StatusCode::OK,
        json!({
            "ok": true,
            "pin": snap.otp,
            "pairingStatus": snap.pairing_status,
            "qrUsed": snap.qr_used,
            "otpExpiresAtMs": snap.otp_expires_at_ms,
            "otpRemainingSeconds": snap.otp_remaining_seconds,
        }),
    )
}

async fn handle_host_revoke_sessions(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
) -> Response {
    if !is_loopback_addr(peer) {
        return json_response(StatusCode::FORBIDDEN, json!({ "error": "Forbidden" }));
    }
    let now_ms = state.now_ms();
    let (revoked_count, _) = {
        let mut auth = state.auth.lock().await;
        auth.revoke_all_sessions_and_rotate(now_ms)
    };
    state.disconnect_all_device_sockets("Session revoked").await;
    state.notify_host_auth_updated(false).await;

    json_response(
        StatusCode::OK,
        json!({
            "ok": true,
            "revokedCount": revoked_count,
        }),
    )
}

#[derive(Deserialize)]
struct HostLanguageBody {
    language: String,
}

async fn handle_host_language(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    body: Bytes,
) -> Response {
    if !is_loopback_addr(peer) {
        return json_response(StatusCode::FORBIDDEN, json!({ "error": "Forbidden" }));
    }
    let chosen = serde_json::from_slice::<HostLanguageBody>(&body)
        .ok()
        .and_then(|b| Lang::parse_exact(&b.language));
    let Some(lang) = chosen else {
        return json_response(
            StatusCode::BAD_REQUEST,
            json!({ "error": state.host_lang().err_invalid_data() }),
        );
    };
    *state
        .host_language
        .write()
        .unwrap_or_else(|e| e.into_inner()) = lang;
    if let Some(ref cb) = state.on_language_changed {
        cb(lang);
    }
    json_response(StatusCode::OK, json!({ "language": lang.as_str() }))
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum ProjectLink {
    Source,
    Issues,
}

#[derive(Deserialize)]
struct HostOpenLinkBody {
    link: ProjectLink,
}

/// Mở trang của dự án bằng trình duyệt mặc định, vì cửa sổ Tauri chặn link mở ra ngoài.
/// Chỉ nhận các link cố định để trang web khác không lợi dụng mở địa chỉ tùy ý.
async fn handle_host_open_link(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    body: Bytes,
) -> Response {
    if !is_loopback_addr(peer) {
        return json_response(StatusCode::FORBIDDEN, json!({ "error": "Forbidden" }));
    }
    let Ok(HostOpenLinkBody { link }) = serde_json::from_slice(&body) else {
        return json_response(
            StatusCode::BAD_REQUEST,
            json!({ "error": state.host_lang().err_invalid_data() }),
        );
    };
    let url = match link {
        ProjectLink::Source => env!("CARGO_PKG_REPOSITORY"),
        ProjectLink::Issues => concat!(env!("CARGO_PKG_REPOSITORY"), "/issues"),
    };
    let opened = tokio::task::spawn_blocking(move || open::that_detached(url)).await;
    if matches!(opened, Ok(Ok(()))) {
        json_response(StatusCode::OK, json!({ "ok": true }))
    } else {
        json_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            json!({ "error": "OPEN_LINK_FAILED" }),
        )
    }
}

async fn handle_host_quit_app(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
) -> Response {
    if !is_loopback_addr(peer) {
        return json_response(StatusCode::FORBIDDEN, json!({ "error": "Forbidden" }));
    }
    if let Some(ref cb) = state.on_quit_requested {
        let cb_clone = cb.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(80)).await;
            cb_clone();
        });
    }
    json_response(StatusCode::OK, json!({ "ok": true }))
}

/// Xóa các bản sao .pptx lâu không đụng tới. Không xóa hết mỗi lần khởi động vì PowerPoint có thể
/// vẫn đang mở, hoặc người dùng đã sửa và lưu ngay trên bản sao đó.
async fn remove_stale_uploads(uploads_dir: &std::path::Path) {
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

async fn handle_host_upload_pptx(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !is_loopback_addr(peer) {
        return json_response(StatusCode::FORBIDDEN, json!({ "error": "Forbidden" }));
    }
    let raw_name = headers
        .get("x-file-name")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("uploaded-deck.pptx");
    let decoded_name = urlencoding::decode(raw_name)
        .map(|c| c.into_owned())
        .unwrap_or_else(|_| raw_name.to_string());
    let clean_name = std::path::Path::new(&decoded_name)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "uploaded-deck.pptx".to_string());

    let parsed_slides = match parse_pptx_bytes(&body) {
        Ok(s) if !s.is_empty() => s,
        _ => {
            return json_response(
                StatusCode::BAD_REQUEST,
                json!({ "error": state.host_lang().err_unreadable_pptx() }),
            );
        }
    };

    let mut sha = Sha1::new();
    sha.update(clean_name.as_bytes());
    sha.update(&body);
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

    let saved_path = state.uploads_dir.join(final_disk_name);
    let _ = tokio::fs::create_dir_all(&state.uploads_dir).await;
    let _ = tokio::fs::write(&saved_path, &body).await;
    remove_stale_uploads(&state.uploads_dir).await;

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
        let mut core = state.core.lock().await;
        core.standalone_deck = Some(StandaloneDeck {
            deck_id,
            deck_name: clean_name.clone(),
            file_path: saved_path,
            slides,
            current_slide: 1,
            screen_mode: ScreenMode::Standalone,
        });
    }

    state.sync_presenter_state(true).await;

    json_response(
        StatusCode::OK,
        json!({
            "ok": true,
            "deckName": clean_name,
            "totalSlides": total_slides,
        }),
    )
}

async fn handle_slide_preview(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    AxumPath((deck_id, slide_file)): AxumPath<(String, String)>,
) -> Response {
    if !is_loopback_addr(peer) && !is_authenticated_request(&state, &headers, peer).await {
        return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
    }

    let Some(idx_str) = slide_file
        .strip_suffix(".svg")
        .or_else(|| slide_file.strip_suffix(".png"))
    else {
        return (StatusCode::NOT_FOUND, "Not found").into_response();
    };
    let slide_idx = idx_str.parse::<usize>().unwrap_or(1);
    let lang = state.request_lang(&headers);

    if let Some(svg) = state.slide_visual(&deck_id, slide_idx, lang).await {
        // deck_id đổi theo nội dung tệp nên trình duyệt được phép giữ lại ảnh
        return slide_svg_response(svg, "private, max-age=3600");
    }

    let (slide_opt, total_slides, deck_name) = {
        let core = state.core.lock().await;
        let found = core
            .current_state
            .slides
            .iter()
            .find(|s| s.index == slide_idx)
            .cloned()
            .or_else(|| core.current_state.slides.first().cloned());
        (
            found,
            core.current_state.total_slides,
            core.current_state.deck_name.clone(),
        )
    };

    let Some(slide) = slide_opt else {
        return (StatusCode::NOT_FOUND, "Slide not found").into_response();
    };

    let svg_str = render_slide_preview_svg(&slide, total_slides, &deck_name, lang);
    slide_svg_response(Bytes::from(svg_str), "no-cache")
}

fn slide_svg_response(svg: Bytes, cache_control: &'static str) -> Response {
    let mut res = (StatusCode::OK, svg).into_response();
    let h = res.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("image/svg+xml; charset=utf-8"),
    );
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; style-src 'unsafe-inline'; img-src data:"),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache_control));
    h.insert(header::VARY, HeaderValue::from_static("Accept-Language"));
    res
}

async fn handle_api_state(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if !is_loopback_addr(peer) && !is_authenticated_request(&state, &headers, peer).await {
        return json_response(
            StatusCode::UNAUTHORIZED,
            json!({ "error": state.request_lang(&headers).err_not_authenticated() }),
        );
    }
    let st = { state.core.lock().await.current_state.clone() };
    json_response(StatusCode::OK, serde_json::to_value(st).unwrap_or(json!({})))
}

#[derive(Deserialize, Default)]
struct WsQuery {
    role: Option<String>,
}

fn origin_matches_host(headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) else {
        return true;
    };
    let Some(host) = headers.get(header::HOST).and_then(|v| v.to_str().ok()) else {
        return true;
    };
    let stripped = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))
        .unwrap_or("");
    let origin_host = stripped.split('/').next().unwrap_or("");
    !origin_host.is_empty() && origin_host.eq_ignore_ascii_case(host)
}

async fn handle_ws_upgrade(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<WsQuery>,
    ws: WebSocketUpgrade,
) -> Response {
    if !origin_matches_host(&headers) {
        return (StatusCode::FORBIDDEN, "Forbidden origin").into_response();
    }

    let is_loopback = is_loopback_addr(peer);
    if !is_loopback && !is_authenticated_request(&state, &headers, peer).await {
        return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
    }

    let is_host_socket = is_loopback && query.role.as_deref() == Some("host");
    ws.on_upgrade(move |socket| run_ws_connection(socket, state, is_host_socket))
}

async fn run_ws_connection(socket: WebSocket, state: Arc<AppState>, is_host_socket: bool) {
    let ws_id = state.next_ws_id.fetch_add(1, Ordering::Relaxed);
    let (mut ws_sink, mut ws_stream) = socket.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<WsOut>();

    if is_host_socket {
        state.host_sockets.lock().await.insert(ws_id, tx.clone());
    } else {
        state.device_sockets.lock().await.insert(ws_id, tx.clone());
    }

    // Gửi trạng thái khởi tạo ngay khi kết nối
    {
        let initial_payload = {
            let mut core = state.core.lock().await;
            core.current_state.timer = core.timer.clone();
            core.current_state.server_time_ms = state.now_ms();
            json!({
                "type": "state",
                "state": core.current_state,
            })
            .to_string()
        };
        let _ = tx.send(WsOut::Text(initial_payload));
    }

    let writer_task = tokio::spawn(async move {
        while let Some(cmd) = rx.recv().await {
            match cmd {
                WsOut::Text(text) => {
                    if ws_sink.send(Message::Text(text)).await.is_err() {
                        break;
                    }
                }
                WsOut::Close4001(reason) => {
                    let _ = ws_sink
                        .send(Message::Close(Some(CloseFrame {
                            code: 4001,
                            reason: reason.into(),
                        })))
                        .await;
                    break;
                }
            }
        }
    });

    let state_for_reader = state.clone();
    while let Some(Ok(msg)) = ws_stream.next().await {
        if let Message::Text(raw) = msg {
            if let Ok(action) = serde_json::from_str::<ClientActionMessage>(&raw) {
                state_for_reader.handle_client_action(action).await;
            }
        } else if matches!(msg, Message::Close(_)) {
            break;
        }
    }

    if is_host_socket {
        state.host_sockets.lock().await.remove(&ws_id);
    } else {
        state.device_sockets.lock().await.remove(&ws_id);
    }
    writer_task.abort();
}

pub struct RunningPresenterServer {
    pub port: u16,
    pub state: Arc<AppState>,
    shutdown_tx: Option<oneshot::Sender<()>>,
    poll_handle: JoinHandle<()>,
    serve_handle: JoinHandle<()>,
}

impl RunningPresenterServer {
    pub async fn get_auth_snapshot(&self) -> AuthSnapshot {
        let now_ms = self.state.now_ms();
        let (snap, _) = self.state.auth.lock().await.get_snapshot(now_ms);
        snap
    }

    pub async fn revoke_and_rotate(&self) -> AuthSnapshot {
        let now_ms = self.state.now_ms();
        let (_, snap) = self
            .state
            .auth
            .lock()
            .await
            .revoke_all_sessions_and_rotate(now_ms);
        self.state
            .disconnect_all_device_sockets("Session revoked")
            .await;
        self.state.notify_host_auth_updated(false).await;
        snap
    }

    pub async fn stop(mut self) {
        self.poll_handle.abort();
        self.state
            .disconnect_all_sockets("Server stopped")
            .await;
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
        let _ = self.serve_handle.await;
    }
}

pub async fn start_presenter_server(
    options: ServerOptions,
) -> Result<RunningPresenterServer, String> {
    let bind_addr = SocketAddr::from(([0, 0, 0, 0], options.port));
    let listener = TcpListener::bind(bind_addr)
        .await
        .map_err(|e| format!("BIND_FAILED({}): {}", options.port, e))?;
    let actual_port = listener
        .local_addr()
        .map_err(|e| e.to_string())?
        .port();

    let uploads_dir = options.cache_dir.join("uploads");
    let _ = tokio::fs::create_dir_all(&uploads_dir).await;
    remove_stale_uploads(&uploads_dir).await;

    let clock_fn = options
        .clock_fn
        .unwrap_or_else(|| Arc::new(now_unix_ms));
    let init_now = (clock_fn)();

    let timer = TimerState {
        status: TimerStatus::Idle,
        target_seconds: 15 * 60,
        accumulated_ms: 0,
        started_at_ms: None,
    };

    let initial_state = empty_presenter_state(false, timer.clone(), init_now);

    let app_state = Arc::new(AppState {
        actual_port,
        enable_powerpoint_polling: options.enable_powerpoint_polling,
        uploads_dir,
        ppt_bridge: MacPowerPointBridge::new(options.cache_dir.join("slides")),
        auth: Mutex::new(AuthManager::new(options.auth_config, init_now)),
        slide_visuals: Mutex::new(SlideVisualCache::default()),
        core: Mutex::new(MutablePresenterCore {
            standalone_deck: None,
            timer,
            current_state: initial_state,
            last_state_signature: String::new(),
        }),
        poll_in_flight: AtomicBool::new(false),
        next_ws_id: AtomicU64::new(1),
        host_sockets: Mutex::new(HashMap::new()),
        device_sockets: Mutex::new(HashMap::new()),
        host_window_visible: options.host_window_visible,
        clock_fn,
        on_quit_requested: options.on_quit_requested,
        host_language: RwLock::new(options.language),
        on_language_changed: options.on_language_changed,
    });

    app_state.sync_presenter_state(true).await;

    let router = Router::new()
        .route("/", any(handle_root))
        .route(
            "/styles.css",
            get(|| async { static_asset_response(ASSET_STYLES_CSS, "text/css; charset=utf-8") }),
        )
        .route(
            "/app.js",
            get(|| async {
                static_asset_response(ASSET_APP_JS, "application/javascript; charset=utf-8")
            }),
        )
        .route(
            "/i18n.js",
            get(|| async {
                static_asset_response(ASSET_I18N_JS, "application/javascript; charset=utf-8")
            }),
        )
        .route(
            "/host.js",
            get(|| async {
                static_asset_response(ASSET_HOST_JS, "application/javascript; charset=utf-8")
            }),
        )
        .route(
            "/manifest.webmanifest",
            get(|| async {
                static_asset_response(ASSET_MANIFEST, "application/manifest+json; charset=utf-8")
            }),
        )
        .route(
            "/icon.svg",
            get(|| async {
                static_asset_response(ASSET_ICON_SVG, "image/svg+xml; charset=utf-8")
            }),
        )
        .route(
            "/favicon-32x32.png",
            get(|| async { static_asset_response(ASSET_FAVICON_32, "image/png") }),
        )
        .route(
            "/apple-touch-icon.png",
            get(|| async { static_asset_response(ASSET_APPLE_ICON, "image/png") }),
        )
        .route(
            "/icon-192.png",
            get(|| async { static_asset_response(ASSET_ICON_192, "image/png") }),
        )
        .route(
            "/icon-512.png",
            get(|| async { static_asset_response(ASSET_ICON_512, "image/png") }),
        )
        .route("/keepawake.mp4", get(handle_keepawake_mp4))
        .route("/api/session", get(handle_api_session))
        .route("/api/auth", post(handle_api_auth))
        .route("/api/auth/request-otp-display", post(handle_request_otp_display))
        .route("/api/state", get(handle_api_state))
        .route("/api/slides/:deck_id/:slide_file", get(handle_slide_preview))
        .route("/host", get(handle_host_page))
        .route("/api/host/info", get(handle_host_info))
        .route("/api/host/rotate-pairing", post(handle_host_rotate_pairing))
        .route("/api/host/rotate-qr", post(handle_host_rotate_pairing))
        .route("/api/host/rotate-otp", post(handle_host_rotate_pairing))
        .route("/api/host/revoke-sessions", post(handle_host_revoke_sessions))
        .route("/api/host/language", post(handle_host_language))
        .route("/api/host/open-link", post(handle_host_open_link))
        .route("/api/host/quit-app", post(handle_host_quit_app))
        .route(
            "/api/host/upload-pptx",
            post(handle_host_upload_pptx).layer(DefaultBodyLimit::max(MAX_UPLOAD_BYTES)),
        )
        .route("/ws", get(handle_ws_upgrade))
        .with_state(app_state.clone());

    let poll_state = app_state.clone();
    let poll_handle = tokio::spawn(async move {
        let mut interval = tokio::time::interval(ACTIVE_POLL_INTERVAL);
        let mut last_sync = Instant::now();
        loop {
            interval.tick().await;
            // Vẫn kiểm tra theo nhịp nhanh để đồng bộ lại ngay khi có thiết bị vào hoặc cửa sổ hiện
            if last_sync.elapsed() < IDLE_POLL_INTERVAL && poll_state.is_unwatched().await {
                continue;
            }
            poll_state.sync_presenter_state(false).await;
            last_sync = Instant::now();
        }
    });

    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
    let serve_handle = tokio::spawn(async move {
        let make_svc = router.into_make_service_with_connect_info::<SocketAddr>();
        let _ = axum::serve(listener, make_svc)
            .with_graceful_shutdown(async {
                let _ = shutdown_rx.await;
            })
            .await;
    });

    Ok(RunningPresenterServer {
        port: actual_port,
        state: app_state,
        shutdown_tx: Some(shutdown_tx),
        poll_handle,
        serve_handle,
    })
}
