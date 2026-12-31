//! Tên máy, người dùng và pin của máy tính.

use crate::types::{BatteryStatus, BoxStatus};
use starship_battery::{units::ratio::percent, Manager, State};

/// Gọi API của hệ điều hành nên phải chạy trong `spawn_blocking`.
pub fn read_box_status() -> BoxStatus {
    BoxStatus {
        device_name: whoami::devicename().unwrap_or_default(),
        user_name: whoami::username().unwrap_or_default(),
        battery: read_battery(),
    }
}

fn read_battery() -> Option<BatteryStatus> {
    let battery = Manager::new().ok()?.batteries().ok()?.find_map(Result::ok)?;
    let level = battery.state_of_charge().get::<percent>().round();
    Some(BatteryStatus {
        percent: level.clamp(0.0, 100.0) as u8,
        charging: matches!(battery.state(), State::Charging | State::Full),
    })
}
