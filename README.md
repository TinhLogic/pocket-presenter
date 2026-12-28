# Pocket Presenter

Ứng dụng điều khiển slide và màn hình nhắc bài (Presenter View) không dây trên **macOS** — viết **100% thuần Rust (`Tauri v2` + `Axum`)**, đóng gói gọn thành một ứng dụng Desktop + Menu Bar duy nhất (`Pocket Presenter.app`, ~14 MB) không cần mở Terminal hay cài Node.js. Giao diện trên điện thoại được tinh chỉnh riêng cho **Sony Xperia XZ2**, **iPhone 15** và **iPhone 17 Pro**.

## Điểm nổi bật

- **Ứng dụng macOS độc lập (100% Pure Rust + Tauri v2)**: Nhấp đúp mở `Pocket Presenter.app` là tự khởi chạy máy chủ mạng LAN lẫn cửa sổ điều phối. Đóng cửa sổ ứng dụng vẫn giữ kết nối trên **Menu Bar** để không làm gián đoạn buổi thuyết trình; có thể tạo mã QR mới, tạm dừng hoặc tắt hẳn từ Menu Bar bất cứ lúc nào.
- **Xác thực 2 lớp (QR dùng 1 lần + OTP 6 số)**: Mã QR khóa ngay sau lượt quét đầu tiên (`410 Gone` với người quét sau). Chỉ khi điện thoại quét QR hợp lệ, máy Mac mới bật Modal hiển thị mã OTP 6 số và đảm bảo **chỉ duy nhất 1 phiên thiết bị hoạt động** tại một thời điểm.
- **Đồng bộ hai chiều với Microsoft PowerPoint trên macOS**: Giao tiếp qua AppleEvents gốc nên không cần cửa sổ PowerPoint đang được focus khi họp Zoom / Google Meet, đồng thời tự nhảy lời nhắc trên điện thoại khi chuyển slide trên MacBook.
- **Chống tự tắt màn hình trên Safari iOS và Chrome Android**: Kết hợp `Screen Wake Lock API` và luồng video câm `1.5 KB` (`206 Partial Content`) kích hoạt từ cú chạm đầu tiên.

## Tối ưu riêng theo từng dòng điện thoại

| Thiết bị | Kích thước & Tấm nền | Viewport CSS | Chế độ tối ưu tự động |
| :--- | :--- | :--- | :--- |
| **Sony Xperia XZ2** | 5.7" IPS LCD (18:9, `1080×2160`) | `360 × 720 pt` (`@3x`) | Nền **Tối dịu IPS (`#111316`)**, chống lóa chữ, rung `Vibration API`, Fullscreen API gốc |
| **iPhone 15** | 6.1" Super Retina XDR OLED (19.5:9, `1179×2556`) | `393 × 852 pt` (`@3x`) | Nền **Đen tuyền OLED (`#000000`)**, đệm Safe Area 4 cạnh tránh **Dynamic Island & Home Indicator**, rung **Taptic Engine** (iOS 18+) |
| **iPhone 17 Pro** | 6.3" Super Retina XDR OLED 120Hz (19.5:9, `1206×2622`) | `402 × 874 pt` (`@3x`) | Nền **Đen tuyền OLED (`#000000`)**, bố cục rộng rãi theo chiều cao `874 pt`, Safe Area 4 cạnh dọc/ngang, rung **Taptic Engine** |

## Cấu trúc thư mục

```text
pocket-presenter/
├── Makefile         # Các lệnh đóng gói xuất thẳng ra thư mục output/
├── output/          # Nơi chứa Pocket Presenter.app và bộ cài .dmg sau khi build
├── public/          # Giao diện Web tĩnh (nhúng trực tiếp vào binary Rust qua include_bytes!)
├── samples/         # Tệp .pptx mẫu nhúng sẵn để thử nghiệm nhanh
└── src-tauri/       # Toàn bộ mã nguồn Rust (Axum server, Auth 2FA, PPTX parser, Tauri Menu Bar & Tests)
```

## Xây dựng & Chạy ứng dụng

```bash
# Đóng gói Pocket Presenter.app xuất thẳng ra thư mục ./output/
make build

# Đóng gói cả .app và bộ cài .dmg xuất thẳng ra thư mục ./output/
make dmg

# Đóng gói và cài thẳng vào /Applications
make install

# Chạy chế độ phát triển hoặc chạy bộ kiểm thử tự động
make dev
make test
```

Sau khi chạy `make build`, file ứng dụng nằm ngay tại `output/Pocket Presenter.app` (hoặc mở ngay bằng `open "output/Pocket Presenter.app"`).

## Khi đi thuyết trình thực tế (Wi-Fi hội trường bật Client Isolation)

- **Không dây cho iPhone & Android**: Bật **Điểm truy cập cá nhân (Personal Hotspot)** trên điện thoại cho MacBook kết nối vào, chọn mạng đó trong mục **Mạng kết nối** trên `Pocket Presenter.app` rồi quét mã QR.
- **Qua cáp USB cho Android**: Cắm cáp USB, chạy `adb reverse tcp:4321 tcp:4321` và mở đường dẫn USB hiển thị trong ứng dụng trên Chrome.
