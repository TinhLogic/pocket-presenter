use crate::types::SlideData;

pub const DEMO_DECK_ID: &str = "demo-xz2-guide";
pub const DEMO_DECK_NAME: &str = "Bản mẫu thử nghiệm — Pocket Presenter";

pub fn get_demo_slides() -> Vec<SlideData> {
    let raw: [(usize, &str, &[&str], &str); 5] = [
        (
            1,
            "Pocket Presenter đa thiết bị (XZ2 & iPhone)",
            &[
                "Màn hình nhắc bài không dây từ macOS sang Android & iOS",
                "Tối ưu cho Xperia XZ2 (IPS 18:9), iPhone 15 & 17 Pro (OLED 19.5:9)",
                "Đồng bộ hai chiều với Microsoft PowerPoint",
            ],
            "Chào mừng bạn đến với bản chạy thử của Pocket Presenter.\n\nGiao diện tự động nhận diện loại thiết bị: trên Sony Xperia XZ2 dùng nền Tối dịu IPS (#111316), còn trên iPhone 15 và iPhone 17 Pro tự động bật nền Đen tuyền OLED (#000000) ôm khít Dynamic Island và kích hoạt phản hồi rung Taptic Engine.\n\nNgay khi bạn mở tệp .pptx trong Microsoft PowerPoint trên máy Mac, điện thoại đang kết nối sẽ tự động đồng bộ sang bài thuyết trình thật của bạn.",
        ),
        (
            2,
            "Thiết kế tối ưu cho màn hình cầm một tay",
            &[
                "Ưu tiên không gian cho Speaker Notes chữ lớn",
                "Khung xem trước Slide hiện tại và kế tiếp thu gọn một chạm",
                "Xoay ngang máy khi đặt cố định trên bục giảng",
            ],
            "Trên màn hình 5.7 inch tỷ lệ 18:9 của Xperia XZ2, chiều dọc ngắn hơn dòng 21:9. Vì vậy phần ảnh xem trước ở phía trên có thể đóng hoặc mở nhanh bằng nút Khung xem trước ở thanh trên để nhường trọn không gian cho lời nhắc.\n\nBạn có thể mở mục Tùy chỉnh ở góc trên bên phải rồi bấm A- hoặc A+ để chọn cỡ chữ vừa tầm mắt nhất khi cầm máy.",
        ),
        (
            3,
            "Đồng bộ hai chiều qua AppleEvents trên macOS",
            &[
                "Điều khiển PowerPoint không cần cửa sổ đang được focus",
                "Tự nhảy ghi chú khi bấm phím mũi tên trên MacBook",
                "Hỗ trợ chế độ Màn hình đen (Black Screen) trên sân khấu",
            ],
            "Khác với cách giả lập phím mũi tên thông thường, Pocket Presenter giao tiếp trực tiếp với tiến trình Microsoft PowerPoint qua AppleScript SDEF gốc.\n\nĐiểm lợi khi thuyết trình online trên Zoom hoặc Google Meet: dù bạn đang để chuột ở cửa sổ họp hay khung chat, bấm Tiếp theo trên điện thoại vẫn chuyển đúng slide PowerPoint mà không cướp tiêu điểm chuột.",
        ),
        (
            4,
            "Kiểm soát nhịp nói với đồng hồ đếm giờ sân khấu",
            &[
                "Hiển thị thời gian đã nói và mốc thời lượng mục tiêu",
                "Tự chuyển màu vàng khi còn 20% thời gian",
                "Báo đỏ khi vượt quá thời lượng quy định",
            ],
            "Chạm vào cụm đồng hồ ở góc trên để Bắt đầu, Tạm dừng hoặc chọn mốc thời lượng bài nói (ví dụ 10 phút, 15 phút, 30 phút).\n\nKhi còn dưới 20% quỹ thời gian, viền đồng hồ sẽ chuyển sang màu vàng để bạn chủ động gói gọn ý.",
        ),
        (
            5,
            "Kết nối thực chiến tại hội trường và phòng họp",
            &[
                "Mạng nội bộ / Hotspot: Quét mã QR + nhập OTP 6 số",
                "Hội trường chặn Client Isolation: Bật Hotspot hoặc cắm cáp USB",
                "Lệnh dự phòng qua cáp: adb reverse tcp:4321 tcp:4321",
            ],
            "Mẹo đi thuyết trình thực tế: Wi-Fi khách ở nhiều hội trường bật tính năng Client Isolation khiến điện thoại không nhìn thấy IP của MacBook.\n\nKhi gặp tình huống đó, cách nhanh nhất là phát Hotspot từ điện thoại cho MacBook bắt vào (hoặc ngược lại), sau đó chọn đúng mạng trên cửa sổ Pocket Presenter để quét mã QR.",
        ),
    ];

    raw.into_iter()
        .map(|(index, title, bullets, notes)| SlideData {
            index,
            title: title.to_string(),
            body_lines: bullets.iter().map(|s| (*s).to_string()).collect(),
            notes: notes.to_string(),
            preview_url: format!("/api/slides/{}/{}.svg", DEMO_DECK_ID, index),
        })
        .collect()
}
