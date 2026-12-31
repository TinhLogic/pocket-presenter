//! Bài đang phát trên Windows qua GlobalSystemMediaTransportControls (cùng nguồn với khung nhạc trên
//! màn hình khóa), nên nhận được mọi ứng dụng và trình duyệt mà không cần cấu hình.

use super::{Artwork, Reading, Sample};
use crate::types::{MediaAction, PlaybackStatus};
use windows::{
    core::Result as WinResult,
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as SessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as WinStatus,
    },
    Storage::Streams::DataReader,
    Win32::{
        Media::Audio::{
            eConsole, eRender, Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator,
            MMDeviceEnumerator,
        },
        System::{
            Com::{CoCreateInstance, CLSCTX_ALL},
            WinRT::{RoInitialize, RO_INIT_MULTITHREADED},
        },
    },
};

/// Khoảng cách giữa mốc 1601 của Windows và mốc 1970 của Unix, tính bằng đơn vị 100 ns.
const UNIX_EPOCH_IN_WINDOWS_TICKS: i64 = 116_444_736_000_000_000;
const TICKS_PER_MS: i64 = 10_000;

#[derive(Default)]
pub(super) struct Player {
    /// Mã ứng dụng (AUMID) của trình phát đang hiển thị.
    current: Option<String>,
}

impl Player {
    pub async fn read(&mut self) -> Reading {
        let previous = self.current.clone();
        let (found, volume) = run_blocking(move || {
            (
                read_best_session(previous.as_deref()).ok().flatten(),
                read_volume().ok(),
            )
        })
        .await
        .unwrap_or_default();
        self.current = found.as_ref().map(|(app_id, _)| app_id.clone());
        Reading {
            sample: found.map(|(_, sample)| sample),
            volume,
            issue: None,
        }
    }

    pub async fn act(&mut self, action: MediaAction) {
        let current = self.current.clone();
        let _ = run_blocking(move || match action {
            MediaAction::MediaVolume { percent } => set_volume(percent),
            _ => match current.map(|id| find_session(&id)) {
                Some(Ok(Some(session))) => act_on_session(&session, action),
                _ => Ok(()),
            },
        })
        .await;
    }

    pub async fn load_artwork(&mut self) -> Option<Vec<u8>> {
        let current = self.current.clone()?;
        run_blocking(move || {
            let session = find_session(&current).ok().flatten()?;
            read_thumbnail(&session).ok()
        })
        .await
        .flatten()
    }
}

async fn run_blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    tokio::task::spawn_blocking(move || {
        // Luồng dùng lại đã khởi tạo rồi thì lệnh này báo lỗi vô hại
        let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
        work()
    })
    .await
    .ok()
}

fn all_sessions() -> WinResult<Vec<Session>> {
    let list = SessionManager::RequestAsync()?.join()?.GetSessions()?;
    Ok(list.into_iter().collect())
}

fn find_session(app_id: &str) -> WinResult<Option<Session>> {
    Ok(all_sessions()?.into_iter().find(|s| {
        s.SourceAppUserModelId()
            .is_ok_and(|id| id.to_string_lossy() == app_id)
    }))
}

/// Trình phát đang chạy nhạc được ưu tiên, sau đó tới trình phát đang hiển thị.
fn read_best_session(previous: Option<&str>) -> WinResult<Option<(String, Sample)>> {
    let mut found: Vec<(String, Sample)> = all_sessions()?
        .iter()
        .filter_map(|s| read_session(s).ok())
        .filter(|(_, sample)| !sample.title.is_empty())
        .collect();
    found.sort_by_key(|(app_id, sample)| {
        (
            sample.status != PlaybackStatus::Playing,
            Some(app_id.as_str()) != previous,
        )
    });
    Ok(found.into_iter().next())
}

fn read_session(session: &Session) -> WinResult<(String, Sample)> {
    let app_id = session.SourceAppUserModelId()?.to_string_lossy();
    let info = session.TryGetMediaPropertiesAsync()?.join()?;
    let status = if session.GetPlaybackInfo()?.PlaybackStatus()? == WinStatus::Playing {
        PlaybackStatus::Playing
    } else {
        PlaybackStatus::Paused
    };

    let (mut position_ms, mut duration_ms) = (None, None);
    if let Ok(timeline) = session.GetTimelineProperties() {
        let end = timeline.EndTime()?.Duration / TICKS_PER_MS;
        if end > 0 {
            let mut position = timeline.Position()?.Duration / TICKS_PER_MS;
            // Ứng dụng chỉ báo vị trí lúc có thay đổi, nên phải cộng thêm thời gian đã phát từ đó
            if status == PlaybackStatus::Playing {
                let updated_ms = (timeline.LastUpdatedTime()?.UniversalTime
                    - UNIX_EPOCH_IN_WINDOWS_TICKS)
                    / TICKS_PER_MS;
                if updated_ms > 0 {
                    position += (crate::auth::now_unix_ms() as i64 - updated_ms).max(0);
                }
            }
            position_ms = Some(position.clamp(0, end) as u64);
            duration_ms = Some(end as u64);
        }
    }

    let sample = Sample {
        source: source_label(&app_id),
        status,
        title: info.Title()?.to_string_lossy(),
        artist: info.Artist()?.to_string_lossy(),
        album: info.AlbumTitle()?.to_string_lossy(),
        position_ms,
        duration_ms,
        artwork: if info.Thumbnail().is_ok() {
            Artwork::FromPlayer
        } else {
            Artwork::None
        },
    };
    Ok((app_id, sample))
}

fn source_label(app_id: &str) -> String {
    let lower = app_id.to_ascii_lowercase();
    for (needle, label) in [
        ("spotify", "Spotify"),
        ("applemusic", "Apple Music"),
        ("msedge", "Edge"),
        ("chrome", "Chrome"),
        ("firefox", "Firefox"),
        ("zunemusic", "Media Player"),
    ] {
        if lower.contains(needle) {
            return label.to_string();
        }
    }
    // `Vendor.App_hash!Main` hoặc `player.exe`
    let name = app_id.split(['!', '_']).next().unwrap_or(app_id);
    let name = name.strip_suffix(".exe").unwrap_or(name);
    name.rsplit(['.', '\\']).next().unwrap_or(name).to_string()
}

fn act_on_session(session: &Session, action: MediaAction) -> WinResult<()> {
    match action {
        MediaAction::MediaPlayPause => session.TryTogglePlayPauseAsync()?.join()?,
        MediaAction::MediaNext => session.TrySkipNextAsync()?.join()?,
        MediaAction::MediaPrev => session.TrySkipPreviousAsync()?.join()?,
        MediaAction::MediaSeek { position_ms } => session
            .TryChangePlaybackPositionAsync(
                i64::try_from(position_ms)
                    .unwrap_or(i64::MAX)
                    .saturating_mul(TICKS_PER_MS),
            )?
            .join()?,
        MediaAction::MediaSeekRelative { delta_seconds } => {
            if let Ok(timeline) = session.GetTimelineProperties() {
                let end = timeline.EndTime()?.Duration;
                let cur = timeline.Position()?.Duration;
                let next = cur
                    .saturating_add(i64::from(delta_seconds).saturating_mul(10_000_000))
                    .clamp(0, end.max(0));
                session.TryChangePlaybackPositionAsync(next)?.join()?
            } else {
                false
            }
        }
        MediaAction::MediaVolume { .. } => false,
    };
    Ok(())
}

fn read_thumbnail(session: &Session) -> WinResult<Vec<u8>> {
    let stream = session
        .TryGetMediaPropertiesAsync()?
        .join()?
        .Thumbnail()?
        .OpenReadAsync()?
        .join()?;
    let size = u32::try_from(stream.Size()?)
        .unwrap_or(u32::MAX)
        .min(super::MAX_ARTWORK_BYTES as u32);
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    let loaded = reader.LoadAsync(size)?.join()?;
    let mut bytes = vec![0u8; loaded as usize];
    reader.ReadBytes(&mut bytes)?;
    Ok(bytes)
}

fn endpoint_volume() -> WinResult<IAudioEndpointVolume> {
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        devices
            .GetDefaultAudioEndpoint(eRender, eConsole)?
            .Activate(CLSCTX_ALL, None)
    }
}

fn read_volume() -> WinResult<u8> {
    let level = unsafe { endpoint_volume()?.GetMasterVolumeLevelScalar()? };
    Ok((level * 100.0).round().clamp(0.0, 100.0) as u8)
}

fn set_volume(percent: u8) -> WinResult<()> {
    let level = f32::from(percent.min(100)) / 100.0;
    unsafe { endpoint_volume()?.SetMasterVolumeLevelScalar(level, std::ptr::null()) }
}
