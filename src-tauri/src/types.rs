use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NoteRun {
    pub text: String,
    pub bold: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum NoteList {
    Bullet,
    /// `format` theo thuộc tính `type` của thẻ `<ol>`: `1`, `a`, `A`, `i`, `I`.
    Number { start: u32, format: char },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NoteParagraph {
    pub runs: Vec<NoteRun>,
    pub list: Option<NoteList>,
    pub level: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SlideData {
    pub index: usize,
    pub title: String,
    pub body_lines: Vec<String>,
    pub notes: String,
    /// Ghi chú kèm chữ đậm và danh sách; rỗng khi `notes` không có định dạng nào.
    pub note_paragraphs: Vec<NoteParagraph>,
    pub preview_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RawSlide {
    pub index: usize,
    pub title: String,
    pub body_lines: Vec<String>,
    pub notes: String,
    pub note_paragraphs: Vec<NoteParagraph>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ScreenMode {
    Running,
    Black,
    White,
    Paused,
    Editor,
    Standalone,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum SourceKind {
    PowerpointLive,
    PptxFile,
    Empty,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum SlideShowLaunchMode {
    Fullscreen,
    Window,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum TimerStatus {
    Idle,
    Running,
    Paused,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TimerState {
    pub status: TimerStatus,
    pub target_seconds: u64,
    pub accumulated_ms: u64,
    pub started_at_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresenterState {
    pub deck_id: String,
    pub deck_name: String,
    pub source: SourceKind,
    pub powerpoint_running: bool,
    pub slide_show_active: bool,
    pub can_launch_power_point: bool,
    pub current_slide: usize,
    pub total_slides: usize,
    pub screen_mode: ScreenMode,
    pub slides: Vec<SlideData>,
    pub timer: TimerState,
    pub server_time_ms: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientActionMessage {
    Next,
    Prev,
    Goto {
        slide: Option<i64>,
    },
    ToggleBlack,
    ToggleWhite,
    StartShow {
        mode: Option<SlideShowLaunchMode>,
    },
    ExitShow,
    TimerStart,
    TimerPause,
    TimerReset,
    #[serde(rename_all = "camelCase")]
    TimerTarget {
        target_seconds: Option<i64>,
    },
    Refresh,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BatteryStatus {
    pub percent: u8,
    pub charging: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BoxStatus {
    pub device_name: String,
    pub user_name: String,
    /// `None` khi máy tính không có pin.
    pub battery: Option<BatteryStatus>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum PlaybackStatus {
    Playing,
    Paused,
    /// Biết tên bài nhưng không đọc được trạng thái phát (trình duyệt chưa cho phép chạy JavaScript).
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MediaTrack {
    pub source: String,
    pub status: PlaybackStatus,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub position_ms: Option<u64>,
    pub duration_ms: Option<u64>,
    pub artwork_url: Option<String>,
}

/// Quyền còn thiếu trên máy tính khiến app không đọc hoặc điều khiển được nhạc đầy đủ.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum MediaIssueKind {
    BrowserJavascript,
    Automation,
    Accessibility,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MediaIssue {
    pub kind: MediaIssueKind,
    pub app: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MediaState {
    pub track: Option<MediaTrack>,
    /// Âm lượng hệ thống 0–100; `None` khi thiết bị âm thanh không cho chỉnh (ví dụ màn hình HDMI).
    pub volume: Option<u8>,
    pub issue: Option<MediaIssue>,
    /// Thời điểm đo `position_ms`, để thiết bị tự chạy tiếp thanh tiến độ.
    pub sampled_at_ms: u64,
}

/// Vì sao thời tiết đang hiện ở nơi này.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum PlaceSource {
    /// Người dùng tự nhập thành phố.
    Chosen,
    /// Dịch vụ định vị của máy tính.
    Device,
    /// Đoán theo địa chỉ IP, có thể sai cả tỉnh thành.
    Network,
    /// Địa điểm mặc định (TP. Hồ Chí Minh) khi chưa lấy được vị trí chính xác từ máy tính.
    Default,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WeatherSnapshot {
    /// Có thể để trống khi hệ điều hành chỉ cho biết tọa độ.
    pub place: String,
    pub source: PlaceSource,
    pub temperature: f64,
    pub apparent_temperature: f64,
    pub high: f64,
    pub low: f64,
    /// Mã thời tiết WMO.
    pub code: u16,
    pub is_day: bool,
    pub fetched_at_ms: u64,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MediaAction {
    MediaPlayPause,
    MediaNext,
    MediaPrev,
    #[serde(rename_all = "camelCase")]
    MediaSeek {
        position_ms: u64,
    },
    #[serde(rename_all = "camelCase")]
    MediaSeekRelative {
        delta_seconds: i32,
    },
    MediaVolume {
        percent: u8,
    },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DeviceReport {
    DeviceBattery { percent: u8, charging: bool },
}

/// Mọi gói tin thiết bị gửi lên qua WebSocket.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum ClientMessage {
    Presenter(ClientActionMessage),
    Media(MediaAction),
    Device(DeviceReport),
}
