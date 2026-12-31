<h1 align="center">Đóng góp cho Pocket Box</h1>

<p align="center">
  <b>Tiếng Việt</b> | <a href="CONTRIBUTING.en.md">English</a>
</p>

Cảm ơn bạn đã quan tâm. Tài liệu này hướng dẫn cách báo lỗi, chạy dự án trên máy và gửi thay đổi.

Tính năng, yêu cầu hệ thống và cấu trúc thư mục nằm trong [README.md](README.md).

## Báo lỗi và đề xuất tính năng

Trước khi tạo issue, hãy tìm xem đã có ai báo chưa. Khi báo lỗi, vui lòng ghi:

- Hệ điều hành máy tính (macOS / Windows, kèm phiên bản) và phiên bản PowerPoint nếu có dùng
- Thiết bị và trình duyệt trên điện thoại / iPad
- Loại mạng: Wi-Fi, Hotspot hay USB
- Các bước tái hiện, kết quả mong đợi và kết quả thực tế
- Ảnh chụp màn hình; nếu slide hiển thị sai, kèm số slide và một tệp `.pptx` nhỏ tái hiện được lỗi

Đừng đính kèm bài thuyết trình có nội dung riêng tư, mã QR hoặc OTP còn hiệu lực.

**Lỗi bảo mật** (vượt qua QR/OTP, chiếm phiên, đọc slide khi chưa xác thực…): không đăng chi tiết khai thác công khai. Hãy liên hệ riêng với chủ repo trước.

## Chuẩn bị môi trường

1. Cài **Rust / Cargo** (bản stable) và **Tauri CLI v2**:

   ```bash
   cargo install tauri-cli --version "^2" --locked
   ```

2. Tải mã nguồn, chạy test rồi mở app ở chế độ phát triển:

   ```bash
   git clone https://github.com/TinhLogic/pocket-presenter.git
   cd pocket-presenter
   make test
   make dev
   ```

Không cần Node.js. Muốn build bộ cài Windows từ macOS (`make exe`), xem phần **Cài đặt** trong README.

## Những điều cần biết khi sửa code

- **Giao diện được nhúng vào app.** Các tệp trong `public/` được đưa vào binary bằng `include_bytes!`, nên phải build lại mới thấy thay đổi. Thêm tệp mới thì cần khai báo và tạo route trong `src-tauri/src/server.rs`.
- **Giao diện là HTML/CSS/JS thuần**, không dùng framework hay bước build. CSP chỉ cho phép script từ chính app, nên không dùng script nội tuyến hoặc CDN.
- **App chạy trên cả macOS và Windows.** Code riêng cho từng hệ điều hành đặt sau `#[cfg(target_os = "...")]`. Chữ hiển thị chung dùng "máy tính", không dùng "máy Mac".
- **Chữ trên giao diện cần có cả tiếng Việt và tiếng Anh.** Viết tiếng Việt ngay trong HTML/JS (trong JS bọc bằng `t('…')`, phần thay đổi để dạng `{tên}`), rồi thêm bản tiếng Anh vào `public/i18n.js`. Chữ sinh ra từ Rust đặt trong `src-tauri/src/i18n.rs`. `make test` sẽ báo nếu thiếu bản dịch. Nếu chỉ viết được một trong hai thứ tiếng, hãy ghi rõ trong pull request và nhờ dịch giúp.
- **Dữ liệu từ `.pptx` là dữ liệu không tin cậy.** Mọi chuỗi đưa vào SVG/HTML phải được escape, và cần có giới hạn kích thước khi đọc tệp.
- **Không nới lỏng xác thực** (QR dùng một lần, OTP, gắn IP, một phiên thiết bị, kiểm tra Origin) nếu chưa trao đổi trước trong issue.

## Kiểm thử

Chạy trước khi gửi thay đổi:

```bash
make test
```

- Sửa lỗi hoặc thêm logic thì thêm test vào `src-tauri/tests/presenter_test.rs`. Test không được phụ thuộc vào PowerPoint: đặt `enable_powerpoint_polling: false`, `enable_live_modules: false` và dùng `port: 0`.
- Test tự động không kiểm tra được bàn phím ảo, Safari hay PowerPoint thật. Nếu thay đổi chạm tới các phần này, hãy thử thủ công và ghi trong pull request bạn đã thử trên thiết bị nào:
  - Quét QR, nhập OTP, ngắt mạng rồi kết nối lại
  - Chuyển slide từ cả điện thoại lẫn PowerPoint
  - Phóng to slide ở chiều dọc và ngang
  - Các theme Tối dịu, Đen tuyền và Sáng

## Nhánh và commit

Tách nhánh từ `main` mới nhất, đặt tên theo dạng `<type>/<mo-ta-ngan>`, ví dụ `fix/otp-keyboard-ios`.

Commit theo [Conventional Commits](https://www.conventionalcommits.org/), viết bằng tiếng Anh, không cần mã ticket:

```text
fix: open otp keyboard on first tap after qr scan

iOS and Android only show the virtual keyboard when focus happens inside a user gesture.

- Blur then refocus the OTP input on tap when the keyboard is not open yet
- Extend the tap area to the whole OTP overlay, excluding buttons
```

- `type` là một trong: `feat`, `fix`, `refactor`, `docs`, `style`, `test`, `chore`, `perf`
- Dòng đầu tối đa 50 ký tự, không có dấu chấm cuối câu
- Phần thân nêu lý do trước, rồi đến thay đổi; mỗi dòng tối đa 100 ký tự
- Mỗi commit làm một việc; tách `refactor` khỏi `feat` và `fix`
- Không commit `output/`, `src-tauri/target/`, secret hoặc bài thuyết trình cá nhân

## Gửi pull request

1. Với thay đổi lớn, mở issue trao đổi hướng làm trước.
2. Giữ pull request nhỏ, tập trung vào một mục tiêu.
3. Mô tả vấn đề, cách giải quyết và cách bạn đã kiểm tra. Thay đổi giao diện thì kèm ảnh trước và sau.
4. Cập nhật cả `README.md` và `README.en.md` nếu thay đổi cách cài đặt, cách dùng hoặc giới hạn của app. Nếu thay đổi quy trình đóng góp, cập nhật cả `CONTRIBUTING.md` và `CONTRIBUTING.en.md`.
