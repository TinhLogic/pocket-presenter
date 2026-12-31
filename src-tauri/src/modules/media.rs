//! Module nghe nhạc: đọc bài đang phát trên máy tính, điều khiển phát và âm lượng hệ thống.
//! Phần đọc và điều khiển riêng của từng hệ điều hành nằm trong thư mục `media/`.

use crate::types::{MediaAction, MediaIssue, MediaState, MediaTrack, PlaybackStatus};
use axum::body::Bytes;
use reqwest::{Client, Url};
use sha1::{Digest, Sha1};
use tokio::sync::Mutex;

#[cfg(target_os = "macos")]
#[path = "media/macos.rs"]
mod platform;
#[cfg(target_os = "windows")]
#[path = "media/windows.rs"]
mod platform;
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[path = "media/unsupported.rs"]
mod platform;

const MAX_ARTWORK_BYTES: usize = 8 * 1024 * 1024;

/// Nơi lấy ảnh bìa của bài đang phát.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
enum Artwork {
    #[default]
    None,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Url(String),
    /// Trình phát giữ ảnh bên trong, phải hỏi nó mới có.
    FromPlayer,
}

/// Một trình phát tại thời điểm đọc.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Sample {
    source: String,
    status: PlaybackStatus,
    title: String,
    artist: String,
    album: String,
    position_ms: Option<u64>,
    duration_ms: Option<u64>,
    artwork: Artwork,
}

impl Sample {
    fn artwork_key(&self) -> Option<String> {
        if self.artwork == Artwork::None {
            return None;
        }
        let mut sha = Sha1::new();
        for part in [&self.source, &self.title, &self.artist, &self.album] {
            sha.update(part.as_bytes());
            sha.update([0]);
        }
        if let Artwork::Url(url) = &self.artwork {
            sha.update(url.as_bytes());
        }
        Some(sha.finalize().iter().map(|b| format!("{b:02x}")).collect())
    }
}

/// Kết quả một lượt hỏi hệ điều hành.
#[derive(Default)]
struct Reading {
    sample: Option<Sample>,
    volume: Option<u8>,
    issue: Option<MediaIssue>,
}

#[derive(Default)]
struct ArtworkSlot {
    key: String,
    source: Artwork,
    loaded: Option<Bytes>,
}

pub struct MediaModule {
    http: Client,
    player: Mutex<platform::Player>,
    state: Mutex<MediaState>,
    artwork: Mutex<ArtworkSlot>,
}

impl MediaModule {
    pub fn new(http: Client) -> Self {
        Self {
            http,
            player: Mutex::new(platform::Player::default()),
            state: Mutex::new(MediaState::default()),
            artwork: Mutex::new(ArtworkSlot::default()),
        }
    }

    pub async fn state(&self) -> MediaState {
        self.state.lock().await.clone()
    }

    /// Đọc lại bài đang phát. Trả `true` khi thiết bị cần nhận trạng thái mới.
    pub async fn refresh(&self, now_ms: impl Fn() -> u64) -> bool {
        let mut player = self.player.lock().await;
        let reading = player.read().await;
        let sampled_at_ms = now_ms();

        let artwork_key = reading.sample.as_ref().and_then(Sample::artwork_key);
        if let (Some(key), Some(sample)) = (&artwork_key, &reading.sample) {
            let mut slot = self.artwork.lock().await;
            if slot.key != *key {
                *slot = ArtworkSlot {
                    key: key.clone(),
                    source: sample.artwork.clone(),
                    loaded: None,
                };
            }
        }

        let next = MediaState {
            track: reading.sample.map(|s| MediaTrack {
                source: s.source,
                status: s.status,
                title: s.title,
                artist: s.artist,
                album: s.album,
                position_ms: s.position_ms,
                duration_ms: s.duration_ms,
                artwork_url: artwork_key.map(|k| format!("/api/media/artwork?key={k}")),
            }),
            volume: reading.volume,
            issue: reading.issue,
            sampled_at_ms,
        };
        let mut state = self.state.lock().await;
        let changed = MediaState {
            sampled_at_ms: state.sampled_at_ms,
            ..next.clone()
        } != *state;
        *state = next;
        changed
    }

    pub async fn act(&self, action: MediaAction) {
        self.player.lock().await.act(action).await;
    }

    /// Ảnh bìa theo khóa trong `artwork_url`; khóa của bài cũ thì không còn ảnh.
    pub async fn artwork(&self, key: &str) -> Option<(&'static str, Bytes)> {
        let source = {
            let slot = self.artwork.lock().await;
            if slot.key != key {
                return None;
            }
            if let Some(bytes) = &slot.loaded {
                return image_type(bytes).map(|t| (t, bytes.clone()));
            }
            slot.source.clone()
        };
        let bytes = match source {
            Artwork::None => return None,
            Artwork::Url(url) => self.download_artwork(&url).await?,
            Artwork::FromPlayer => Bytes::from(self.player.lock().await.load_artwork().await?),
        };
        let content_type = image_type(&bytes)?;
        let mut slot = self.artwork.lock().await;
        if slot.key == key {
            slot.loaded = Some(bytes.clone());
        }
        Some((content_type, bytes))
    }

    async fn download_artwork(&self, raw_url: &str) -> Option<Bytes> {
        for url in artwork_candidates(raw_url) {
            if let Some(bytes) = self.fetch_artwork_bytes(url).await {
                return Some(bytes);
            }
        }
        None
    }

    async fn fetch_artwork_bytes(&self, url: Url) -> Option<Bytes> {
        let mut res = self.http.get(url).send().await.ok()?;
        if !res.status().is_success() {
            return None;
        }
        let mut body = Vec::new();
        while let Some(chunk) = res.chunk().await.ok()? {
            if body.len() + chunk.len() > MAX_ARTWORK_BYTES {
                return None;
            }
            body.extend_from_slice(&chunk);
        }
        image_type(&body)?;
        Some(Bytes::from(body))
    }
}

/// Với thumbnail YouTube (`hqdefault.jpg` 4:3 có sẵn viền đen trên/dưới), ưu tiên bản 16:9 không
/// viền (`maxresdefault.jpg` HD → `mqdefault.jpg` SD) rồi mới tới URL gốc.
fn artwork_candidates(raw_url: &str) -> Vec<Url> {
    let Some(url) = public_https_url(raw_url) else {
        return Vec::new();
    };
    let host = url.domain().unwrap_or("");
    if matches!(host, "i.ytimg.com" | "img.youtube.com") {
        let segs: Vec<&str> = url
            .path_segments()
            .map(|s| s.collect())
            .unwrap_or_default();
        if let ["vi" | "vi_webp", id, file] = segs.as_slice() {
            let letterboxed_or_default = matches!(
                *file,
                "maxresdefault.jpg"
                    | "hqdefault.jpg"
                    | "sddefault.jpg"
                    | "default.jpg"
                    | "0.jpg"
                    | "hqdefault.webp"
            );
            if letterboxed_or_default {
                let mut list = Vec::with_capacity(3);
                for variant in ["maxresdefault.jpg", "mqdefault.jpg"] {
                    if let Ok(candidate) =
                        Url::parse(&format!("https://i.ytimg.com/vi/{id}/{variant}"))
                    {
                        list.push(candidate);
                    }
                }
                if !list.contains(&url) {
                    list.push(url);
                }
                return list;
            }
        }
    }
    vec![url]
}

/// Địa chỉ ảnh do trang web đang phát nhạc tự khai, nên chỉ nhận tên miền công khai qua HTTPS để
/// trang đó không mượn app dò thiết bị trong mạng nội bộ.
fn public_https_url(raw: &str) -> Option<Url> {
    let url = Url::parse(raw).ok()?;
    let host = url.domain()?;
    let is_public = host.contains('.')
        && ![".local", ".localhost", ".internal", ".lan", ".home.arpa"]
            .iter()
            .any(|suffix| host.ends_with(suffix));
    (url.scheme() == "https" && is_public).then_some(url)
}

/// Nhận dạng theo nội dung thay vì tin `Content-Type`. SVG bị loại vì có thể chứa mã chạy được.
fn image_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(b"GIF8") {
        Some("image/gif")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artwork_only_comes_from_public_https_hosts() {
        assert!(public_https_url("https://i.scdn.co/image/abc").is_some());
        for bad in [
            "http://i.scdn.co/image/abc",
            "https://192.168.1.1/admin.png",
            "https://[::1]/a.png",
            "https://localhost/a.png",
            "https://router.local/a.png",
            "https://nas/a.png",
            "file:///etc/passwd",
            "data:image/png;base64,AAAA",
        ] {
            assert!(public_https_url(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn artwork_must_be_a_bitmap_image() {
        assert_eq!(image_type(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
        assert_eq!(image_type(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(image_type(b"<svg onload=alert(1)>"), None);
        assert_eq!(image_type(b""), None);
    }

    #[test]
    fn youtube_artwork_prefers_borderless_16x9_variants() {
        let urls: Vec<String> = artwork_candidates("https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg")
            .into_iter()
            .map(String::from)
            .collect();
        assert_eq!(
            urls,
            [
                "https://i.ytimg.com/vi/dQw4w9WgXcQ/maxresdefault.jpg",
                "https://i.ytimg.com/vi/dQw4w9WgXcQ/mqdefault.jpg",
                "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg",
            ]
        );
    }
}
