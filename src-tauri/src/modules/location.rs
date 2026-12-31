//! Vị trí của máy tính theo dịch vụ định vị của hệ điều hành.

use crate::settings::WeatherPlace;

#[cfg_attr(target_os = "macos", path = "location/macos.rs")]
#[cfg_attr(target_os = "windows", path = "location/windows.rs")]
#[cfg_attr(
    not(any(target_os = "macos", target_os = "windows")),
    path = "location/unsupported.rs"
)]
mod platform;

pub use platform::Locator;

#[derive(Debug, Clone, PartialEq)]
pub enum Located {
    /// Tên địa điểm để trống nếu hệ điều hành không cho biết.
    Found(WeatherPlace),
    /// Đang chờ người dùng trả lời hộp thoại xin quyền.
    Asking,
    Unavailable,
}

/// Giữ hai số lẻ (khoảng 1 km): đủ cho thời tiết mà không gửi vị trí chính xác ra ngoài.
#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
fn found(name: String, latitude: f64, longitude: f64) -> Located {
    let coarse = |degrees: f64| (degrees * 100.0).round() / 100.0;
    Located::Found(WeatherPlace {
        name,
        latitude: coarse(latitude),
        longitude: coarse(longitude),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_position_is_never_exposed() {
        let Located::Found(place) = found(String::new(), 10.776_889, -106.700_806) else {
            panic!("must be found");
        };
        assert_eq!((place.latitude, place.longitude), (10.78, -106.7));
    }
}
