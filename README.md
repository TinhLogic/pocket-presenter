<p align="center">
  <img src="public/icon.svg" alt="Biểu tượng Pocket Box" width="112" height="112" />
</p>

<h1 align="center">Pocket Box</h1>

<p align="center">
  Biến điện thoại hoặc iPad thành màn hình phụ không dây cho máy tính: xem giờ, thời tiết, điều khiển nhạc và trình chiếu PowerPoint.
</p>

<p align="center">
  <b>Tiếng Việt</b> | <a href="README.en.md">English</a>
</p>

<p align="center">
  <a href="#cài-đặt"><img src="https://img.shields.io/badge/INSTALL%20ON-MACOS-2F3B49?style=for-the-badge" alt="Cài đặt trên macOS" /></a>
  <a href="#cài-đặt"><img src="https://img.shields.io/badge/INSTALL%20ON-WINDOWS-0078D6?style=for-the-badge" alt="Cài đặt trên Windows" /></a>
</p>

<p align="center">
  <a href="src-tauri/Cargo.toml"><img src="https://img.shields.io/badge/version-v0.1.0-fe7d37" alt="Phiên bản v0.1.0" /></a>
  <a href="#dành-cho-nhà-phát-triển"><img src="https://img.shields.io/badge/macOS%20%C2%B7%20Windows-Rust%20%C2%B7%20Tauri%20v2-CE422B" alt="macOS · Windows - Rust · Tauri v2" /></a>
  <a href="#yêu-cầu-hệ-thống"><img src="https://img.shields.io/badge/iOS%20%C2%B7%20iPadOS%20%C2%B7%20Android-Web%20Browser-2ea44f" alt="iOS · iPadOS · Android - Trình duyệt web" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-007ec6" alt="Giấy phép MIT" /></a>
</p>

<p align="center">
  <img src="docs/images/home-vi.png" alt="Màn hình chính khi đặt ngang: đồng hồ lớn, ngày tháng, thời tiết ở bên trái, thẻ nhạc đang phát ở bên phải và thanh Dock ở dưới" height="300" />
  <img src="docs/images/phone-vi.png" alt="Màn hình trình chiếu khi cầm dọc: slide đang chiếu, slide kế tiếp, ghi chú và nút chuyển slide" height="300" />
</p>

## Pocket Box là gì?

Bạn có một chiếc điện thoại hoặc iPad đang để không cạnh máy tính? Pocket Box biến nó thành màn hình phụ:

- **Lúc làm việc:** đồng hồ để bàn kèm thời tiết, pin máy tính và nút điều khiển nhạc.
- **Lúc thuyết trình:** điều khiển slide kiêm màn hình nhắc bài cho PowerPoint.

Bạn chỉ cài app trên máy tính (macOS hoặc Windows). Điện thoại và iPad **không phải cài gì**: quét mã QR, nhập mã OTP là dùng được ngay trong trình duyệt. Giao diện có tiếng Việt và tiếng Anh.

## Tính năng

### Màn hình chính

- **Mọi thứ trong một cái liếc mắt.** Đồng hồ lớn, ngày tháng, thời tiết, pin máy tính và bài đang phát.
- **Màu nền đổi theo ảnh bìa.** Các thẻ kính trong suốt nổi trên quầng sáng lấy màu từ bài bạn đang nghe.
- **Ba kiểu giao diện.** Tối dịu cho màn hình IPS, đen tuyền cho màn hình OLED và sáng cho phòng nhiều ánh sáng.
- **Hợp cả đặt ngang lẫn cầm dọc**, từ điện thoại nhỏ tới iPad.

### Nghe nhạc

<p align="center">
  <img src="docs/images/music-vi.png" alt="Màn hình Nghe nhạc: ảnh bìa lớn, tên bài, thanh tiến trình, nút tua 10 giây, chuyển bài và âm lượng" width="640" />
</p>

- **Điều khiển nhạc trên máy tính từ xa.** Phát, tạm dừng, chuyển bài, tua tới hoặc lùi 10 giây, kéo tới đoạn bạn muốn.
- **Chỉnh âm lượng máy tính** hoặc tắt tiếng bằng một chạm.
- **Dùng với nhiều nguồn nhạc:** ứng dụng Spotify, Apple Music và các trang nghe nhạc trong trình duyệt.

### Trình chiếu PowerPoint

<p align="center">
  <img src="docs/images/presenting-vi.png" alt="Minh họa buổi thuyết trình: khán giả nhìn slide trên màn chiếu, còn bạn xem slide đó kèm slide kế tiếp, ghi chú và đồng hồ trên điện thoại" width="640" />
</p>

- **Đọc ghi chú thoải mái.** Chữ lớn, chỉnh được cỡ, giữ nguyên chữ đậm và danh sách bạn đã soạn.
- **Biết trước slide kế tiếp.** Chạm vào ảnh slide để phóng to, vuốt để chuyển.
- **Chuyển slide từ bất cứ đâu trong phòng.** Điện thoại và máy tính luôn khớp nhau, kể cả khi PowerPoint nằm sau cửa sổ khác.
- **Làm chủ thời gian.** Đồng hồ chuyển vàng khi còn 20% thời lượng, chuyển đỏ khi quá giờ. Điện thoại Android còn rung để nhắc.
- **Che đen màn chiếu** bằng một nút khi bạn muốn mọi người nhìn về phía mình.
- **Tìm nhanh một slide** theo số trang, tiêu đề hoặc nội dung ghi chú.

## Yêu cầu hệ thống

| | Cần có |
| :--- | :--- |
| **Máy tính** | macOS 12 trở lên, hoặc Windows 10 / 11 (x64) |
| **Điện thoại / iPad** | Safari trên iPhone, iPad hoặc Chrome trên Android |
| **Kết nối** | Hai thiết bị dùng chung Wi-Fi, hotspot hoặc cáp USB |
| **Internet** | Chỉ cần cho thời tiết và ảnh bìa. Trình chiếu vẫn chạy khi không có Internet |
| **PowerPoint** | Chỉ cần khi trình chiếu. Chưa có thì bạn vẫn mở được tệp `.pptx` để xem slide và ghi chú trên điện thoại |

## Cài đặt

Hiện dự án chưa phát hành bộ cài sẵn, nên bạn cần tự build từ mã nguồn (hướng dẫn dưới đây chạy trên máy Mac). Việc này cần [Rust](https://www.rust-lang.org/tools/install) và Tauri CLI:

```bash
cargo install tauri-cli --version "^2" --locked
```

**macOS** — tải mã nguồn, build và cài vào thư mục Applications:

```bash
git clone https://github.com/TinhLogic/pocket-presenter.git
cd pocket-presenter
make install
```

**Windows** — tạo bộ cài từ máy Mac, rồi chép tệp `-setup.exe` trong thư mục `output/` sang máy Windows để chạy:

```bash
brew install llvm nsis
rustup target add x86_64-pc-windows-msvc
cargo install --locked cargo-xwin
make exe
```

### Lần mở đầu tiên

App chưa được ký số nên hệ điều hành có thể cảnh báo:

- **macOS:** nếu không mở được app, vào **System Settings → Privacy & Security → Open Anyway**.
- **Windows:** nếu SmartScreen cảnh báo, chọn **More info → Run anyway**. Khi Windows Defender Firewall hỏi, hãy cho phép kết nối mạng.

Trên macOS, app xin từng quyền khi cần tới. Bạn chỉ cần cho phép những phần mình dùng:

| Quyền trên macOS | Dùng để |
| :--- | :--- |
| **Local Network** | Kết nối với điện thoại. Bắt buộc |
| **Automation** | Điều khiển PowerPoint, ứng dụng nghe nhạc và trình duyệt |
| **Location Services** | Lấy thời tiết đúng nơi bạn ở |
| **Accessibility** | Phát hoặc chuyển bài trong trình duyệt khi chưa bật quyền JavaScript ở [phần nghe nhạc](#2-nghe-nhạc) |

## Bắt đầu sử dụng

### 1. Kết nối điện thoại hoặc iPad

<p align="center">
  <img src="docs/images/control-panel-vi.png" alt="Bảng điều khiển trên máy tính: mã QR để kết nối, chọn mạng, tên tệp đang mở và nút trình chiếu" width="640" />
</p>

1. Mở Pocket Box trên máy tính, chọn mạng mà hai thiết bị đang dùng chung ở mục **Mạng**.
2. Mở camera trên điện thoại, quét mã QR và mở liên kết.
3. Nhập mã OTP 6 số vừa hiện trên máy tính, rồi bấm **Kết nối**.

Lỡ đóng mã OTP thì bấm **Hiện mã OTP** trên máy tính. Muốn ngắt mọi thiết bị thì bấm **Ngắt kết nối**.

> **Không muốn nhập OTP mỗi lần?** Trên máy tính, mở **Tiện ích**, bật **Nhớ thiết bị khi ghép nối** rồi ghép nối lại. Từ lần sau chỉ cần mở lại trang trên điện thoại. Chỉ nên bật với thiết bị của chính bạn. Muốn bỏ thì bấm **Quên thiết bị**.

Sau khi kết nối, thanh Dock ở dưới màn hình đưa bạn tới **Màn hình chính**, **Nghe nhạc**, **Trình chiếu** và **Tùy chỉnh**. Trong **Tùy chỉnh**, bạn đổi giao diện, cỡ chữ ghi chú và giữ màn hình luôn sáng.

#### Dùng toàn màn hình, không còn thanh địa chỉ

Thêm Pocket Box vào Màn hình chính của điện thoại để mở như một ứng dụng:

1. **iPhone, iPad:** trong Safari, bấm **Chia sẻ → Thêm vào MH chính**. **Android:** trong menu của Chrome, chọn **Thêm vào màn hình chính**.
2. Mở Pocket Box từ biểu tượng vừa tạo. Nếu được hỏi kết nối, bấm **Hiện mã OTP trên máy tính** rồi nhập 6 số, không cần quét lại QR.

Nếu máy tính báo đang có thiết bị khác kết nối, bấm **Tạo mã QR mới** trên máy tính rồi thử lại. Trên iPad và Android, bạn cũng có thể thử bật **Toàn màn hình điện thoại** trong **Tùy chỉnh**, nhưng một số trình duyệt chặn tính năng này.

> **Dùng máy Mac?** Trước khi quét QR, chọn **Tên máy (.local)** ở mục **Mạng**. Biểu tượng trên điện thoại sẽ vẫn mở được khi máy Mac đổi địa chỉ IP.

### 2. Nghe nhạc

Mở nhạc trên máy tính, điện thoại sẽ tự hiện bài đang phát.

| Máy tính | Nguồn nhạc hỗ trợ |
| :--- | :--- |
| **macOS** | Ứng dụng Spotify và Apple Music. Trong Chrome hoặc Safari: YouTube, YouTube Music, Spotify, SoundCloud, Apple Music, TIDAL, Deezer, Bandcamp, Zing MP3, NhacCuaTui |
| **Windows** | Các ứng dụng và trình duyệt hiện trong bảng điều khiển nhạc của Windows |

Nghe nhạc bằng trình duyệt trên macOS thì nên bật **Allow JavaScript from Apple Events** để tua nhạc và xem thời lượng:

- **Chrome:** menu **View → Developer**
- **Safari:** **Settings → Developer**

### 3. Thời tiết

Thời tiết lấy theo vị trí của máy tính. Nếu app chưa có quyền **Vị trí**, thời tiết mặc định là TP. Hồ Chí Minh.

Muốn xem nơi khác, mở **Tiện ích → Thời tiết** trên máy tính, nhập tên thành phố rồi bấm **Lưu**. Để trống ô này là app quay về vị trí của máy tính.

### 4. Trình chiếu

1. Mở bài trong PowerPoint, app tự nhận ra bài đang mở. Bạn cũng có thể kéo thả tệp `.pptx` vào cửa sổ app, hoặc thử với tệp mẫu trong [`samples/`](samples).
2. Trên điện thoại, chọn **Trình chiếu** ở thanh Dock.

| Bạn muốn | Hãy làm |
| :--- | :--- |
| Chuyển slide | Bấm **Trước** / **Tiếp** |
| Che đen màn hình, bật hoặc thoát trình chiếu | Dùng hai nút ở giữa thanh dưới. Nhấn giữ để xem tên từng nút |
| Phóng to slide | Chạm vào ảnh slide. Vuốt trái / phải để chuyển, bấm **✕** để quay lại |
| Tìm một slide | Bấm vào số trang, ví dụ `02 / 04` |
| Đặt giờ nói | Bấm vào đồng hồ, chọn thời lượng từ 5 đến 60 phút |
| Đổi cỡ chữ ghi chú | Bấm nút tùy chỉnh ở góc trên bên phải |
| Về Màn hình chính | Bấm biểu tượng ngôi nhà ở góc trên bên trái |

Thanh Dock được ẩn trong lúc trình chiếu để bạn không bấm nhầm. Nếu dùng bàn phím rời với iPad: `←` / `→` để chuyển slide, `B` để che đen, `/` để tìm slide.

### Thoát app

Khi bạn đóng cửa sổ trên máy tính, app vẫn chạy ở Menu Bar (macOS) hoặc System Tray (Windows) để giữ kết nối. Muốn tắt hẳn, bấm vào biểu tượng đó và chọn **Thoát Pocket Box**.

## Khi Wi-Fi hội trường không kết nối được

Nhiều mạng công cộng chặn các thiết bị nhìn thấy nhau. Bạn nên thử trước giờ nói, và chuẩn bị một trong các cách sau:

- **Dùng hotspot:** bật Điểm truy cập cá nhân trên điện thoại, hoặc Mobile Hotspot trên Windows, rồi cho hai thiết bị vào chung mạng đó.
- **Cắm cáp iPad bản Cellular vào máy Mac:** bật Điểm truy cập cá nhân trên iPad, rồi chọn **Hotspot USB (iPhone / iPad)** trong app.
- **Cắm cáp iPad bản Wi-Fi vào máy Mac:** vào **System Settings → General → Sharing → Internet Sharing**, chia sẻ tới **iPad USB**, rồi chọn **Hotspot / USB macOS** trong app.

Sau khi đổi mạng, hãy tạo và quét lại mã QR mới.

## Riêng tư và bảo mật

**Dữ liệu của bạn**

- App không cần tài khoản. Bài thuyết trình chỉ truyền giữa máy tính và điện thoại trong mạng nội bộ, không tải lên Internet.
- **Thời tiết:** khi có điện thoại kết nối, app gửi vị trí của máy tính, đã làm tròn còn khoảng 1 km, tới [Open-Meteo](https://open-meteo.com) để lấy dự báo. Trên macOS, tên địa điểm do Apple cung cấp. Nếu bạn tự nhập thành phố, app chỉ dùng thành phố đó.
- **Nhạc trong trình duyệt trên macOS:** app xem địa chỉ và tiêu đề các tab để tìm trang nghe nhạc, và chỉ đọc nội dung của các trang đã liệt kê ở trên. Cửa sổ ẩn danh của Chrome được bỏ qua. Ảnh bìa được tải từ chính dịch vụ nhạc.

**Kết nối**

- Mỗi mã QR chỉ quét được một lần. Dù quét QR hay mở thẳng từ Màn hình chính, thiết bị mới đều phải nhập mã OTP hiện trên máy tính.
- Tính năng nhớ thiết bị mặc định tắt. Thiết bị đã nhớ không cần OTP trong 90 ngày và có thể kết nối cùng lúc với thiết bị khác.
- Kết nối trong mạng nội bộ dùng HTTP, **chưa được mã hóa**. Nếu nội dung nhạy cảm, hãy dùng hotspot riêng thay vì Wi-Fi công cộng.

## Một vài giới hạn

- **Slide trên điện thoại** gần giống bản gốc nhưng không có hiệu ứng chuyển động. Biểu đồ và SmartArt chỉ hiện khung có nhãn. Màn hình chiếu không bị ảnh hưởng.
- **Sau khi sửa bài trong PowerPoint**, hãy lưu tệp để điện thoại thấy nội dung mới. Bài chưa lưu hoặc mở từ OneDrive có thể chỉ hiện chữ.
- **Pin điện thoại** thường hiện `--`, vì trình duyệt không cho trang web đọc pin qua kết nối HTTP.
- **iPhone và iPad** không hỗ trợ rung nhắc giờ.
- **Thiết bị đã nhớ** gắn với địa chỉ mạng của máy tính. Nếu máy tính đổi sang địa chỉ mới, bạn cần quét QR và nhập OTP lại một lần. Trên máy Mac, chọn mạng **Tên máy (.local)** khi ghép nối để tránh việc này.
- **Trên Windows**, thời tiết theo vị trí máy tính không hiện tên địa điểm.

## Dành cho nhà phát triển

Pocket Box được viết bằng Rust với [Tauri v2](https://tauri.app) và [Axum](https://github.com/tokio-rs/axum). Giao diện là HTML, CSS và JavaScript thuần, nhúng thẳng vào app nên không cần Node.js. Máy tính và điện thoại đồng bộ với nhau qua WebSocket.

| | macOS | Windows |
| :--- | :--- | :--- |
| **PowerPoint** | AppleEvents | COM Automation |
| **Nhạc** | AppleScript / JXA | GSMTC |
| **Vị trí** | CoreLocation | Windows.Devices.Geolocation |

```bash
make dev     # Chạy ở chế độ phát triển
make test    # Chạy kiểm thử tự động
make build   # Đóng gói Pocket Box.app vào output/
make dmg     # Đóng gói thêm bộ cài .dmg
make exe     # Tạo bộ cài Windows từ macOS
make clean   # Xóa output/ và cache build
```

<details>
<summary>Cấu trúc dự án</summary>

```text
pocket-presenter/
├── Makefile                        # Đóng gói .app/.dmg/.exe (cargo-xwin), cài macOS, dev & test
├── docs/images/                    # Ảnh minh họa cho README
├── output/                         # Chứa Pocket Box.app, .dmg và *-setup.exe sau khi build
├── public/                         # Giao diện web tĩnh (nhúng vào binary Rust qua include_bytes!)
│   ├── host.html / host.js         # Bảng điều phối Desktop (Liquid Glass macOS & dark UI Windows)
│   ├── index.html                  # Giao diện trên điện thoại / iPad
│   ├── app.js                      # Ghép nối, kết nối WebSocket & màn hình trình chiếu
│   ├── box.js                      # Dock, màn hình chính, nghe nhạc & thời tiết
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
    ├── Info.plist                  # Mô tả quyền Automation, Local Network & Location (macOS)
    ├── macos/                      # Bản dịch mô tả quyền theo ngôn ngữ hệ thống (*.lproj)
    ├── icons/                      # Bộ icon .icns, .ico, PNG, tray-template.png & tray-windows.png
    ├── src/
    │   ├── lib.rs                  # Khởi tạo Tauri App, Tray/Menu Bar icon & vòng đời server
    │   ├── server.rs               # Box Core: HTTP/WebSocket Axum, ghép nối & điều phối các module
    │   ├── modules/                # presenter, media, weather, location, system_info
    │   ├── auth.rs                 # Xác thực QR dùng 1 lần + OTP 6 số & thiết bị đã nhớ
    │   ├── settings.rs             # Lưu tùy chọn & danh sách thiết bị đã nhớ
    │   ├── powerpoint_bridge.rs    # Cầu nối 2 chiều với PowerPoint (AppleEvents macOS & COM Windows)
    │   ├── powershell_worker.rs    # Tiến trình PowerShell dùng chung để gọi PowerPoint (Windows)
    │   ├── pptx_parser.rs          # Giải nén và trích xuất slide + speaker notes từ .pptx
    │   ├── slide_render.rs         # Dựng slide .pptx thành SVG gần với bản gốc
    │   ├── slide_svg.rs            # Bản xem trước dạng chữ, dùng khi không dựng được slide
    │   ├── i18n.rs                 # Chọn ngôn ngữ & chuỗi hiển thị từ phía Rust (tray, lỗi, nhãn)
    │   ├── network.rs              # Tự dò card mạng LAN / Wi-Fi / Hotspot / VPN (macOS & Windows)
    │   └── types.rs                # Kiểu dữ liệu dùng chung giữa server, bridge và client
    └── tests/
        └── presenter_test.rs       # Bộ test tích hợp (2FA IP/TTL, WS, Range 206, parser, dựng slide, UI)
```

</details>

## Tuyên bố từ chối trách nhiệm

Pocket Box được làm ra để hỗ trợ làm việc, thuyết trình, giảng dạy và hội họp. Trước khi tải và sử dụng, bạn vui lòng lưu ý:

- **Vui lòng không dùng app vào mục đích bất chính.** Tác giả không ủng hộ và không chịu trách nhiệm về những hành vi này. Ví dụ: gian lận thi cử, điều khiển máy tính hoặc xem bài thuyết trình của người khác khi chưa được phép, truy cập trái phép vào mạng hay thiết bị, phát tán nội dung vi phạm pháp luật hoặc bản quyền.
- **Bạn tự chịu trách nhiệm về cách mình dùng app**, gồm cả nội dung trình chiếu và việc tuân thủ pháp luật cũng như quy định của trường học, công ty hoặc nơi tổ chức.
- **App được cung cấp "nguyên trạng", không kèm bất kỳ bảo đảm nào.** Trong phạm vi pháp luật cho phép, tác giả và người đóng góp không chịu trách nhiệm về thiệt hại, mất dữ liệu hoặc tranh chấp phát sinh từ việc sử dụng app, kể cả khi app bị dùng sai mục đích hoặc bị người khác chỉnh sửa, phát tán lại.

Các lưu ý trên không thay đổi quyền của bạn theo [giấy phép MIT](LICENSE).

## Đóng góp

Mọi góp ý đều được chào đón. Bạn có thể [báo lỗi hoặc đề xuất tính năng](https://github.com/TinhLogic/pocket-presenter/issues), hoặc xem [CONTRIBUTING.md](CONTRIBUTING.md) để bắt đầu gửi pull request.

## Giấy phép

Pocket Box được phát hành theo [giấy phép MIT](LICENSE). Bạn được tự do sử dụng, chỉnh sửa và phân phối lại, miễn là giữ nguyên dòng bản quyền và nội dung giấy phép.
