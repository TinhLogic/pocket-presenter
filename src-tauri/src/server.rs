//! Lõi của Pocket Box: máy chủ HTTP/WebSocket, xác thực và phân phối trạng thái của các module.

use crate::auth::{
    device_label, now_unix_ms, AuthConfig, AuthManager, AuthSnapshot, ConsumeQrOutcome,
    DeviceCredential, PairingStatus, TrustedDeviceStore, VerifyOtpOutcome, TRUSTED_DEVICE_TTL_MS,
};
use crate::i18n::Lang;
use crate::network::{discover_network_endpoints, NetworkEndpoint};
use crate::modules::{
    media::MediaModule,
    presenter::{state_payload, PresenterModule},
    system_info::read_box_status,
    weather::{FindPlaceError, WeatherModule},
};
use crate::settings::SettingsStore;
use crate::slide_svg::render_slide_preview_svg;
use crate::types::{BatteryStatus, BoxStatus, ClientMessage, DeviceReport};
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
    sync::{mpsc, oneshot, Mutex, Notify},
    task::JoinHandle,
};

const SESSION_COOKIE_NAME: &str = "pb_session";
const QR_CHALLENGE_COOKIE_NAME: &str = "pb_qr_challenge";
const TRUSTED_COOKIE_NAME: &str = "pb_trusted";
const MAX_UPLOAD_BYTES: usize = 80 * 1024 * 1024;
const ACTIVE_POLL_INTERVAL: Duration = Duration::from_millis(350);
const IDLE_POLL_INTERVAL: Duration = Duration::from_secs(2);
const MEDIA_POLL_INTERVAL: Duration = Duration::from_secs(2);
const BOX_POLL_INTERVAL: Duration = Duration::from_secs(30);
const HTTP_TIMEOUT: Duration = Duration::from_secs(8);
const MAX_CITY_NAME_CHARS: usize = 80;

// Nhúng toàn bộ giao diện tĩnh public/* và bài mẫu .pptx thẳng vào file binary Rust
const ASSET_INDEX_HTML: &str = include_str!("../../public/index.html");
const ASSET_HOST_HTML: &str = include_str!("../../public/host.html");
const ASSET_STYLES_CSS: &[u8] = include_bytes!("../../public/styles.css");
const ASSET_BOX_JS: &[u8] = include_bytes!("../../public/box.js");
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
    /// Đọc nhạc đang phát, pin máy tính và thời tiết. Tắt thì không chạm tới ứng dụng khác và mạng.
    pub enable_live_modules: bool,
    pub cache_dir: PathBuf,
    /// Nơi lưu tùy chọn và danh sách thiết bị được nhớ; `None` thì chỉ giữ trong bộ nhớ.
    pub config_dir: Option<PathBuf>,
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
        let cache_dir = std::env::temp_dir().join("pocket-box-cache");
        Self {
            port: 4321,
            auth_config: AuthConfig::default(),
            enable_powerpoint_polling: true,
            enable_live_modules: true,
            cache_dir,
            config_dir: None,
            clock_fn: None,
            on_quit_requested: None,
            language: Lang::default(),
            on_language_changed: None,
            host_window_visible: Arc::new(AtomicBool::new(true)),
        }
    }
}

enum WsOut {
    Text(String),
    Close4001(String),
}

type HostSockets = Mutex<HashMap<u64, mpsc::UnboundedSender<WsOut>>>;

struct DeviceSocket {
    tx: mpsc::UnboundedSender<WsOut>,
    /// `None` khi trang được mở ngay trên máy tính, không qua ghép nối.
    credential: Option<DeviceCredential>,
    battery: Option<BatteryStatus>,
}

pub struct AppState {
    actual_port: u16,
    enable_live_modules: bool,
    auth: Mutex<AuthManager>,
    settings: Mutex<SettingsStore>,
    presenter: PresenterModule,
    media: MediaModule,
    weather: WeatherModule,
    box_status: Mutex<BoxStatus>,
    /// Đánh thức các vòng cập nhật nền khi có thiết bị vừa vào hoặc vừa có thay đổi.
    media_wake: Notify,
    box_wake: Notify,
    next_ws_id: AtomicU64,
    host_sockets: HostSockets,
    device_sockets: Mutex<HashMap<u64, DeviceSocket>>,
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

    /// Ngắt các thiết bị không còn quyền vào. Thiết bị được nhớ vẫn giữ kết nối khi mã QR tự đổi.
    async fn disconnect_unauthorized_devices(&self, reason: &str) {
        let now_ms = self.now_ms();
        let auth = self.auth.lock().await;
        for socket in self.device_sockets.lock().await.values() {
            let still_allowed = socket
                .credential
                .as_ref()
                .is_some_and(|c| auth.is_credential_active(c, now_ms));
            if !still_allowed {
                let _ = socket.tx.send(WsOut::Close4001(reason.to_string()));
            }
        }
    }

    /// Socket đã nâng cấp sống ngoài `axum::serve` nên tắt server không tự đóng chúng.
    async fn disconnect_all_sockets(&self, reason: &str) {
        for socket in self.device_sockets.lock().await.values() {
            let _ = socket.tx.send(WsOut::Close4001(reason.to_string()));
        }
        for tx in self.host_sockets.lock().await.values() {
            let _ = tx.send(WsOut::Close4001(reason.to_string()));
        }
    }

    async fn has_devices(&self) -> bool {
        !self.device_sockets.lock().await.is_empty()
    }

    /// Không có ai xem trạng thái: chưa thiết bị nào kết nối và cửa sổ trên máy tính đang ẩn.
    async fn is_unwatched(&self) -> bool {
        !self.host_window_visible.load(Ordering::Relaxed)
            && !self.has_devices().await
    }

    async fn send_to_devices(&self, payload: &str) {
        for socket in self.device_sockets.lock().await.values() {
            let _ = socket.tx.send(WsOut::Text(payload.to_string()));
        }
    }

    async fn broadcast_presenter(&self, force: bool) {
        let Some(payload) = self.presenter.changed_payload(force).await else {
            return;
        };
        for tx in self.host_sockets.lock().await.values() {
            let _ = tx.send(WsOut::Text(payload.clone()));
        }
        self.send_to_devices(&payload).await;
    }

    async fn sync_presenter(&self, force_broadcast: bool) {
        if self.presenter.refresh().await {
            self.broadcast_presenter(force_broadcast).await;
        }
    }

    async fn box_status_payload(&self) -> String {
        json!({ "type": "box_status", "status": *self.box_status.lock().await }).to_string()
    }

    async fn media_payload(&self) -> String {
        json!({
            "type": "media_state",
            "media": self.media.state().await,
            "serverTimeMs": self.now_ms(),
        })
        .to_string()
    }

    async fn weather_payload(&self) -> String {
        json!({
            "type": "weather_state",
            "weather": self.weather.snapshot(self.now_ms()).await,
            "serverTimeMs": self.now_ms(),
        })
        .to_string()
    }

    async fn refresh_box_status(&self) {
        let Ok(next) = tokio::task::spawn_blocking(read_box_status).await else {
            return;
        };
        let changed = {
            let mut current = self.box_status.lock().await;
            let changed = *current != next;
            *current = next;
            changed
        };
        if changed {
            self.send_to_devices(&self.box_status_payload().await).await;
        }
    }

    async fn refresh_weather(&self) {
        let chosen = self.settings.lock().await.current.weather_place.clone();
        let lang = self.host_lang();
        if self.weather.refresh(chosen, lang, self.now_ms()).await {
            self.send_to_devices(&self.weather_payload().await).await;
        }
    }

    async fn handle_client_message(self: &Arc<Self>, ws_id: u64, msg: ClientMessage) {
        match msg {
            ClientMessage::Presenter(action) => {
                if self.presenter.handle_action(action).await {
                    self.broadcast_presenter(true).await;
                }
            }
            // Chạy riêng: ứng dụng nhạc trả lời chậm thì lệnh chuyển slide tiếp theo vẫn đi ngay
            ClientMessage::Media(action) if self.enable_live_modules => {
                let state = self.clone();
                tokio::spawn(async move {
                    state.media.act(action).await;
                    state.media_wake.notify_one();
                });
            }
            ClientMessage::Media(_) => {}
            ClientMessage::Device(DeviceReport::DeviceBattery { percent, charging }) => {
                if let Some(socket) = self.device_sockets.lock().await.get_mut(&ws_id) {
                    socket.battery = Some(BatteryStatus {
                        percent: percent.min(100),
                        charging,
                    });
                }
            }
        }
    }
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

fn build_trusted_cookie(token: &str) -> String {
    format!(
        "{}={}; HttpOnly; SameSite=Strict; Path=/; Max-Age={}",
        TRUSTED_COOKIE_NAME,
        token,
        TRUSTED_DEVICE_TTL_MS / 1000
    )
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
  <title>{title} — Pocket Box</title>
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

async fn authorize_request(
    state: &AppState,
    headers: &HeaderMap,
    peer: SocketAddr,
) -> Option<DeviceCredential> {
    let cookies = parse_cookies(headers);
    state.auth.lock().await.authorize(
        cookies.get(SESSION_COOKIE_NAME).map(String::as_str),
        cookies.get(TRUSTED_COOKIE_NAME).map(String::as_str),
        &normalize_client_ip(peer),
        state.now_ms(),
    )
}

/// Trang mở trên chính máy tính được vào thẳng, thiết bị khác phải ghép nối trước.
async fn may_read(state: &AppState, headers: &HeaderMap, peer: SocketAddr) -> bool {
    is_loopback_addr(peer) || authorize_request(state, headers, peer).await.is_some()
}

/// Lệnh thay đổi thiết lập chỉ nhận từ bảng điều khiển trên máy tính. Kiểm tra cả `Origin` vì trang
/// web lạ mở trong trình duyệt của máy này cũng gửi được request tới 127.0.0.1.
fn is_host_panel_request(headers: &HeaderMap, peer: SocketAddr) -> bool {
    is_loopback_addr(peer) && origin_matches_host(headers)
}

fn redirect_home() -> Response {
    let mut res = (StatusCode::FOUND, "").into_response();
    let headers = res.headers_mut();
    insert_security_headers(headers);
    headers.insert(header::LOCATION, HeaderValue::from_static("/"));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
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

            let cookies = parse_cookies(&headers);
            let trusted_token = cookies.get(TRUSTED_COOKIE_NAME).map(String::as_str);
            let (accepted, already_allowed) = {
                let mut auth = state.auth.lock().await;
                let accepted = auth.accept_trusted_scan(&auth_token, trusted_token, now_ms);
                (accepted, auth.trusted.verify(trusted_token, now_ms).is_some())
            };
            if accepted {
                state.notify_host_auth_updated(false).await;
            }
            if already_allowed {
                return redirect_home();
            }

            let (outcome, sessions_invalidated) = {
                let mut auth = state.auth.lock().await;
                auth.consume_qr_token(&auth_token, &client_ip, now_ms)
            };
            if sessions_invalidated {
                state.disconnect_unauthorized_devices("Session expired").await;
            }

            return match outcome {
                ConsumeQrOutcome::Success {
                    challenge_token, ..
                } => {
                    state.notify_host_auth_updated(false).await;
                    let mut res = redirect_home();
                    if let Some(token) = challenge_token {
                        if let Ok(hv) = HeaderValue::from_str(&build_qr_challenge_cookie(&token)) {
                            res.headers_mut().insert(header::SET_COOKIE, hv);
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

    let (credential, pin_required, qr_scanned, network_mismatch, snap, invalidated) = {
        let mut auth = state.auth.lock().await;
        let credential = auth.authorize(
            cookies.get(SESSION_COOKIE_NAME).map(String::as_str),
            cookies.get(TRUSTED_COOKIE_NAME).map(String::as_str),
            &client_ip,
            now_ms,
        );
        let (has_challenge, inv1, mismatch) = auth.check_qr_challenge_status(
            cookies.get(QR_CHALLENGE_COOKIE_NAME).map(String::as_str),
            &client_ip,
            now_ms,
        );
        let (snap, inv2) = auth.get_snapshot(now_ms);
        (credential, auth.is_enabled(), has_challenge, mismatch, snap, inv1 || inv2)
    };

    if invalidated {
        state.disconnect_unauthorized_devices("Session expired").await;
        state.notify_host_auth_updated(false).await;
    }

    json_response(
        StatusCode::OK,
        json!({
            "authenticated": is_loopback || credential.is_some(),
            "trusted": matches!(credential, Some(DeviceCredential::Trusted(_))),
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
        state.disconnect_unauthorized_devices("Session expired").await;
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

async fn handle_claim_direct_pairing(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    let lang = state.request_lang(&headers);
    if !origin_matches_host(&headers) {
        return json_response(
            StatusCode::FORBIDDEN,
            json!({ "error": lang.err_invalid_data() }),
        );
    }

    let client_ip = normalize_client_ip(peer);
    let now_ms = state.now_ms();
    let (outcome, sessions_invalidated) = {
        let mut auth = state.auth.lock().await;
        auth.claim_direct_pairing(&client_ip, now_ms)
    };
    if sessions_invalidated {
        state
            .disconnect_unauthorized_devices("Session expired")
            .await;
    }

    match outcome {
        ConsumeQrOutcome::Success {
            challenge_token, ..
        } => {
            state.notify_host_auth_updated(true).await;
            let mut res = json_response(StatusCode::OK, json!({ "ok": true }));
            if let Some(token) = challenge_token {
                if let Ok(hv) = HeaderValue::from_str(&build_qr_challenge_cookie(&token)) {
                    res.headers_mut().append(header::SET_COOKIE, hv);
                }
            }
            res
        }
        ConsumeQrOutcome::AlreadyUsed => json_response(
            StatusCode::CONFLICT,
            json!({
                "error": lang.err_claim_busy(),
                "pairLocked": true,
            }),
        ),
        ConsumeQrOutcome::Locked {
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
        ConsumeQrOutcome::Expired | ConsumeQrOutcome::Invalid => json_response(
            StatusCode::CONFLICT,
            json!({ "error": lang.err_pair_expired() }),
        ),
    }
}

#[derive(Deserialize)]
struct AuthRequestBody {
    otp: Option<String>,
    pin: Option<String>,
    /// Safari trên iPad tự nhận là máy Mac nên trang phải báo riêng.
    #[serde(default)]
    tablet: bool,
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
    let is_tablet = parsed.tablet;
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
        state.disconnect_unauthorized_devices("Session replaced")
            .await;
        state.notify_host_auth_updated(false).await;
    }

    match outcome {
        VerifyOtpOutcome::Success { session_token, .. } => {
            let remember = state.settings.lock().await.current.remember_devices;
            let trusted_token = if remember {
                let user_agent = headers
                    .get(header::USER_AGENT)
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("");
                Some(state.auth.lock().await.trusted.remember(
                    cookies.get(TRUSTED_COOKIE_NAME).map(String::as_str),
                    &device_label(user_agent, is_tablet),
                    now_ms,
                ))
            } else {
                None
            };
            if remember {
                state.notify_host_auth_updated(false).await;
            }
            let mut res = json_response(
                StatusCode::OK,
                json!({ "authenticated": true, "trusted": remember }),
            );
            let h = res.headers_mut();
            if let Some(token) = trusted_token {
                if let Ok(c) = HeaderValue::from_str(&build_trusted_cookie(&token)) {
                    h.append(header::SET_COOKIE, c);
                }
            }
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
        state.disconnect_unauthorized_devices("Session expired").await;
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
    let (dev_ws_cnt, connected) = {
        let sockets = state.device_sockets.lock().await;
        let connected: HashMap<String, Option<BatteryStatus>> = sockets
            .values()
            .filter_map(|s| match &s.credential {
                Some(DeviceCredential::Trusted(id)) => Some((id.clone(), s.battery)),
                _ => None,
            })
            .collect();
        (sockets.len(), connected)
    };
    let trusted_devices: Vec<serde_json::Value> = state
        .auth
        .lock()
        .await
        .trusted
        .list(now_ms)
        .into_iter()
        .map(|d| {
            json!({
                "id": d.device_id,
                "label": d.label,
                "lastSeenMs": d.last_seen_ms,
                "connected": connected.contains_key(&d.device_id),
                "battery": connected.get(&d.device_id).copied().flatten(),
            })
        })
        .collect();
    let settings = state.settings.lock().await.current.clone();
    let presenter_state = state.presenter.state().await;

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
            "trustedDevices": trusted_devices,
            "settings": {
                "rememberDevices": settings.remember_devices,
                "weatherCity": settings.weather_place.map(|p| p.name),
            },
            "weather": state.weather.snapshot(now_ms).await,
            "mediaIssue": state.media.state().await.issue,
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
    state.disconnect_unauthorized_devices("Session replaced")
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
        // Thiết bị được nhớ sẽ tự vào lại ngay nếu không tạm khóa, lệnh ngắt thành vô nghĩa
        auth.trusted.suspend_all();
        auth.revoke_all_sessions_and_rotate(now_ms)
    };
    state.disconnect_unauthorized_devices("Session revoked").await;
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
#[serde(rename_all = "camelCase")]
struct HostSettingsBody {
    remember_devices: Option<bool>,
    /// Chuỗi rỗng là quay về tự tìm vị trí.
    weather_city: Option<String>,
}

async fn handle_host_settings(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !is_host_panel_request(&headers, peer) {
        return json_response(StatusCode::FORBIDDEN, json!({ "error": "Forbidden" }));
    }
    let lang = state.host_lang();
    let Ok(parsed) = serde_json::from_slice::<HostSettingsBody>(&body) else {
        return json_response(
            StatusCode::BAD_REQUEST,
            json!({ "error": lang.err_invalid_data() }),
        );
    };

    let weather_place = match parsed.weather_city.as_deref().map(str::trim) {
        None => None,
        Some("") => Some(None),
        Some(city) if city.chars().count() > MAX_CITY_NAME_CHARS => {
            return json_response(
                StatusCode::BAD_REQUEST,
                json!({ "error": lang.err_city_not_found() }),
            );
        }
        Some(city) => match state.weather.find_place(city, lang).await {
            Ok(place) => Some(Some(place)),
            Err(FindPlaceError::NotFound) => {
                return json_response(
                    StatusCode::NOT_FOUND,
                    json!({ "error": lang.err_city_not_found() }),
                );
            }
            Err(FindPlaceError::Offline) => {
                return json_response(
                    StatusCode::BAD_GATEWAY,
                    json!({ "error": lang.err_weather_offline() }),
                );
            }
        },
    };

    {
        let mut settings = state.settings.lock().await;
        if let Some(remember) = parsed.remember_devices {
            settings.current.remember_devices = remember;
        }
        if let Some(place) = weather_place {
            settings.current.weather_place = place;
            state.box_wake.notify_one();
        }
        settings.save();
    }
    json_response(StatusCode::OK, json!({ "ok": true }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ForgetDeviceBody {
    /// Bỏ trống là quên tất cả.
    device_id: Option<String>,
}

async fn handle_host_forget_devices(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !is_host_panel_request(&headers, peer) {
        return json_response(StatusCode::FORBIDDEN, json!({ "error": "Forbidden" }));
    }
    let Ok(parsed) = serde_json::from_slice::<ForgetDeviceBody>(&body) else {
        return json_response(
            StatusCode::BAD_REQUEST,
            json!({ "error": state.host_lang().err_invalid_data() }),
        );
    };
    {
        let mut auth = state.auth.lock().await;
        match parsed.device_id {
            Some(id) => {
                auth.trusted.forget(&id);
            }
            None => {
                auth.trusted.forget_all();
                auth.revoke_all_sessions_and_rotate(state.now_ms());
            }
        }
    }
    state.disconnect_unauthorized_devices("Device forgotten").await;
    state.notify_host_auth_updated(false).await;
    json_response(StatusCode::OK, json!({ "ok": true }))
}

#[derive(Deserialize)]
struct ArtworkQuery {
    key: String,
}

async fn handle_media_artwork(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<ArtworkQuery>,
) -> Response {
    if !may_read(&state, &headers, peer).await {
        return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
    }
    let Some((content_type, bytes)) = state.media.artwork(&query.key).await else {
        return (StatusCode::NOT_FOUND, "Not found").into_response();
    };
    let mut res = (StatusCode::OK, bytes).into_response();
    let h = res.headers_mut();
    insert_security_headers(h);
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    // Khóa đổi theo bài nên trình duyệt được phép giữ lại ảnh
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=3600"),
    );
    res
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
    let Some((clean_name, total_slides)) = state.presenter.open_pptx(&decoded_name, &body).await
    else {
        return json_response(
            StatusCode::BAD_REQUEST,
            json!({ "error": state.host_lang().err_unreadable_pptx() }),
        );
    };
    state.broadcast_presenter(true).await;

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
    if !may_read(&state, &headers, peer).await {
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

    if let Some(svg) = state.presenter.slide_visual(&deck_id, slide_idx, lang).await {
        // deck_id đổi theo nội dung tệp nên trình duyệt được phép giữ lại ảnh
        return slide_svg_response(svg, "private, max-age=3600");
    }

    let current = state.presenter.state().await;
    let slide_opt = current
        .slides
        .iter()
        .find(|s| s.index == slide_idx)
        .or_else(|| current.slides.first());

    let Some(slide) = slide_opt else {
        return (StatusCode::NOT_FOUND, "Slide not found").into_response();
    };

    let svg_str = render_slide_preview_svg(slide, current.total_slides, &current.deck_name, lang);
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
    if !may_read(&state, &headers, peer).await {
        return json_response(
            StatusCode::UNAUTHORIZED,
            json!({ "error": state.request_lang(&headers).err_not_authenticated() }),
        );
    }
    let st = state.presenter.state().await;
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
    let credential = authorize_request(&state, &headers, peer).await;
    if !is_loopback && credential.is_none() {
        return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
    }

    let is_host_socket = is_loopback && query.role.as_deref() == Some("host");
    ws.on_upgrade(move |socket| run_ws_connection(socket, state, is_host_socket, credential))
}

async fn run_ws_connection(
    socket: WebSocket,
    state: Arc<AppState>,
    is_host_socket: bool,
    credential: Option<DeviceCredential>,
) {
    let ws_id = state.next_ws_id.fetch_add(1, Ordering::Relaxed);
    let (mut ws_sink, mut ws_stream) = socket.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<WsOut>();

    // Gửi trạng thái khởi tạo trước khi ghi danh, để gói tin mới hơn không bị xếp sau gói này
    let _ = tx.send(WsOut::Text(state_payload(&state.presenter.state().await)));
    if is_host_socket {
        state.host_sockets.lock().await.insert(ws_id, tx);
    } else {
        for payload in [
            state.box_status_payload().await,
            state.media_payload().await,
            state.weather_payload().await,
        ] {
            let _ = tx.send(WsOut::Text(payload));
        }
        if let Some(DeviceCredential::Trusted(id)) = &credential {
            state.auth.lock().await.trusted.touch(id, state.now_ms());
        }
        state.device_sockets.lock().await.insert(
            ws_id,
            DeviceSocket {
                tx,
                credential,
                battery: None,
            },
        );
        state.media_wake.notify_one();
        state.box_wake.notify_one();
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
            if let Ok(msg) = serde_json::from_str::<ClientMessage>(&raw) {
                state_for_reader.handle_client_message(ws_id, msg).await;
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

pub struct RunningBoxServer {
    pub port: u16,
    pub state: Arc<AppState>,
    shutdown_tx: Option<oneshot::Sender<()>>,
    poll_handles: Vec<JoinHandle<()>>,
    serve_handle: JoinHandle<()>,
}

impl RunningBoxServer {
    pub async fn get_auth_snapshot(&self) -> AuthSnapshot {
        let now_ms = self.state.now_ms();
        let (snap, _) = self.state.auth.lock().await.get_snapshot(now_ms);
        snap
    }

    /// Đổi sang mã QR mới để ghép thêm thiết bị. Thiết bị được nhớ vẫn giữ kết nối.
    pub async fn rotate_pairing(&self) -> AuthSnapshot {
        let now_ms = self.state.now_ms();
        let snap = self.state.auth.lock().await.rotate_pairing_pair(now_ms);
        self.state
            .disconnect_unauthorized_devices("Session replaced")
            .await;
        self.state.notify_host_auth_updated(false).await;
        snap
    }

    pub async fn stop(mut self) {
        for handle in &self.poll_handles {
            handle.abort();
        }
        self.state
            .disconnect_all_sockets("Server stopped")
            .await;
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
        let _ = self.serve_handle.await;
    }
}

pub async fn start_box_server(
    options: ServerOptions,
) -> Result<RunningBoxServer, String> {
    let bind_addr = SocketAddr::from(([0, 0, 0, 0], options.port));
    let listener = TcpListener::bind(bind_addr)
        .await
        .map_err(|e| format!("BIND_FAILED({}): {}", options.port, e))?;
    let actual_port = listener
        .local_addr()
        .map_err(|e| e.to_string())?
        .port();

    let clock_fn = options
        .clock_fn
        .unwrap_or_else(|| Arc::new(now_unix_ms));
    let init_now = (clock_fn)();

    let http = reqwest::Client::builder()
        .timeout(HTTP_TIMEOUT)
        // Ảnh bìa lấy từ địa chỉ do trang web khai, chuyển hướng sẽ lách được bước lọc địa chỉ
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| e.to_string())?;
    let config_dir = options.config_dir.as_deref();
    let auth = AuthManager::new(options.auth_config, init_now)
        .with_trusted_devices(TrustedDeviceStore::load(config_dir));

    let app_state = Arc::new(AppState {
        actual_port,
        enable_live_modules: options.enable_live_modules,
        auth: Mutex::new(auth),
        settings: Mutex::new(SettingsStore::load(config_dir)),
        presenter: PresenterModule::new(
            &options.cache_dir,
            options.enable_powerpoint_polling,
            clock_fn.clone(),
        )
        .await,
        media: MediaModule::new(http.clone()),
        weather: WeatherModule::new(http),
        box_status: Mutex::new(BoxStatus::default()),
        media_wake: Notify::new(),
        box_wake: Notify::new(),
        next_ws_id: AtomicU64::new(1),
        host_sockets: Mutex::new(HashMap::new()),
        device_sockets: Mutex::new(HashMap::new()),
        host_window_visible: options.host_window_visible,
        clock_fn,
        on_quit_requested: options.on_quit_requested,
        host_language: RwLock::new(options.language),
        on_language_changed: options.on_language_changed,
    });

    app_state.sync_presenter(true).await;

    let router = Router::new()
        .route("/", any(handle_root))
        .route(
            "/styles.css",
            get(|| async { static_asset_response(ASSET_STYLES_CSS, "text/css; charset=utf-8") }),
        )
        .route(
            "/box.js",
            get(|| async {
                static_asset_response(ASSET_BOX_JS, "application/javascript; charset=utf-8")
            }),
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
        .route("/api/auth/claim-direct", post(handle_claim_direct_pairing))
        .route("/api/auth/request-otp-display", post(handle_request_otp_display))
        .route("/api/state", get(handle_api_state))
        .route("/api/slides/:deck_id/:slide_file", get(handle_slide_preview))
        .route("/host", get(handle_host_page))
        .route("/api/host/info", get(handle_host_info))
        .route("/api/host/rotate-pairing", post(handle_host_rotate_pairing))
        .route("/api/host/rotate-qr", post(handle_host_rotate_pairing))
        .route("/api/host/rotate-otp", post(handle_host_rotate_pairing))
        .route("/api/host/revoke-sessions", post(handle_host_revoke_sessions))
        .route("/api/media/artwork", get(handle_media_artwork))
        .route("/api/host/settings", post(handle_host_settings))
        .route("/api/host/forget-devices", post(handle_host_forget_devices))
        .route("/api/host/language", post(handle_host_language))
        .route("/api/host/open-link", post(handle_host_open_link))
        .route("/api/host/quit-app", post(handle_host_quit_app))
        .route(
            "/api/host/upload-pptx",
            post(handle_host_upload_pptx).layer(DefaultBodyLimit::max(MAX_UPLOAD_BYTES)),
        )
        .route("/ws", get(handle_ws_upgrade))
        .with_state(app_state.clone());

    let mut poll_handles = vec![tokio::spawn(poll_presenter(app_state.clone()))];
    if options.enable_live_modules {
        poll_handles.push(tokio::spawn(poll_media(app_state.clone())));
        poll_handles.push(tokio::spawn(poll_box_info(app_state.clone())));
    }

    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
    let serve_handle = tokio::spawn(async move {
        let make_svc = router.into_make_service_with_connect_info::<SocketAddr>();
        let _ = axum::serve(listener, make_svc)
            .with_graceful_shutdown(async {
                let _ = shutdown_rx.await;
            })
            .await;
    });

    Ok(RunningBoxServer {
        port: actual_port,
        state: app_state,
        shutdown_tx: Some(shutdown_tx),
        poll_handles,
        serve_handle,
    })
}

async fn poll_presenter(state: Arc<AppState>) {
    let mut interval = tokio::time::interval(ACTIVE_POLL_INTERVAL);
    let mut last_sync = Instant::now();
    loop {
        interval.tick().await;
        // Vẫn kiểm tra theo nhịp nhanh để đồng bộ lại ngay khi có thiết bị vào hoặc cửa sổ hiện
        if last_sync.elapsed() < IDLE_POLL_INTERVAL && state.is_unwatched().await {
            continue;
        }
        state.sync_presenter(false).await;
        last_sync = Instant::now();
    }
}

/// Chỉ hỏi các ứng dụng nhạc khi có thiết bị đang xem, để không làm hiện hộp thoại xin quyền và
/// không tốn pin máy tính lúc chẳng ai dùng.
async fn poll_media(state: Arc<AppState>) {
    loop {
        if state.has_devices().await && state.media.refresh(|| state.now_ms()).await {
            state.send_to_devices(&state.media_payload().await).await;
        }
        let _ = tokio::time::timeout(MEDIA_POLL_INTERVAL, state.media_wake.notified()).await;
    }
}

async fn poll_box_info(state: Arc<AppState>) {
    loop {
        if state.has_devices().await {
            tokio::join!(state.refresh_box_status(), state.refresh_weather());
        }
        let _ = tokio::time::timeout(BOX_POLL_INTERVAL, state.box_wake.notified()).await;
    }
}
