//! Ngôn ngữ giao diện và các chuỗi hiển thị sinh ra từ phía Rust.
//! Chuỗi của trang web nằm ở `public/i18n.js`.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Lang {
    #[default]
    Vi,
    En,
}

impl Lang {
    /// Tiếng Việt cho mọi biến thể `vi`, các ngôn ngữ còn lại dùng tiếng Anh.
    pub fn from_tag(tag: &str) -> Self {
        let primary = tag.trim().split(['-', '_']).next().unwrap_or("");
        if primary.eq_ignore_ascii_case("vi") {
            Lang::Vi
        } else {
            Lang::En
        }
    }

    /// Chỉ nhận đúng mã đã hỗ trợ, dùng cho giá trị người dùng chọn.
    pub fn parse_exact(code: &str) -> Option<Self> {
        match code.trim() {
            "vi" => Some(Lang::Vi),
            "en" => Some(Lang::En),
            _ => None,
        }
    }

    /// Ngôn ngữ đứng đầu header (trình duyệt xếp theo thứ tự ưu tiên của người dùng).
    pub fn from_accept_language(header: Option<&str>, fallback: Self) -> Self {
        let first = header
            .and_then(|h| h.split(',').next())
            .and_then(|item| item.split(';').next())
            .map(str::trim)
            .unwrap_or("");
        if first.is_empty() || first == "*" {
            fallback
        } else {
            Self::from_tag(first)
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Lang::Vi => "vi",
            Lang::En => "en",
        }
    }

    fn pick(self, vi: &'static str, en: &'static str) -> &'static str {
        match self {
            Lang::Vi => vi,
            Lang::En => en,
        }
    }

    // Menu trên thanh menu / khay hệ thống

    pub fn tray_running(self, port: u16) -> String {
        match self {
            Lang::Vi => format!("Đang chạy — cổng {port}"),
            Lang::En => format!("Running — port {port}"),
        }
    }

    pub fn tray_paused(self) -> &'static str {
        self.pick("Server đang tạm dừng", "Server paused")
    }

    pub fn tray_open_panel(self) -> &'static str {
        self.pick("Mở bảng điều phối", "Open Control Panel")
    }

    pub fn tray_pause_server(self) -> &'static str {
        self.pick("Tạm dừng Server", "Pause Server")
    }

    pub fn tray_resume_server(self) -> &'static str {
        self.pick("Bật lại Server", "Resume Server")
    }

    pub fn tray_new_qr(self) -> &'static str {
        self.pick("Tạo mã QR mới", "Create New QR Code")
    }

    pub fn tray_quit(self) -> &'static str {
        self.pick("Tắt hẳn & Thoát", "Quit Pocket Presenter")
    }

    // Nhãn mạng

    pub fn net_main(self) -> &'static str {
        self.pick("Wi-Fi / LAN chính", "Main Wi-Fi / LAN")
    }

    pub fn net_lan(self) -> &'static str {
        self.pick("Mạng LAN", "LAN")
    }

    pub fn net_other(self) -> &'static str {
        self.pick("Mạng nội bộ", "Local network")
    }

    // Nhãn vẽ trong ảnh slide

    pub fn slide_picture(self) -> &'static str {
        self.pick("Hình ảnh", "Picture")
    }

    pub fn slide_chart(self) -> &'static str {
        self.pick("Biểu đồ", "Chart")
    }

    pub fn slide_embedded_object(self) -> &'static str {
        self.pick("Đối tượng nhúng", "Embedded object")
    }

    pub fn slide_has_notes(self) -> &'static str {
        self.pick("Slide có ghi chú diễn giả", "This slide has speaker notes")
    }

    pub fn slide_no_text(self) -> &'static str {
        self.pick("Slide không có văn bản phụ", "This slide has no body text")
    }

    // Trang từ chối QR

    pub fn qr_open_otp(self) -> &'static str {
        self.pick("Mở màn hình nhập OTP", "Go to the OTP screen")
    }

    pub fn qr_used_title(self) -> &'static str {
        self.pick("Mã QR đã được quét kết nối", "QR code already used")
    }

    pub fn qr_used_desc(self) -> &'static str {
        self.pick(
            "Mã QR chỉ dùng một lần và đã có thiết bị quét trước đó. Bấm Tạo mã QR mới trên máy tính nếu cần kết nối lại",
            "Each QR code works once, and a device has already scanned this one. To connect again, press Create new QR code on the computer",
        )
    }

    pub fn qr_expired_title(self) -> &'static str {
        self.pick("Mã QR đã hết hạn", "QR code expired")
    }

    pub fn qr_expired_desc(self) -> &'static str {
        self.pick(
            "Mã QR này đã hết hiệu lực và máy tính vừa tạo mã mới. Quét lại mã QR mới để tiếp tục",
            "This QR code is no longer valid and the computer has created a new one. Scan the new QR code to continue",
        )
    }

    pub fn qr_locked_title(self) -> &'static str {
        self.pick("Tạm khóa truy cập QR", "QR access temporarily locked")
    }

    pub fn qr_locked_desc(self, seconds: u64) -> String {
        match self {
            Lang::Vi => {
                format!("Quá nhiều lượt thử mã QR không hợp lệ — thử lại sau {seconds} giây")
            }
            Lang::En => format!("Too many invalid QR attempts — try again in {seconds}s"),
        }
    }

    pub fn qr_invalid_title(self) -> &'static str {
        self.pick("Mã QR không hợp lệ", "Invalid QR code")
    }

    pub fn qr_invalid_desc(self) -> &'static str {
        self.pick(
            "Liên kết QR không khớp với phiên hiện tại hoặc đã bị thay thế trên máy tính",
            "This QR link doesn't match the current session or has been replaced on the computer",
        )
    }

    // Lỗi trả về từ API

    pub fn err_scan_before_showing_otp(self) -> &'static str {
        self.pick(
            "Quét mã QR trên máy tính trước khi yêu cầu hiển thị OTP",
            "Scan the QR code on the computer before asking to show the OTP",
        )
    }

    pub fn err_invalid_data(self) -> &'static str {
        self.pick("Dữ liệu không hợp lệ", "Invalid data")
    }

    pub fn err_enter_otp(self) -> &'static str {
        self.pick("Vui lòng nhập mã OTP", "Enter the OTP")
    }

    pub fn err_too_many_attempts(self, seconds: u64) -> String {
        match self {
            Lang::Vi => format!("Quá số lần thử — thử lại sau {seconds} giây"),
            Lang::En => format!("Too many attempts — try again in {seconds}s"),
        }
    }

    pub fn err_scan_before_otp(self) -> &'static str {
        self.pick(
            "Quét mã QR trên máy tính trước khi nhập OTP",
            "Scan the QR code on the computer before entering the OTP",
        )
    }

    pub fn err_network_mismatch(self) -> &'static str {
        self.pick(
            "OTP phải nhập trên đúng thiết bị và mạng đã quét mã QR",
            "Enter the OTP on the same device and network that scanned the QR code",
        )
    }

    pub fn err_pair_locked(self) -> &'static str {
        self.pick(
            "Phiên QR + OTP này đã khóa — tạo mã QR mới trên máy tính",
            "This QR + OTP pair is locked — create a new QR code on the computer",
        )
    }

    pub fn err_pair_expired(self) -> &'static str {
        self.pick(
            "Mã QR & OTP đã hết hạn — quét lại mã mới trên máy tính",
            "The QR code and OTP have expired — scan the new code on the computer",
        )
    }

    pub fn err_otp_rotated(self) -> &'static str {
        self.pick(
            "OTP đã hủy do nhập sai nhiều lần — quét mã QR mới trên máy tính",
            "OTP canceled after too many wrong attempts — scan the new QR code on the computer",
        )
    }

    pub fn err_wrong_otp(self, remaining: impl std::fmt::Display) -> String {
        match self {
            Lang::Vi => format!("Mã OTP chưa đúng (còn {remaining} lần thử)"),
            Lang::En => format!("Wrong OTP (attempts left: {remaining})"),
        }
    }

    pub fn err_host_only(self) -> &'static str {
        self.pick(
            "Trang điều phối Host chỉ cho phép mở trực tiếp trên máy tính",
            "The control panel can only be opened on the computer itself",
        )
    }

    pub fn err_unreadable_pptx(self) -> &'static str {
        self.pick("Không đọc được tệp .pptx này", "Couldn't read this .pptx file")
    }

    pub fn err_not_authenticated(self) -> &'static str {
        self.pick("Chưa xác thực phiên", "Session not authenticated")
    }
}
