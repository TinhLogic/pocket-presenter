# Pocket Presenter

Ứng dụng điều khiển slide và màn hình nhắc bài (Presenter View) không dây giữa điện thoại / **iPad** và **macOS** — viết **100% thuần Rust (`Tauri v2` + `Axum`)**, đóng gói gọn thành một ứng dụng Desktop + Menu Bar duy nhất (`Pocket Presenter.app`, ~15 MB), không cần mở Terminal hay cài Node.js khi sử dụng.

Giao diện điều phối trên macOS sử dụng nền kính **Liquid Glass** (macOS 26+) / **Vibrancy** (macOS 12–15), trong khi giao diện trên thiết bị trình chiếu giữ nguyên nền đen chuyên dụng (**Đen tuyền OLED `#000000`** trên iPhone và **Tối dịu IPS `#111316`** trên Android / iPad) để không hất sáng lên mặt người thuyết trình trong khán phòng tối.

---

## Tính năng nổi bật

- **Ứng dụng macOS độc lập + Menu Bar**: Nhấp đúp mở `Pocket Presenter.app` là tự khởi chạy máy chủ LAN (mặc định cổng `4321`, tự chọn cổng trống nếu bận) lẫn cửa sổ điều phối. Đóng cửa sổ chính chỉ ẩn xuống **Menu Bar** để không làm đứt kết nối khi đang thuyết trình; có thể mở lại bảng điều phối, tạo mã QR mới, tạm dừng/bật lại server hoặc thoát hẳn từ Menu Bar bất cứ lúc nào.
- **Xác thực 2 lớp (QR dùng 1 lần + OTP 6 số)**:
  - Mã QR tự khóa ngay sau lượt quét đầu tiên (`410 Gone` với mọi thiết bị quét lại).
  - Sau khi quét QR hợp lệ, máy Mac bật Modal hiển thị **OTP 6 số** (hiệu lực 5 phút, giới hạn 5 lần thử sai/IP khóa 60 giây, tối đa 10 lần sai tự xoay cặp QR + OTP mới).
  - Đảm bảo **chỉ duy nhất 1 phiên thiết bị hoạt động** tại một thời điểm (hạn 12 giờ, cookie `HttpOnly; SameSite=Strict`, kiểm tra Origin WebSocket chống CSWSH).
- **Đồng bộ hai chiều với Microsoft PowerPoint trên macOS**: Giao tiếp trực tiếp qua AppleEvents gốc (`osascript`) nên vẫn chuyển slide mượt mà ngay cả khi cửa sổ PowerPoint không được focus (khi đang họp Zoom / Google Meet), đồng thời tự nhảy lời nhắc trên điện thoại nếu bạn bấm chuyển slide trên MacBook.
- **Hỗ trợ nạp tệp `.pptx` độc lập**: Kéo thả trực tiếp tệp `.pptx` vào app để đọc tiêu đề, nội dung chính, ghi chú diễn giả và ảnh xem trước SVG ngay cả khi chưa mở PowerPoint — hoặc bấm **Mở & trình chiếu toàn màn hình** từ app.
- **Chống tự tắt màn hình trên Safari iOS và Chrome Android**: Kết hợp `Screen Wake Lock API` và luồng video câm `1.5 KB` (`/keepawake.mp4`, hỗ trợ `206 Partial Content`) kích hoạt từ cú chạm đầu tiên qua mạng LAN HTTP.
- **Tối ưu riêng theo thiết bị di động & máy tính bảng**:

| Thiết bị | Kích thước & Tấm nền | Viewport CSS | Chế độ tối ưu tự động |
| :--- | :--- | :--- | :--- |
| **Sony Xperia XZ2** | 5.7" IPS LCD (18:9, `1080×2160`) | `360 × 720 pt` (`@3x`) | Nền **Tối dịu IPS (`#111316`)**, chống lóa chữ, rung `Vibration API`, Fullscreen API gốc |
| **iPhone 15** | 6.1" Super Retina XDR OLED (19.5:9, `1179×2556`) | `393 × 852 pt` (`@3x`) | Nền **Đen tuyền OLED (`#000000`)**, đệm Safe Area 4 cạnh tránh **Dynamic Island & Home Indicator**, rung **Taptic Engine** (iOS 18+) |
| **iPhone 17 Pro** | 6.3" Super Retina XDR OLED 120Hz (19.5:9, `1206×2622`) | `402 × 874 pt` (`@3x`) | Nền **Đen tuyền OLED (`#000000`)**, bố cục rộng rãi theo chiều cao `874 pt`, Safe Area 4 cạnh dọc/ngang, rung **Taptic Engine** |
| **iPad Gen 11 (A16)** | 11" Liquid Retina IPS LCD (`2360×1640`, 264 ppi) | `820 × 1180 pt` (dọc) / `1180 × 820 pt` (ngang, `@2x`) | Nhận diện iPadOS Safari (`Macintosh` + cảm ứng đa điểm), nền **Tối dịu IPS (`#111316`)**, bố cục 2 cột ngang cho bục giảng, cỡ chữ mặc định `24 px`, phím tắt bàn phím ngoài (`←`/`→`, `B`, `/`, `Cmd+K`), giữ sáng LAN Keep-Awake |

---

## Yêu cầu hệ thống

- **Hệ điều hành**: **macOS 12.0 trở lên** (tự dùng hiệu ứng Liquid Glass trên macOS 26+ và fallback sang kính mờ `hudWindow` trên macOS 12–15).
- **Trình chiếu trực tiếp**: **Microsoft PowerPoint for Mac** (tùy chọn — nếu chưa mở PowerPoint, bạn có thể kéo thả tệp `.pptx` trực tiếp vào app).
- **Quyền macOS (hỏi ở lần dùng đầu tiên)**:
  - **Local Network**: Cho phép điện thoại quét QR và kết nối vào máy Mac qua mạng nội bộ.
  - **Automation (`Microsoft PowerPoint`)**: Cho phép điều khiển chuyển slide, màn hình đen và bật/tắt trình chiếu.
- **Nếu tự build từ mã nguồn**: Cần cài sẵn **Rust / Cargo** và **Tauri CLI v2** (`cargo tauri`).

---

## Hướng dẫn cài đặt

### Cách 1: Cài đặt từ bộ cài dựng sẵn (`.app` / `.dmg`)

1. Tải hoặc lấy tệp cài đặt trong thư mục `output/` (`Pocket Presenter.app` hoặc tệp `.dmg`).
2. Kéo **`Pocket Presenter.app`** vào thư mục **`Applications`** (`/Applications`).
3. Mở ứng dụng từ Launchpad / Applications / Spotlight.
   > **Lưu ý macOS Gatekeeper**: Nếu ứng dụng chưa được ký bằng chứng chỉ Apple Developer ID và macOS hiện cảnh báo không xác minh nhà phát triển ở lần mở đầu tiên, bấm chuột phải vào `Pocket Presenter.app` -> chọn **Open** (hoặc vào **System Settings -> Privacy & Security -> Open Anyway**).

### Cách 2: Build và cài đặt từ mã nguồn

```bash
# 1. Tải mã nguồn
git clone <url-repo>
cd pocket-presenter

# 2. Chạy kiểm thử tự động
make test

# 3. Đóng gói Pocket Presenter.app ra ./output/ và cài thẳng vào /Applications
make install
```

Các lệnh hỗ trợ khác trong `Makefile`:

```bash
make build   # Chỉ đóng gói Pocket Presenter.app vào ./output/
make dmg     # Đóng gói cả Pocket Presenter.app và bộ cài .dmg vào ./output/
make dev     # Chạy ở chế độ phát triển (cargo tauri dev)
make clean   # Xóa thư mục output/ và cache build trong src-tauri/target/
```

---

## Hướng dẫn sử dụng

### Bước 1: Mở ứng dụng và chuẩn bị bài thuyết trình trên Mac

1. Mở **`Pocket Presenter.app`** (cửa sổ điều phối sẽ tự bật lên, đồng thời biểu tượng ứng dụng xuất hiện trên **Menu Bar**).
2. Chọn một trong hai nguồn bài thuyết trình:
   - **Đồng bộ trực tiếp**: Mở sẵn tệp bài giảng trong **Microsoft PowerPoint** — app tự động phát hiện và đồng bộ 2 chiều.
   - **Nạp tệp độc lập**: Kéo thả tệp `.pptx` vào khung Dropzone trên bảng điều phối (hoặc bấm để chọn tệp), sau đó bấm **Mở & trình chiếu toàn màn hình** hoặc **Trình chiếu trong cửa sổ** khi sẵn sàng.

### Bước 2: Kết nối điện thoại / iPad qua QR + OTP 6 số

1. Tại mục **Mạng kết nối** trên app Mac, chọn đúng mạng mà thiết bị đang dùng chung (như **Wi-Fi / LAN chính**, **Hotspot / USB macOS**, hoặc **Hotspot USB (iPhone / iPad)**).
2. Dùng camera mặc định trên iPhone, iPad Gen 11 hoặc Android quét **mã QR** trên màn hình Mac rồi mở liên kết.
3. Ngay khi quét xong, màn hình Mac sẽ bật hộp thoại hiển thị **mã OTP 6 số** (hiệu lực 5 phút). Nhập 6 số này trên điện thoại / iPad và bấm **Kết nối**.
   - Nếu lỡ đóng hộp thoại OTP trên Mac, bấm **Hiện lại OTP trên máy Mac** ngay trên màn hình thiết bị hoặc nút **Hiện mã OTP** trên Mac.
   - Để ngắt thiết bị hiện tại và ghép nối lại máy khác, bấm **Ngắt phiên hiện tại** / **Tạo mã QR mới** (hoặc chọn **Tạo mã QR mới** từ icon trên **Menu Bar**).

### Bước 3: Điều khiển trên điện thoại / iPad khi thuyết trình

- **Thanh công cụ phía trên**:
  - **Nút số trang (`01 / 01`)**: Mở danh sách toàn bộ slide kèm thanh tìm kiếm nhanh theo số trang, tiêu đề hoặc ghi chú (hỗ trợ phím tắt `/` hoặc `Cmd+K` / `Ctrl+K`).
  - **Đồng hồ (`00:00`)**: Bấm để bắt đầu / tạm dừng / đặt lại thời gian nói và chọn thời lượng mục tiêu (`5`–`60 phút`). Đồng hồ chuyển vàng khi còn `20%` thời lượng và chuyển đỏ khi quá giờ.
  - **Ẩn / hiện ảnh xem trước**: Thu gọn dải ảnh slide hiện tại & slide kế tiếp để dành tối đa diện tích cho lời nhắc diễn giả.
  - **Tùy chỉnh**: Chỉnh cỡ chữ lời nhắc (`16–36 px`), chuyển tông màu màn hình (**Tối dịu (IPS)** / **Đen tuyền (OLED)** / **Sáng (Phòng họp)**), bật giữ màn hình sáng thủ công và bật/tắt trình chiếu PowerPoint.
- **Cụm nút thao tác 1 tay phía dưới (Thumb Bar)**:
  - **Trước / Tiếp theo**: Lùi hoặc sang slide kế tiếp (có phản hồi rung xúc giác nhẹ và đồng bộ tức thì qua WebSocket).
  - **Màn hình đen** & **Toàn màn hình trình chiếu** (2 nút ở giữa): Bấm nhanh để che đen máy chiếu hoặc bật/thoát Slide Show; nhấn giữ để xem chú thích chức năng.

### Khi đi thuyết trình thực tế (Wi-Fi hội trường bật Client Isolation)

Nhiều mạng Wi-Fi công cộng/hội trường chặn các thiết bị trong cùng mạng nhìn thấy nhau:

- **Kết nối không dây (iPhone, iPad & Android)**: Bật **Điểm truy cập cá nhân (Personal Hotspot)** trên điện thoại (hoặc iPad bản Cellular), cho MacBook (và iPad Wi-Fi nếu dùng iPad) kết nối chung vào Hotspot đó, chọn mạng tương ứng trong mục **Mạng kết nối** trên `Pocket Presenter.app` rồi quét mã QR.
- **Kết nối có dây qua USB-C với iPad Gen 11**:
  - **iPad Gen 11 bản Wi-Fi + Cellular**: Cắm cáp USB-C vào MacBook, bật **Điểm truy cập cá nhân** trên iPad rồi chọn **Hotspot USB (iPhone / iPad)** trên app Mac và quét mã QR.
  - **iPad Gen 11 bản Wi-Fi**: Cắm cáp USB-C vào MacBook, vào **System Settings -> General -> Sharing -> Internet Sharing**, chọn chia sẻ tới **iPad USB** và bật Internet Sharing, sau đó chọn **Hotspot / USB macOS** trên app Mac và quét mã QR.

---

## Cấu trúc dự án

```text
pocket-presenter/
├── Makefile                  # Đóng gói .app / .dmg, cài vào /Applications, chạy dev & test
├── output/                   # Chứa Pocket Presenter.app và .dmg sau khi build
├── public/                   # Giao diện web tĩnh (nhúng vào binary Rust qua include_bytes!)
│   ├── host.html / host.js   # Bảng điều phối trên macOS (Liquid Glass khi chạy trong app)
│   ├── index.html / app.js   # Giao diện điều khiển & nhắc bài trên điện thoại
│   ├── styles.css            # Hệ thống theme IPS / OLED / Light & macOS Vibrancy
│   ├── icon.svg              # Icon vector cho trình duyệt & PWA
│   ├── apple-touch-icon.png  # Icon màn hình chính iOS (180×180)
│   ├── manifest.webmanifest  # Cấu hình Standalone PWA
│   └── keepawake.mp4         # Video câm 1.5 KB giữ sáng màn hình qua HTTP LAN
├── samples/                  # Tệp .pptx mẫu nhúng sẵn để thử nghiệm nhanh
└── src-tauri/
    ├── tauri.conf.json       # Cấu hình cửa sổ Tauri v2, Liquid Glass & bundle macOS
    ├── Info.plist            # Mô tả quyền Automation (PowerPoint) & Local Network
    ├── icons/                # Bộ icon .icns, PNG và tray-template.png cho Menu Bar
    ├── src/
    │   ├── lib.rs            # Khởi tạo Tauri App, Menu Bar tray icon & vòng đời server
    │   ├── server.rs         # Máy chủ HTTP/WebSocket Axum & phục vụ tài nguyên tĩnh
    │   ├── auth.rs           # Xác thực 2 lớp QR dùng 1 lần + OTP 6 số & quản lý phiên
    │   ├── powerpoint_bridge.rs # Cầu nối AppleEvents 2 chiều với Microsoft PowerPoint
    │   ├── pptx_parser.rs    # Giải nén và trích xuất slide + speaker notes từ .pptx
    │   ├── slide_svg.rs      # Sinh ảnh SVG xem trước slide an toàn (escape XSS)
    │   ├── network.rs        # Tự dò card mạng LAN / Wi-Fi / Hotspot / VPN trên macOS
    │   └── types.rs          # Kiểu dữ liệu dùng chung giữa server, bridge và client
    └── tests/
        └── presenter_test.rs # Bộ test tích hợp (2FA, WebSocket, Range 206, parser, UI isolation)
```
