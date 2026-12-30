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
