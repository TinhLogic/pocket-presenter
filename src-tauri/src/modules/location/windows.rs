use super::{found, Located};
use crate::i18n::Lang;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};
use windows::{
    core::Result as WinResult,
    Devices::Geolocation::{BasicGeoposition, Geolocator},
    Foundation::TimeSpan,
    Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED},
};

const WAIT: Duration = Duration::from_secs(10);
const TICKS_PER_SECOND: i64 = 10_000_000;

#[derive(Default)]
pub struct Locator {
    /// Hộp thoại xin quyền có thể mở rất lâu, không được chồng thêm lượt hỏi mới lên nó.
    busy: Arc<AtomicBool>,
}

impl Locator {
    /// Windows không cho biết tên địa điểm nếu app không có khóa dịch vụ bản đồ, nên tên để trống.
    pub async fn locate(&self, _lang: Lang) -> Located {
        if self.busy.swap(true, Ordering::SeqCst) {
            return Located::Asking;
        }
        let busy = self.busy.clone();
        let work = tokio::task::spawn_blocking(move || {
            // Luồng dùng lại đã khởi tạo rồi thì lệnh này báo lỗi vô hại
            let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
            let position = read_position();
            busy.store(false, Ordering::SeqCst);
            position
        });
        match tokio::time::timeout(WAIT, work).await {
            Ok(Ok(Ok(p))) => found(String::new(), p.Latitude, p.Longitude),
            Ok(_) => Located::Unavailable,
            Err(_) => Located::Asking,
        }
    }
}

fn read_position() -> WinResult<BasicGeoposition> {
    let max_age = TimeSpan {
        Duration: 600 * TICKS_PER_SECOND,
    };
    let timeout = TimeSpan {
        Duration: 8 * TICKS_PER_SECOND,
    };
    Geolocator::new()?
        .GetGeopositionAsyncWithAgeAndTimeout(max_age, timeout)?
        .join()?
        .Coordinate()?
        .Point()?
        .Position()
}
