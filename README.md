<p align="center">
  <img src="public/icon.svg" alt="Biểu tượng Pocket Box" width="112" height="112" />
</p>

<h1 align="center">Pocket Box</h1>

<p align="center">
  Biến điện thoại hoặc iPad thành màn hình phụ không dây: đồng hồ, thời tiết, điều khiển nhạc và trình chiếu PowerPoint.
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

<table>
  <tbody>
    <tr>
      <td nowrap><img src="docs/images/control-panel-vi.png" alt="Bảng điều phối trên máy tính: mã QR để kết nối, tên tệp đang mở và nút trình chiếu" width="588" />&nbsp;&nbsp;<img src="docs/images/presenting-vi.png" alt="Minh họa buổi thuyết trình: khán giả nhìn slide trên màn chiếu, còn bạn xem slide đó kèm slide kế tiếp, ghi chú và đồng hồ trên điện thoại" width="676" />&nbsp;&nbsp;<img src="docs/images/phone-vi.png" alt="Màn hình điện thoại: slide đang chiếu, slide kế tiếp, ghi chú cỡ chữ lớn và nút chuyển slide" width="187" /></td>
    </tr>
  </tbody>
</table>

## Pocket Box là gì?

Pocket Box biến điện thoại hoặc iPad thành màn hình phụ không dây cho máy tính. Lúc làm việc, đó là đồng hồ để bàn kèm thời tiết và nút điều khiển nhạc. Lúc thuyết trình, đó là điều khiển slide kiêm màn hình nhắc bài cho PowerPoint.

Bạn chỉ cần cài app trên máy tính (macOS hoặc Windows). Điện thoại và iPad **không phải cài gì**: quét mã QR, nhập mã OTP là dùng được ngay trong trình duyệt.

## App giúp bạn những gì?

### Màn hình chính và nghe nhạc

- **Xem nhanh mọi thứ.** Đồng hồ lớn, ngày tháng, thời tiết và pin máy tính trên một màn hình. Đẹp nhất khi đặt ngang.
- **Điều khiển nhạc trên máy tính.** Xem tên bài, ảnh bìa, tua, chuyển bài và chỉnh âm lượng mà không phải mở lại cửa sổ nhạc.
- **Đổi màn hình bằng một chạm.** Thanh Dock ở dưới đưa bạn tới Màn hình chính, Nghe nhạc, Trình chiếu hoặc Tùy chỉnh.

### Thuyết trình

- **Đọc ghi chú thoải mái.** Chữ lớn, chỉnh được cỡ, giữ nguyên chữ đậm và danh sách bạn đã soạn trong PowerPoint.
- **Biết trước slide kế tiếp.** Slide đang chiếu và slide sắp tới luôn nằm cạnh nhau. Chạm vào để phóng to, vuốt để chuyển.
- **Chuyển slide từ bất cứ đâu trong phòng.** Bấm trên điện thoại hay trên máy tính đều được, hai bên luôn khớp nhau, kể cả khi PowerPoint đang nằm sau cửa sổ khác.
- **Làm chủ thời gian.** Đồng hồ chuyển vàng khi còn 20% thời lượng và chuyển đỏ khi quá giờ. Điện thoại Android còn rung để bạn không cần nhìn màn hình.
- **Kéo sự chú ý về phía bạn.** Một nút để che đen màn hình chiếu, bấm lần nữa để chiếu tiếp.
- **Tìm nhanh một slide.** Khi có người hỏi lại phần trước, tìm theo số trang, tiêu đề hoặc nội dung ghi chú rồi nhảy thẳng tới đó.
- **Dịu mắt trong phòng tối.** Nền tối không hắt sáng lên mặt, và màn hình được giữ sáng trong lúc bạn nói.

Giao diện có tiếng Việt và tiếng Anh.

## Yêu cầu hệ thống

| | Cần có |
| :--- | :--- |
| **Máy tính** | macOS 12 trở lên, hoặc Windows 10 / 11 (x64) |
| **Điện thoại / iPad** | Trình duyệt có sẵn: Safari trên iPhone, iPad hoặc Chrome trên Android |
| **Kết nối** | Hai thiết bị dùng chung Wi-Fi, hotspot hoặc cáp USB. Chỉ phần thời tiết và ảnh bìa cần Internet |
| **PowerPoint** | Cần để trình chiếu. Nếu chưa có, bạn vẫn kéo thả tệp `.pptx` vào app để xem slide và ghi chú trên điện thoại |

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

App chưa được ký số nên hệ điều hành có thể hỏi lại. Hãy cho phép các quyền dưới đây để app hoạt động:

- **macOS:** cho phép truy cập **Local Network** để điện thoại kết nối được, quyền điều khiển **Microsoft PowerPoint** để chuyển slide, và quyền điều khiển ứng dụng nghe nhạc hoặc trình duyệt nếu bạn muốn điều khiển nhạc. Nếu macOS không cho mở app, vào **System Settings → Privacy & Security → Open Anyway**.
- **Windows:** nếu SmartScreen cảnh báo, chọn **More info → Run anyway**. Khi Windows Defender Firewall hỏi, hãy cho phép kết nối mạng.

## Bắt đầu sử dụng

### 1. Kết nối điện thoại hoặc iPad

1. Trên máy tính, chọn mạng mà hai thiết bị đang dùng chung ở mục **Mạng**.
2. Mở camera trên điện thoại, quét mã QR và mở liên kết.
3. Nhập mã OTP 6 số vừa hiện trên máy tính, rồi bấm **Kết nối**.

Lỡ đóng mã OTP thì bấm **Hiện mã OTP** trên máy tính. Nếu điện thoại mất kết nối khi chưa nhập xong OTP, máy tính tự hiện mã QR mới sau khoảng 10 giây để bạn quét lại. Muốn ngắt mọi thiết bị thì bấm **Ngắt kết nối**.

**Không muốn nhập OTP mỗi lần?** Trên máy tính, mở mục **Tiện ích**, bật **Nhớ thiết bị khi ghép nối** rồi ghép nối lại. Lần sau chỉ cần mở lại trang trên điện thoại. Chỉ nên bật với thiết bị của chính bạn. Muốn bỏ thì bấm **Quên thiết bị** ở cùng mục đó.

### 2. Nghe nhạc và xem thời tiết

Mở nhạc trên máy tính, thẻ nhạc trên điện thoại sẽ tự hiện bài đang phát.

- **macOS:** hỗ trợ Spotify, Apple Music, và các trang YouTube, YouTube Music, Spotify, SoundCloud, Apple Music, TIDAL, Deezer, Bandcamp, Zing MP3, NhacCuaTui trong Chrome hoặc Safari. Để có ảnh bìa và tua nhạc từ trình duyệt, bật **Allow JavaScript from Apple Events**: với Chrome ở menu **View → Developer**, với Safari ở **Settings → Developer**.
- **Windows:** hỗ trợ các ứng dụng và trình duyệt hiện trong bảng điều khiển nhạc của Windows.

Thời tiết lấy theo vị trí của máy tính, nên lần đầu máy sẽ hỏi quyền **Vị trí**. Nếu bạn không cho phép, app đoán theo mạng và có thể sai tỉnh thành. Muốn chọn nơi khác, nhập tên thành phố trong mục **Tiện ích** trên máy tính.

### 3. Thuyết trình

Mở bài của bạn trong PowerPoint, app tự nhận ra bài đang mở. Bạn cũng có thể kéo thả một tệp `.pptx` vào cửa sổ app, hoặc thử nhanh với tệp mẫu trong thư mục [`samples/`](samples). Trên điện thoại, chọn **Trình chiếu**. Trong lúc trình chiếu thanh Dock được ẩn đi để tránh bấm nhầm, bấm biểu tượng ngôi nhà ở góc trên để mở lại.

| Bạn muốn | Hãy làm |
| :--- | :--- |
| Chuyển slide | Bấm **Trước** / **Tiếp** |
| Bật hoặc thoát trình chiếu, che đen màn hình | Dùng hai nút ở giữa thanh dưới. Nhấn giữ để xem tên từng nút |
| Phóng to slide | Chạm vào ảnh slide. Vuốt trái / phải để chuyển, bấm **✕** để quay lại |
| Tìm một slide | Bấm vào số trang, ví dụ `02 / 04` |
| Đặt giờ nói | Bấm vào đồng hồ, chọn thời lượng từ 5 đến 60 phút |
| Đổi cỡ chữ ghi chú | Bấm nút tùy chỉnh ở góc trên bên phải |
| Đổi màu nền, giữ màn hình sáng | Mở Dock, chọn **Tùy chỉnh** |

Nếu dùng bàn phím rời với iPad: `←` / `→` để chuyển slide, `B` để che đen, `/` để tìm slide.

Khi bạn đóng cửa sổ trên máy tính, app vẫn chạy ở Menu Bar (macOS) hoặc System Tray (Windows) để không ngắt kết nối giữa chừng. Muốn tắt hẳn, bấm vào biểu tượng đó và chọn **Tắt hẳn & Thoát**.

## Khi Wi-Fi hội trường không kết nối được

Nhiều mạng công cộng chặn các thiết bị nhìn thấy nhau. Bạn nên thử trước giờ nói, và chuẩn bị một trong các cách sau:

- **Dùng hotspot:** bật Điểm truy cập cá nhân trên điện thoại, hoặc Mobile Hotspot trên Windows, rồi cho hai thiết bị vào chung mạng đó.
- **Cắm cáp iPad bản Cellular vào máy Mac:** bật Điểm truy cập cá nhân trên iPad, rồi chọn **Hotspot USB (iPhone / iPad)** trong app.
- **Cắm cáp iPad bản Wi-Fi vào máy Mac:** vào **System Settings → General → Sharing → Internet Sharing**, chia sẻ tới **iPad USB**, rồi chọn **Hotspot / USB macOS** trong app.

Sau khi đổi mạng, hãy tạo và quét lại mã QR mới.

## Riêng tư và bảo mật

- Bài thuyết trình chỉ truyền giữa máy tính và thiết bị của bạn trong mạng nội bộ. App không cần tài khoản và không tải tệp lên Internet.
- Phần thời tiết có dùng Internet: app lấy vị trí từ dịch vụ định vị của máy tính, làm tròn còn khoảng 1 km rồi gửi tới Open-Meteo để lấy dự báo. Trên macOS, tên địa điểm do Apple cung cấp. Nếu không có quyền vị trí, app đoán theo địa chỉ IP qua ipwho.is. Nếu bạn nhập thành phố, app chỉ dùng thành phố đó. App chỉ hỏi khi có điện thoại đang kết nối. Ảnh bìa được tải từ chính dịch vụ nhạc.
- Để biết bài đang phát trong trình duyệt trên macOS, app xem địa chỉ và tiêu đề các tab, và chỉ đọc nội dung của những trang nghe nhạc kể trên. Cửa sổ ẩn danh của Chrome được bỏ qua.
- Mỗi mã QR chỉ quét được một lần và phải kèm mã OTP. Thiết bị đã nhớ không cần OTP trong 90 ngày và có thể kết nối cùng lúc với thiết bị khác. Tính năng nhớ thiết bị mặc định tắt.
- Kết nối trong mạng nội bộ dùng HTTP, **chưa được mã hóa**. Nếu nội dung nhạy cảm, hãy dùng hotspot riêng thay vì Wi-Fi công cộng.

## Một vài giới hạn

- Slide trên điện thoại gần giống bản gốc, nhưng không có hiệu ứng chuyển động. Biểu đồ và SmartArt chỉ hiện khung có nhãn. Màn hình chiếu không bị ảnh hưởng.
- Sau khi sửa bài trong PowerPoint, hãy lưu tệp để điện thoại thấy nội dung mới.
- Bài chưa lưu hoặc mở từ OneDrive có thể chỉ hiện chữ, không có hình slide và định dạng ghi chú.
- iPhone và iPad không hỗ trợ rung nhắc giờ.
- Pin điện thoại thường hiện `--`, vì trình duyệt không cho trang web đọc pin qua kết nối HTTP.
- Thiết bị đã nhớ được gắn với địa chỉ của máy tính. Nếu máy tính đổi sang địa chỉ mới, bạn cần quét QR và nhập OTP lại một lần.

## Tuyên bố từ chối trách nhiệm

Pocket Box được làm ra để hỗ trợ làm việc, thuyết trình, giảng dạy và hội họp. Trước khi tải và sử dụng, bạn vui lòng lưu ý:

- **Vui lòng không dùng app vào mục đích bất chính.** Tác giả không ủng hộ và không chịu trách nhiệm về những hành vi này. Ví dụ: gian lận thi cử, điều khiển máy tính hoặc xem bài thuyết trình của người khác khi chưa được phép, truy cập trái phép vào mạng hay thiết bị, phát tán nội dung vi phạm pháp luật hoặc bản quyền.
- **Bạn tự chịu trách nhiệm về cách mình dùng app**, gồm cả nội dung trình chiếu và việc tuân thủ pháp luật cũng như quy định của trường học, công ty hoặc nơi tổ chức.
- **App được cung cấp "nguyên trạng", không kèm bất kỳ bảo đảm nào.** Trong phạm vi pháp luật cho phép, tác giả và người đóng góp không chịu trách nhiệm về thiệt hại, mất dữ liệu hoặc tranh chấp phát sinh từ việc sử dụng app, kể cả khi app bị dùng sai mục đích hoặc bị người khác chỉnh sửa, phát tán lại.

Các lưu ý trên không thay đổi quyền của bạn theo [giấy phép MIT](LICENSE).

## Dành cho nhà phát triển

Pocket Box được viết bằng Rust với [Tauri v2](https://tauri.app) và [Axum](https://github.com/tokio-rs/axum). Giao diện là HTML, CSS và JavaScript thuần, nhúng thẳng vào app nên không cần Node.js. App giao tiếp với PowerPoint qua AppleEvents trên macOS và COM Automation trên Windows, đọc nhạc qua AppleScript/JXA trên macOS và GSMTC trên Windows, rồi đồng bộ với điện thoại qua WebSocket.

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
    ├── Info.plist                  # Mô tả quyền Automation & Local Network (macOS)
    ├── macos/                      # Bản dịch mô tả quyền theo ngôn ngữ hệ thống (*.lproj)
    ├── icons/                      # Bộ icon .icns, .ico, PNG, tray-template.png & tray-windows.png
    ├── src/
    │   ├── lib.rs                  # Khởi tạo Tauri App, Tray/Menu Bar icon & vòng đời server
    │   ├── server.rs               # Box Core: HTTP/WebSocket Axum, ghép nối & điều phối các module
    │   ├── modules/                # presenter, media (macOS / Windows), weather, system_info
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

## Đóng góp

Mọi góp ý đều được chào đón. Bạn có thể [báo lỗi hoặc đề xuất tính năng](https://github.com/TinhLogic/pocket-presenter/issues), hoặc xem [CONTRIBUTING.md](CONTRIBUTING.md) để bắt đầu gửi pull request.

## Giấy phép

Pocket Box được phát hành theo [giấy phép MIT](LICENSE). Bạn được tự do sử dụng, chỉnh sửa và phân phối lại, miễn là giữ nguyên dòng bản quyền và nội dung giấy phép.
