<p align="center">
  <img src="public/icon.svg" alt="Biểu tượng Pocket Presenter" width="128" height="128" />
</p>

<h1 align="center">Pocket Presenter</h1>

<p align="center">
  <b>Tiếng Việt</b> | <a href="README.en.md">English</a>
</p>

Ứng dụng điều khiển slide và màn hình nhắc bài (Presenter View) không dây giữa điện thoại / **iPad** và **macOS / Windows** — viết **100% thuần Rust (`Tauri v2` + `Axum`)**, đóng gói gọn thành một ứng dụng Desktop + System Tray / Menu Bar duy nhất (`Pocket Presenter.app` trên macOS và bộ cài `-setup.exe` trên Windows), không cần mở Terminal hay cài Node.js khi sử dụng.

Giao diện điều phối trên Desktop giữ tông tối chuyên dụng (**Liquid Glass** / **Vibrancy** trên macOS và giao diện tối đồng bộ trên Windows), trong khi giao diện trên thiết bị trình chiếu giữ nền đen chuyên dụng (**Đen tuyền OLED `#000000`** trên iPhone và **Tối dịu IPS `#111316`** trên Android / iPad) để không hất sáng lên mặt người thuyết trình trong khán phòng tối.

---

## Tính năng nổi bật

- **Ứng dụng Desktop độc lập (macOS Menu Bar & Windows System Tray)**: Nhấp đúp mở `Pocket Presenter` là tự khởi chạy máy chủ LAN (mặc định cổng `4321`, tự chọn cổng trống nếu bận) lẫn cửa sổ điều phối. Đóng cửa sổ chính chỉ ẩn xuống **Menu Bar** (macOS) hoặc **System Tray** (Windows) để không làm đứt kết nối khi đang thuyết trình; có thể mở lại bảng điều phối, tạo mã QR mới, tạm dừng/bật lại server hoặc thoát hẳn bất cứ lúc nào.
- **Xác thực 2 lớp (QR dùng 1 lần + OTP 6 số)**:
  - Mã QR tự khóa ngay sau lượt quét đầu tiên (`410 Gone` với mọi thiết bị quét lại).
  - Sau khi quét QR hợp lệ, máy tính bật Modal hiển thị **OTP 6 số** (hiệu lực 5 phút, giới hạn 5 lần thử sai/IP khóa 60 giây, tối đa 10 lần sai tự xoay cặp QR + OTP mới).
  - Đảm bảo **chỉ duy nhất 1 phiên thiết bị hoạt động** tại một thời điểm (hạn 12 giờ, cookie `HttpOnly; SameSite=Strict`, kiểm tra Origin WebSocket chống CSWSH).
- **Đồng bộ hai chiều với Microsoft PowerPoint (macOS & Windows)**: Giao tiếp trực tiếp qua AppleEvents gốc (`osascript`) trên macOS và COM Automation (`PowerPoint.Application`) trên Windows nên vẫn chuyển slide mượt mà ngay cả khi cửa sổ PowerPoint không được focus (khi đang họp Zoom / Google Meet), đồng thời tự nhảy lời nhắc trên điện thoại/iPad nếu bạn bấm chuyển slide trực tiếp trên máy tính.
- **Hỗ trợ nạp tệp `.pptx` độc lập**: Kéo thả trực tiếp tệp `.pptx` vào app để đọc tiêu đề, nội dung chính, ghi chú diễn giả và hình ảnh slide ngay cả khi chưa mở PowerPoint — hoặc bấm **Mở & trình chiếu toàn màn hình** từ app.
- **Xem slide gần như bản gốc trên điện thoại / iPad**: App tự dựng slide từ tệp `.pptx` (nền, hình khối, ảnh, bảng, chữ, màu theo theme) thành SVG, không cần xuất ảnh từ PowerPoint. Chạm vào slide để phóng to toàn màn hình.
  - Biểu đồ tạo bằng PowerPoint và SmartArt chỉ hiện khung có nhãn; không có hiệu ứng chuyển động; font không có trên thiết bị được thay bằng font hệ thống.
  - Khi đồng bộ trực tiếp với PowerPoint, cần **lưu tệp** thì thiết bị mới thấy chỉnh sửa mới. Nếu không tìm thấy tệp trên máy hoặc không dựng được, app hiện bản xem trước dạng chữ.
- **Chống tự tắt màn hình trên Safari iOS và Chrome Android**: Kết hợp `Screen Wake Lock API` và luồng video câm `1.5 KB` (`/keepawake.mp4`, hỗ trợ `206 Partial Content`) kích hoạt từ cú chạm đầu tiên qua mạng LAN HTTP.
- **Giao diện tiếng Việt và tiếng Anh**: App trên máy tính theo ngôn ngữ hệ điều hành và có nút đổi ngay trong bảng điều phối. Điện thoại / iPad tự theo ngôn ngữ của trình duyệt trên thiết bị. Ngôn ngữ khác tiếng Việt sẽ hiện tiếng Anh.
- **Danh sách các thiết bị di động, máy tính bảng đã được tối ưu cho việc thuyết trình**:

| Thiết bị | Kích thước & Tấm nền | Viewport CSS | Chế độ tối ưu tự động |
| :--- | :--- | :--- | :--- |
| **Sony Xperia XZ2** | 5.7" IPS LCD (18:9, `1080×2160`) | `360 × 720 pt` (`@3x`) | Nền **Tối dịu IPS (`#111316`)**, chống lóa chữ, rung `Vibration API`, Fullscreen API gốc |
| **iPhone 15** | 6.1" Super Retina XDR OLED (19.5:9, `1179×2556`) | `393 × 852 pt` (`@3x`) | Nền **Đen tuyền OLED (`#000000`)**, đệm Safe Area 4 cạnh tránh **Dynamic Island & Home Indicator**, rung **Taptic Engine** (iOS 18+) |
| **iPhone 17 Pro** | 6.3" Super Retina XDR OLED 120Hz (19.5:9, `1206×2622`) | `402 × 874 pt` (`@3x`) | Nền **Đen tuyền OLED (`#000000`)**, bố cục rộng rãi theo chiều cao `874 pt`, Safe Area 4 cạnh dọc/ngang, rung **Taptic Engine** |
| **iPad Gen 11 (A16)** | 11" Liquid Retina IPS LCD (`2360×1640`, 264 ppi) | `820 × 1180 pt` (dọc) / `1180 × 820 pt` (ngang, `@2x`) | Nhận diện iPadOS Safari (`Macintosh` + cảm ứng đa điểm), nền **Tối dịu IPS (`#111316`)**, bố cục 2 cột ngang cho bục giảng, cỡ chữ mặc định `24 px`, phím tắt bàn phím ngoài (`←`/`→`, `B`, `/`, `Cmd+K`), giữ sáng LAN Keep-Awake |

---

## Yêu cầu hệ thống

- **Hệ điều hành**:
  - **macOS 12.0 trở lên** (tự dùng hiệu ứng Liquid Glass trên macOS 26+ và fallback sang kính mờ `hudWindow` trên macOS 12–15).
  - **Windows 10 / 11 (x64)** với Microsoft Edge WebView2 (có sẵn trên Windows 11 và tự động cài cùng bộ cài NSIS nếu thiếu).
- **Trình chiếu trực tiếp**: **Microsoft PowerPoint** (tùy chọn — nếu chưa mở PowerPoint, bạn có thể kéo thả tệp `.pptx` trực tiếp vào app).
- **Quyền hệ thống (lần dùng đầu tiên)**:
  - **macOS**: Quyền **Local Network** (quét QR qua mạng nội bộ) và **Automation (`Microsoft PowerPoint`)**.
  - **Windows**: Cho phép **Windows Defender Firewall** mở kết nối Private/Public cho `Pocket Presenter` khi được hỏi ở lần chạy đầu; bộ cài `.exe` chưa ký số có thể hiện **Windows SmartScreen** -> bấm *More info -> Run anyway*.
- **Nếu tự build từ mã nguồn**: Cần cài sẵn **Rust / Cargo** và **Tauri CLI v2** (`cargo tauri`). Để cross-compile bộ cài Windows `.exe` ngay từ macOS cần thêm `brew install llvm nsis`, `rustup target add x86_64-pc-windows-msvc` và `cargo install --locked cargo-xwin`.

---

## Hướng dẫn cài đặt

### Cách 1: Cài đặt từ bộ cài dựng sẵn (`.app` / `.dmg` / `-setup.exe`)

**Trên macOS:**
1. Lấy tệp cài đặt trong thư mục `output/` (`Pocket Presenter.app` hoặc tệp `.dmg`).
2. Kéo **`Pocket Presenter.app`** vào thư mục **`Applications`** (`/Applications`).
3. Mở ứng dụng từ Launchpad / Applications / Spotlight.
   > **Lưu ý macOS Gatekeeper**: Nếu ứng dụng chưa được ký bằng chứng chỉ Apple Developer ID và macOS hiện cảnh báo không xác minh nhà phát triển ở lần mở đầu tiên, bấm chuột phải vào `Pocket Presenter.app` -> chọn **Open** (hoặc vào **System Settings -> Privacy & Security -> Open Anyway**).

**Trên Windows 10 / 11 (x64):**
1. Chạy tệp cài đặt `Pocket Presenter_0.1.0_x64-setup.exe` trong thư mục `output/`.
2. Nếu Windows SmartScreen hiện cảnh báo ứng dụng chưa ký số, chọn **More info -> Run anyway** để tiếp tục cài đặt.
3. Khi mở ứng dụng lần đầu và Windows Defender Firewall hỏi quyền mạng, tích chọn cho phép kết nối để điện thoại / iPad truy cập được vào máy tính qua Wi-Fi hoặc Hotspot.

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
make exe     # Cross-compile bộ cài Windows NSIS (*-setup.exe) từ macOS vào ./output/
make dev     # Chạy ở chế độ phát triển (cargo tauri dev)
make clean   # Xóa thư mục output/ và cache build trong src-tauri/target/
```

---

## Hướng dẫn sử dụng

### Bước 1: Mở ứng dụng và chuẩn bị bài thuyết trình trên máy tính

1. Mở **`Pocket Presenter`** trên macOS (`Pocket Presenter.app`) hoặc Windows (cửa sổ điều phối tự bật lên, đồng thời biểu tượng xuất hiện trên **Menu Bar** / **System Tray**).
2. Chọn một trong hai nguồn bài thuyết trình:
   - **Đồng bộ trực tiếp**: Mở sẵn tệp bài giảng trong **Microsoft PowerPoint** — app tự động phát hiện và đồng bộ 2 chiều (qua AppleEvents trên macOS hoặc COM Automation trên Windows).
   - **Nạp tệp độc lập**: Kéo thả tệp `.pptx` vào khung Dropzone trên bảng điều phối (hoặc bấm để chọn tệp), sau đó bấm **Mở & trình chiếu toàn màn hình** hoặc **Trình chiếu trong cửa sổ** khi sẵn sàng.

3. Muốn đổi ngôn ngữ app trên máy tính, bấm **Tiếng Việt** / **English** ở góc phải bảng điều phối. Lựa chọn được nhớ cho lần mở sau và không ảnh hưởng tới điện thoại / iPad.
4. Bấm nút **ⓘ** cạnh phần chọn ngôn ngữ để xem phiên bản app, mở mã nguồn hoặc báo lỗi trên GitHub.

### Bước 2: Kết nối điện thoại / iPad qua QR + OTP 6 số

1. Tại mục **Mạng kết nối** trên app máy tính, chọn đúng mạng mà thiết bị đang dùng chung (như **Wi-Fi / LAN chính**, **Hotspot / USB macOS**, **Hotspot Windows**, hoặc **Hotspot USB (iPhone / iPad)**).
2. Dùng camera mặc định trên iPhone, iPad Gen 11 hoặc Android quét **mã QR** trên màn hình máy tính rồi mở liên kết.
3. Ngay khi quét xong, màn hình máy tính sẽ bật hộp thoại hiển thị **mã OTP 6 số** (hiệu lực 5 phút). Nhập 6 số này trên điện thoại / iPad và bấm **Kết nối**.
   - Nếu bàn phím chưa bật, chạm một lần vào màn hình (iOS và Android chặn trang web tự mở bàn phím).
   - Nếu lỡ đóng hộp thoại OTP, bấm **Hiện lại OTP trên máy tính** ngay trên màn hình thiết bị hoặc nút **Hiện mã OTP** trên app máy tính.
   - Để ngắt thiết bị hiện tại và ghép nối lại máy khác, bấm **Ngắt phiên hiện tại** / **Tạo mã QR mới** (hoặc chọn **Tạo mã QR mới** từ icon trên **Menu Bar** / **System Tray**).

### Bước 3: Điều khiển trên điện thoại / iPad khi thuyết trình

- **Thanh công cụ phía trên**:
  - **Nút số trang (`01 / 01`)**: Mở danh sách toàn bộ slide kèm thanh tìm kiếm nhanh theo số trang, tiêu đề hoặc ghi chú (hỗ trợ phím tắt `/` hoặc `Cmd+K` / `Ctrl+K`).
  - **Đồng hồ (`00:00`)**: Bấm để bắt đầu / tạm dừng / đặt lại thời gian nói và chọn thời lượng mục tiêu (`5`–`60 phút`). Đồng hồ chuyển vàng khi còn `20%` thời lượng và chuyển đỏ khi quá giờ, kèm nhịp rung ở mỗi mốc trên máy Android (Safari trên iPhone / iPad không hỗ trợ rung hẹn giờ).
  - **Ẩn / hiện ảnh xem trước**: Thu gọn dải ảnh slide hiện tại & slide kế tiếp để dành tối đa diện tích cho lời nhắc diễn giả.
  - **Tùy chỉnh**: Chỉnh cỡ chữ lời nhắc (`16–36 px`), chuyển tông màu màn hình (**Tối dịu (IPS)** / **Đen tuyền (OLED)** / **Sáng (Phòng họp)**), bật giữ màn hình sáng thủ công và bật/tắt trình chiếu PowerPoint.
- **Phóng to slide**: Chạm vào ảnh slide để xem toàn màn hình. Cầm dọc hiện slide đang chiếu và slide kế tiếp; xoay ngang dành gần trọn màn hình cho slide đang chiếu. Vẫn chuyển slide được khi đang phóng to bằng nút hoặc vuốt trái / phải, bấm **✕** (hoặc `Esc`) để quay lại ghi chú.
- **Cụm nút thao tác 1 tay phía dưới (Thumb Bar)**:
  - **Trước / Tiếp theo**: Lùi hoặc sang slide kế tiếp (có phản hồi rung xúc giác nhẹ và đồng bộ tức thì qua WebSocket).
  - **Màn hình đen** & **Toàn màn hình trình chiếu** (2 nút ở giữa): Bấm nhanh để che đen máy chiếu hoặc bật/thoát Slide Show; nhấn giữ để xem chú thích chức năng.

### Khi đi thuyết trình thực tế (Wi-Fi hội trường bật Client Isolation)

Nhiều mạng Wi-Fi công cộng/hội trường chặn các thiết bị trong cùng mạng nhìn thấy nhau:

- **Kết nối không dây (iPhone, iPad & Android)**: Bật **Điểm truy cập cá nhân (Personal Hotspot)** trên điện thoại (hoặc iPad bản Cellular), hoặc bật **Mobile Hotspot** trên Windows, cho các thiết bị dùng chung mạng đó, chọn mạng tương ứng (**Wi-Fi / LAN chính** hoặc **Hotspot Windows**) trong mục **Mạng kết nối** rồi quét mã QR.
- **Kết nối có dây qua USB-C với iPad Gen 11**:
  - **iPad Gen 11 bản Wi-Fi + Cellular**: Cắm cáp USB-C vào MacBook, bật **Điểm truy cập cá nhân** trên iPad rồi chọn **Hotspot USB (iPhone / iPad)** trên app Mac và quét mã QR.
  - **iPad Gen 11 bản Wi-Fi**: Cắm cáp USB-C vào MacBook, vào **System Settings -> General -> Sharing -> Internet Sharing**, chọn chia sẻ tới **iPad USB** và bật Internet Sharing, sau đó chọn **Hotspot / USB macOS** trên app Mac và quét mã QR.

---

## Cấu trúc dự án

```text
pocket-presenter/
├── Makefile                        # Đóng gói .app/.dmg/.exe (cargo-xwin), cài macOS, dev & test
├── output/                         # Chứa Pocket Presenter.app, .dmg và *-setup.exe sau khi build
├── public/                         # Giao diện web tĩnh (nhúng vào binary Rust qua include_bytes!)
│   ├── host.html / host.js         # Bảng điều phối Desktop (Liquid Glass macOS & dark UI Windows)
│   ├── index.html / app.js         # Giao diện điều khiển & nhắc bài trên điện thoại / iPad
│   ├── i18n.js                     # Bảng dịch Việt -> Anh cho hai giao diện trên
│   ├── styles.css                  # Hệ thống theme IPS / OLED / Light, Desktop & tablet layout
│   ├── icon.svg                    # Icon vector cho trình duyệt & PWA
│   ├── favicon-32x32.png           # Favicon PNG cỡ 32×32 cho tab trình duyệt
│   ├── apple-touch-icon.png        # Icon màn hình chính iOS / iPadOS (180×180)
│   ├── icon-192.png / icon-512.png # Bộ icon PWA cho Android (any & maskable)
│   ├── manifest.webmanifest        # Cấu hình Standalone PWA
│   └── keepawake.mp4               # Video câm 1.5 KB giữ sáng màn hình qua HTTP LAN
├── samples/                        # Tệp .pptx mẫu để thử nghiệm nhanh
└── src-tauri/
    ├── tauri.conf.json             # Cấu hình chung Tauri v2, icon bundle & NSIS Windows
    ├── tauri.macos.conf.json       # Cấu hình cửa sổ Liquid Glass / Overlay dành riêng cho macOS
    ├── tauri.windows.conf.json     # Cấu hình cửa sổ nền tối dành riêng cho Windows 10/11
    ├── Info.plist                  # Mô tả quyền Automation (PowerPoint) & Local Network (macOS)
    ├── macos/                      # Bản dịch mô tả quyền theo ngôn ngữ hệ thống (*.lproj)
    ├── icons/                      # Bộ icon .icns, .ico, PNG, tray-template.png & tray-windows.png
    ├── src/
    │   ├── lib.rs                  # Khởi tạo Tauri App, Tray/Menu Bar icon & vòng đời server
    │   ├── server.rs               # Máy chủ HTTP/WebSocket Axum & phục vụ tài nguyên tĩnh
    │   ├── auth.rs                 # Xác thực 2 lớp QR dùng 1 lần + OTP 6 số (gắn IP & TTL)
    │   ├── powerpoint_bridge.rs    # Cầu nối 2 chiều với PowerPoint (AppleEvents macOS & COM Windows)
    │   ├── pptx_parser.rs          # Giải nén và trích xuất slide + speaker notes từ .pptx
    │   ├── slide_render.rs         # Dựng slide .pptx thành SVG gần với bản gốc
    │   ├── slide_svg.rs            # Bản xem trước dạng chữ, dùng khi không dựng được slide
    │   ├── i18n.rs                 # Chọn ngôn ngữ & chuỗi hiển thị từ phía Rust (tray, lỗi, nhãn)
    │   ├── network.rs              # Tự dò card mạng LAN / Wi-Fi / Hotspot / VPN (macOS & Windows)
    │   └── types.rs                # Kiểu dữ liệu dùng chung giữa server, bridge và client
    └── tests/
        └── presenter_test.rs       # Bộ test tích hợp (2FA IP/TTL, WS, Range 206, parser, dựng slide, UI)
```

---

## Đóng góp

Xem [CONTRIBUTING.md](CONTRIBUTING.md) để biết cách báo lỗi, chạy dự án trên máy và gửi pull request.
