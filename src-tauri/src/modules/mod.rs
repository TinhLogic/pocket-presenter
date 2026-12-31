//! Các tính năng của Pocket Box. Mỗi module tự giữ trạng thái của mình, còn `server.rs` lo
//! kết nối, xác thực và gửi trạng thái tới thiết bị.

pub mod location;
pub mod media;
pub mod presenter;
pub mod system_info;
pub mod weather;
