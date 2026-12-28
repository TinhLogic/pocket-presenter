# Pocket Presenter

Màn hình nhắc bài (Presenter View) và điều khiển slide không dây chạy server nội bộ trên **macOS**, tương thích chuẩn khung hình và phần cứng của cả **Sony Xperia XZ2**, **iPhone 15** lẫn **iPhone 17 Pro** (có thể mở đồng thời trên nhiều máy cùng lúc).

## Tối ưu riêng theo từng dòng điện thoại

| Thiết bị | Kích thước & Tấm nền | Viewport CSS | Chế độ tối ưu tự động |
| :--- | :--- | :--- | :--- |
| **Sony Xperia XZ2** | 5.7" IPS LCD (18:9, `1080×2160`) | `360 × 720 pt` (`@3x`) | Nền **Tối dịu IPS (`#111316`)**, chống lóa chữ, rung `Vibration API`, Fullscreen API gốc |
| **iPhone 15** | 6.1" Super Retina XDR OLED (19.5:9, `1179×2556`) | `393 × 852 pt` (`@3x`) | Nền **Đen tuyền OLED (`#000000`)**, đệm Safe Area 4 cạnh tránh **Dynamic Island & Home Indicator**, rung **Taptic Engine** (iOS 18+) |
| **iPhone 17 Pro** | 6.3" Super Retina XDR OLED 120Hz (19.5:9, `1206×2622`) | `402 × 874 pt` (`@3x`) | Nền **Đen tuyền OLED (`#000000`)**, bố cục rộng rãi theo chiều cao `874 pt`, Safe Area 4 cạnh dọc/ngang, rung **Taptic Engine** |

- **Đồng bộ hai chiều với Microsoft PowerPoint trên macOS**: Sử dụng AppleEvents gốc (`PowerPoint.sdef`) nên không cần cửa sổ PowerPoint đang được focus khi họp Zoom / Google Meet, và tự nhảy ghi chú trên mọi điện thoại đang mở khi bạn bấm phím mũi tên trên MacBook.
- **Xem thử đa thiết bị ngay trên máy Mac**: Mở `http://localhost:4321/host` để chuyển đổi trực tiếp giữa khung mô phỏng **Sony Xperia XZ2 (`360×720`)**, **iPhone 15 (`393×852`)** và **iPhone 17 Pro (`402×874`)** (hỗ trợ cả xoay ngang đặt bục giảng).
- **Chống tự tắt màn hình trên cả Safari iOS và Chrome Android**: Kết hợp `Screen Wake Lock API` và luồng video câm `1.5 KB` (`playsinline` / `webkit-playsinline`) kích hoạt đồng bộ ngay từ cú chạm đầu tiên.

## Cách chạy nhanh

```bash
npm start
```

1. Mở **Microsoft PowerPoint** trên máy Mac và mở file `.pptx` của bạn (hoặc mở thử `samples/xz2-demo-deck.pptx`).
2. Dùng ứng dụng **Camera** trên **iPhone 15 / iPhone 17 Pro** hoặc **Sony Xperia XZ2** quét mã QR trên Terminal (hoặc tại `http://localhost:4321/host`).
3. **Mẹo mở toàn màn hình trên iPhone 15 / iPhone 17 Pro**: Trên Safari, chạm nút **Chia sẻ (Share) → Thêm vào MH chính (Add to Home Screen)**. Mở từ biểu tượng ngoài màn hình chính sẽ ẩn hoàn toàn thanh địa chỉ Safari và ôm sát vùng Dynamic Island.

## Khi đi thuyết trình thực tế (Wi-Fi hội trường bật Client Isolation)

- **Không dây cho cả iPhone & Xperia XZ2**: Bật **Điểm truy cập cá nhân (Personal Hotspot)** trên iPhone 15 / 17 Pro (hoặc Hotspot trên XZ2) cho MacBook kết nối vào, sau đó mở `http://localhost:4321/host` chọn mạng vừa kết nối để quét mã QR.
- **Qua cáp USB cho Xperia XZ2**: Cắm cáp USB, chạy `npm run adb:reverse` và mở `http://localhost:4321` trên Chrome.
