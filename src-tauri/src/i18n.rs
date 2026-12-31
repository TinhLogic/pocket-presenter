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
            Lang::Vi => format!("Đang chạy (cổng {port})"),
            Lang::En => format!("Running on port {port}"),
        }
    }

    pub fn tray_paused(self) -> &'static str {
        self.pick("Đã tạm dừng", "Paused")
    }

    pub fn tray_open_panel(self) -> &'static str {
        self.pick("Mở bảng điều khiển", "Open Control Panel")
    }

    pub fn tray_pause_server(self) -> &'static str {
        self.pick("Tạm dừng", "Pause")
    }

    pub fn tray_resume_server(self) -> &'static str {
        self.pick("Bật lại", "Resume")
    }

    pub fn tray_new_qr(self) -> &'static str {
        self.pick("Tạo mã QR mới", "New QR Code")
    }

    pub fn tray_quit(self) -> &'static str {
        self.pick("Thoát Pocket Box", "Quit Pocket Box")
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

    pub fn net_bonjour(self) -> &'static str {
        self.pick("Tên máy (.local)", "Local hostname (.local)")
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
        self.pick("Slide có ghi chú", "This slide has speaker notes")
    }

    pub fn slide_no_text(self) -> &'static str {
        self.pick("Slide không có chữ", "This slide has no body text")
    }

    // Trang từ chối QR

    pub fn qr_open_otp(self) -> &'static str {
        self.pick("Nhập mã OTP", "Enter OTP")
    }

    pub fn qr_used_title(self) -> &'static str {
        self.pick("Mã QR này đã được dùng", "QR code already used")
    }

    pub fn qr_used_desc(self) -> &'static str {
        self.pick(
            "Mỗi mã QR chỉ dùng một lần và đã có thiết bị quét trước đó. Hãy bấm Tạo mã QR mới trên máy tính để kết nối lại.",
            "This QR code can only be used once and has already been scanned. Click New QR code on your computer to connect again.",
        )
    }

    pub fn qr_expired_title(self) -> &'static str {
        self.pick("Mã QR đã hết hạn", "QR code expired")
    }

    pub fn qr_expired_desc(self) -> &'static str {
        self.pick(
            "Mã QR này đã hết hạn và máy tính đã tạo mã mới. Hãy quét lại mã mới để tiếp tục.",
            "This QR code has expired, and a new one is ready on your computer. Scan the new code to continue.",
        )
    }

    pub fn qr_locked_title(self) -> &'static str {
        self.pick("Tạm khóa quét QR", "QR access temporarily locked")
    }

    pub fn qr_locked_desc(self, seconds: u64) -> String {
        match self {
            Lang::Vi => format!("Quét sai quá nhiều lần — thử lại sau {seconds} giây"),
            Lang::En => format!("Too many invalid QR attempts — try again in {seconds}s"),
        }
    }

    pub fn qr_invalid_title(self) -> &'static str {
        self.pick("Mã QR không hợp lệ", "Invalid QR code")
    }

    pub fn qr_invalid_desc(self) -> &'static str {
        self.pick(
            "Mã QR này không còn hợp lệ hoặc đã được thay bằng mã mới trên máy tính.",
            "This QR link is no longer valid or has been replaced on your computer.",
        )
    }

    // Lỗi trả về từ API

    pub fn err_scan_before_showing_otp(self) -> &'static str {
        self.pick(
            "Hãy quét mã QR trên máy tính trước",
            "Scan the QR code on your computer first",
        )
    }

    pub fn err_invalid_data(self) -> &'static str {
        self.pick("Yêu cầu không hợp lệ", "Invalid request")
    }

    pub fn err_enter_otp(self) -> &'static str {
        self.pick("Hãy nhập mã OTP", "Please enter the OTP")
    }

    pub fn err_too_many_attempts(self, seconds: u64) -> String {
        match self {
            Lang::Vi => format!("Nhập sai quá nhiều — thử lại sau {seconds} giây"),
            Lang::En => format!("Too many attempts — try again in {seconds}s"),
        }
    }

    pub fn err_scan_before_otp(self) -> &'static str {
        self.pick(
            "Hãy quét mã QR trên máy tính trước khi nhập OTP",
            "Scan the QR code on your computer before entering the OTP",
        )
    }

    pub fn err_network_mismatch(self) -> &'static str {
        self.pick(
            "Hãy nhập OTP trên đúng thiết bị và mạng vừa quét mã QR",
            "Enter the OTP on the same device and network that scanned the QR code",
        )
    }

    pub fn err_pair_locked(self) -> &'static str {
        self.pick(
            "Kết nối đã bị khóa — hãy tạo mã QR mới trên máy tính",
            "Pairing locked — create a new QR code on your computer",
        )
    }

    pub fn err_claim_busy(self) -> &'static str {
        self.pick(
            "Đang có thiết bị kết nối hoặc chờ OTP — bấm Tạo mã QR mới trên máy tính rồi thử lại",
            "A device is already connected or waiting for OTP — click New QR code on your computer and try again",
        )
    }

    pub fn err_pair_expired(self) -> &'static str {
        self.pick(
            "Mã QR và OTP đã hết hạn — hãy quét mã mới trên máy tính",
            "QR code and OTP expired — scan the new code on your computer",
        )
    }

    pub fn err_otp_rotated(self) -> &'static str {
        self.pick(
            "OTP đã hết hiệu lực do nhập sai nhiều lần — hãy quét mã QR mới trên máy tính",
            "OTP expired after too many wrong attempts — scan the new QR code on your computer",
        )
    }

    pub fn err_wrong_otp(self, remaining: impl std::fmt::Display) -> String {
        match self {
            Lang::Vi => format!("Mã OTP không đúng (còn {remaining} lần)"),
            Lang::En => format!("Incorrect OTP ({remaining} left)"),
        }
    }

    pub fn err_host_only(self) -> &'static str {
        self.pick(
            "Bảng điều khiển chỉ mở được trực tiếp trên máy tính",
            "The control panel can only be opened on your computer",
        )
    }

    pub fn err_unreadable_pptx(self) -> &'static str {
        self.pick("Không đọc được file .pptx này", "Couldn't read this .pptx file")
    }

    pub fn err_city_not_found(self) -> &'static str {
        self.pick("Không tìm thấy thành phố này", "Couldn't find that city")
    }

    pub fn err_weather_offline(self) -> &'static str {
        self.pick(
            "Chưa lấy được thời tiết — hãy kiểm tra kết nối Internet",
            "Couldn't load the weather — check your Internet connection",
        )
    }

    pub fn err_not_authenticated(self) -> &'static str {
        self.pick("Chưa xác thực", "Session not authenticated")
    }
}
