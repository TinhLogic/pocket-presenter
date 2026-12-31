//! Tùy chọn của người dùng trên máy tính, lưu trong thư mục cấu hình của app.

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WeatherPlace {
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct BoxSettings {
    pub remember_devices: bool,
    /// `None` nghĩa là tự tìm vị trí theo mạng.
    pub weather_place: Option<WeatherPlace>,
}

pub struct SettingsStore {
    path: Option<PathBuf>,
    pub current: BoxSettings,
}

impl SettingsStore {
    /// `config_dir` là `None` thì chỉ giữ trong bộ nhớ.
    pub fn load(config_dir: Option<&Path>) -> Self {
        let path = config_dir.map(|d| d.join("settings.json"));
        let current = path.as_deref().and_then(read_json).unwrap_or_default();
        Self { path, current }
    }

    pub fn save(&self) {
        if let Some(path) = &self.path {
            write_json(path, &self.current);
        }
    }
}

pub(crate) fn read_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// Ghi ra tệp tạm rồi đổi tên, để app tắt giữa chừng cũng không làm hỏng tệp đang có.
pub(crate) fn write_json<T: Serialize>(path: &Path, value: &T) {
    let write = || -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(value)?)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
        }
        std::fs::rename(&tmp, path)
    };
    if let Err(e) = write() {
        eprintln!("Failed to save {}: {e}", path.display());
    }
}
