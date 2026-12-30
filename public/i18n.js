// Dịch giao diện sang ngôn ngữ mà server ghi ở <html lang>. Chuỗi tiếng Việt trong HTML/JS
// chính là khóa tra cứu, thiếu bản dịch thì hiện nguyên tiếng Việt.
// Thêm chữ mới: viết tiếng Việt tại chỗ (trong JS bọc bằng t()), rồi thêm một dòng vào bảng dưới.
(() => {
  'use strict';

  const EN = {
    // Dùng chung
    'Đóng': 'Close',
    'Đang chiếu': 'Current',
    'Kế tiếp': 'Up next',
    'Trước': 'Back',
    'Tiếp': 'Next',

    // Trang điều khiển: thanh trên cùng và khung xem trước
    'Mở danh sách slide': 'Open slide list',
    'Đồng hồ và tùy chỉnh': 'Timer and settings',
    'Ẩn hoặc hiện ảnh xem trước slide': 'Show or hide slide previews',
    'Ảnh xem trước': 'Slide previews',
    'Cỡ chữ và chế độ trình chiếu': 'Text size and slideshow settings',
    'Tùy chỉnh': 'Settings',
    'Toàn màn hình': 'Full screen',
    'Xem trước slide': 'Slide previews',
    'Ảnh slide đang chiếu': 'Current slide preview',
    'Ảnh slide kế tiếp': 'Next slide preview',
    'Phóng to slide đang chiếu': 'Enlarge current slide',
    'Phóng to slide kế tiếp': 'Enlarge next slide',
    'Slide cuối': 'Last slide',
    'Ghi chú bài nói': 'Speaker notes',
    'Đang tải slide…': 'Loading presentation…',

    // Trang điều khiển: thanh nút dưới
    'Về slide trước': 'Previous slide',
    'Sang slide tiếp': 'Next slide',
    'Che đen màn hình': 'Black out screen',
    'Che đen màn hình (mở bài trước)': 'Black out screen (open a presentation first)',
    'Đang che đen — chạm để chiếu lại': 'Screen is black — tap to resume',
    'Bật hoặc thoát toàn màn hình': 'Start or exit full-screen slideshow',
    'Bật trình chiếu toàn màn hình': 'Start full-screen slideshow',
    'Chiếu toàn màn hình (mở bài trước)':
      'Start full-screen slideshow (open a presentation first)',
    'Thoát trình chiếu toàn màn hình': 'Exit full-screen slideshow',

    // Trang điều khiển: danh sách slide
    'Chọn slide': 'Go to slide',
    'Tìm theo số slide, tiêu đề hoặc ghi chú': 'Search by slide number, title, or notes',
    'Tìm slide': 'Search slides',
    'Xóa tìm kiếm': 'Clear search',
    'Không tìm thấy slide nào': 'No matching slides',
    'Không có ghi chú': 'No notes',

    // Trang điều khiển: đồng hồ và hiển thị
    'Đồng hồ & hiển thị': 'Timer & display',
    'Đồng hồ bài nói': 'Talk timer',
    'Bắt đầu': 'Start',
    'Tạm dừng': 'Pause',
    'Tiếp tục': 'Resume',
    'Đặt lại': 'Reset',
    'Thời lượng': 'Talk length',
    'Báo vàng khi còn 20%': 'Turns yellow with 20% left',
    '15 phút': '15 min',
    '{minutes} phút': '{minutes} min',
    'Cỡ chữ ghi chú': 'Notes text size',
    'Giảm cỡ chữ': 'Decrease text size',
    'Tăng cỡ chữ': 'Increase text size',
    'Giao diện': 'Theme',
    'Tối dịu (IPS), đen tuyền (OLED) hoặc sáng': 'Soft dark (IPS), pure black (OLED), or light',
    'Tối dịu (IPS)': 'Soft dark (IPS)',
    'Đen tuyền (OLED)': 'Pure black (OLED)',
    'Sáng (Phòng sáng)': 'Light (Bright room)',
    'Giữ màn hình sáng': 'Keep screen awake',
    'Chạm vào màn hình để bật': 'Tap anywhere to enable',
    'Chạm nút bất kỳ để bật': 'Tap any button to enable',
    'Đang bật (Wake Lock)': 'Active (Wake Lock)',
    'Đang bật (giữ sáng qua LAN)': 'Active (LAN keep-awake)',
    'Bật': 'Enable',
    'Đang bật': 'Active',

    // Trang điều khiển: PowerPoint và trạng thái bài
    'Trình chiếu PowerPoint': 'PowerPoint slideshow',
    'Đang kiểm tra PowerPoint…': 'Checking PowerPoint…',
    'Chiếu toàn màn hình': 'Start full screen',
    'Thoát toàn màn hình': 'Exit full screen',
    'Trình chiếu': 'Present',
    'Mở & trình chiếu': 'Open & present',
    'Chiếu tiếp': 'Resume',
    'Đang chiếu lại…': 'Resuming…',
    'Đang xử lý…': 'Working…',
    'Đang mở PowerPoint…': 'Opening PowerPoint…',
    'PowerPoint chưa mở': 'PowerPoint not open',
    'Chưa mở bài': 'No file',
    'PowerPoint đang mở (chưa có bài)': 'PowerPoint is open (no presentation)',
    'Đang chiếu: {deck}': 'Presenting: {deck}',
    'Đang chỉnh sửa: {deck}': 'Editing: {deck}',
    'Đã mở file: {deck}': 'Loaded: {deck}',
    'Màn hình đang được che đen': 'Screen is blacked out',
    'Đang xem trước file (chưa chiếu trên máy tính)':
      'Previewing file (not presenting on computer)',
    'PowerPoint chưa bật trình chiếu': 'PowerPoint is in editing view',
    'Chưa có bài — hãy mở file .pptx trên máy tính':
      'No presentation yet — open a .pptx file on your computer to start',
    'Chưa có bài': 'No presentation open',
    'Chưa có slide': 'No slides',
    'Hết bài': 'End',
    'Tiếp: {title}': 'Next: {title}',
    'Mở file .pptx trên máy tính': 'Open a .pptx file on your computer',
    'Mở bài trong PowerPoint hoặc kéo thả file .pptx vào app trên máy tính để xem ghi chú':
      'Open a file in PowerPoint or drop a .pptx file into the app on your computer to view notes',
    'Slide chưa có ghi chú — nội dung trên slide:': 'No speaker notes — slide text:',
    'Slide này không có ghi chú': 'No speaker notes on this slide',

    // Trang điều khiển: xem phóng to
    'Slide đang chiếu': 'Current slide',
    'Slide kế tiếp': 'Next slide',
    'Đóng ảnh slide': 'Close slide view',

    // Trang điều khiển: ghép nối và kết nối mạng
    'Nhập mã OTP': 'Enter OTP',
    'Mã OTP': 'OTP code',
    'Nhập 6 số OTP hiển thị trên máy tính': 'Enter the 6-digit OTP shown on your computer',
    'Nhập 6 số OTP trên máy tính để kết nối':
      'Enter the 6-digit OTP shown on your computer to connect',
    'Nhập 6 số OTP trên máy tính để kết nối. Chạm vào màn hình để mở bàn phím':
      'Enter the 6-digit OTP shown on your computer to connect. Tap anywhere to open the keyboard',
    'Kết nối': 'Connect',
    'Hiện lại OTP trên máy tính': 'Show OTP on computer',
    'Kiểm tra lại': 'Check again',
    'Quét mã QR để kết nối': 'Scan QR code to connect',
    'Dùng camera quét mã QR trên máy tính, rồi nhập mã OTP':
      'Scan the QR code on your computer with your camera, then enter the OTP',
    'Mạng vừa thay đổi sau khi quét QR — hãy tạo mã QR mới trên máy tính và quét lại':
      'Your network changed after scanning. Create a new QR code on your computer and scan it again',
    'Hãy quét mã QR mới trên máy tính': 'Scan a new QR code on your computer',
    'Nhập sai quá nhiều — thử lại sau {seconds} giây': 'Too many attempts — try again in {seconds}s',
    'Mã OTP không đúng': 'Incorrect OTP',
    'Không kết nối được với máy tính': "Couldn't reach your computer",
    'Mất kết nối tới máy tính': 'Lost connection to your computer',
    'Đang kết nối lại…': 'Reconnecting to your computer…',
    'Không có kết nối Wi-Fi hoặc Hotspot': 'No Wi-Fi or hotspot connection',

    // Bảng điều khiển trên máy tính
    'Pocket Presenter — Bảng điều khiển': 'Pocket Presenter — Control Panel',
    'Ngôn ngữ': 'Language',
    'Quét mã để kết nối': 'Scan to connect',
    'Mã QR để kết nối': 'QR code to connect a device',
    'Mã QR đã khóa': 'QR code locked',
    'Đã có thiết bị kết nối': 'A device is connected',
    'Đã quét QR — đang chờ OTP': 'QR scanned — waiting for OTP',
    'Nhập mã OTP trên màn hình để hoàn tất kết nối':
      'Enter the OTP shown on screen to finish connecting',
    'Thiết bị đã kết nối': 'Device connected',
    'Mã QR đã khóa để tránh quét lại': "QR code locked — can't be scanned again",
    'Hiện mã OTP': 'Show OTP',
    'Tạo mã QR mới': 'New QR code',
    'Mạng': 'Network',
    'Đang tìm mạng…': 'Detecting networks…',
    'Ngắt kết nối': 'Disconnect device',
    'Bài thuyết trình': 'Presentation',
    'Điều khiển Microsoft PowerPoint từ xa': 'Remote control for Microsoft PowerPoint',
    'Trạng thái': 'Status',
    'Đang kiểm tra…': 'Checking…',
    'File đang mở': 'Open file',
    'Slide hiện tại': 'Current slide',
    'Mở & chiếu toàn màn hình': 'Open & present full screen',
    'Chiếu trong cửa sổ': 'Present in a window',
    'Đang thoát…': 'Exiting…',
    'Đang mở…': 'Opening…',
    'Đang chiếu trên PowerPoint': 'Presenting in PowerPoint',
    'Đã kết nối PowerPoint — đang chỉnh sửa': 'Connected to PowerPoint — editing',
    'Đã mở file .pptx — chưa chiếu': 'File loaded — not presenting',
    'Chưa mở bài trong PowerPoint': 'No presentation open in PowerPoint',
    'Kéo thả hoặc bấm để chọn file .pptx':
      'Drop a .pptx file or click to browse',
    'Kéo thả file .pptx vào đây hoặc bấm để chọn': 'Drop a .pptx file here, or click to browse',
    'Xem ghi chú và slide ngay cả khi không có PowerPoint':
      'View speaker notes and slides without PowerPoint',
    'Hãy chọn file định dạng .pptx': 'Please select a .pptx file',
    'Đang tải {file}…': 'Loading {file}…',
    'Đã mở {deck} ({count} slide) — bấm Chiếu để bắt đầu':
      'Loaded {deck} ({count} slides) — click Present to start',
    'Không đọc được file .pptx này': "Couldn't read this .pptx file",
    'Giới thiệu': 'About',
    'Điều khiển PowerPoint và xem ghi chú trên điện thoại, iPad':
      'Control PowerPoint and read speaker notes from your phone or iPad',
    'Phiên bản': 'Version',
    'Tác giả': 'Author',
    'Mã nguồn trên GitHub': 'Source on GitHub',
    'Báo lỗi': 'Report an issue',
    'Mã OTP kết nối': 'Connection OTP',
    'Nhập 6 số này trên thiết bị vừa quét QR':
      'Enter this 6-digit code on your device',
    'Hết hạn sau 05:00': 'Expires in 05:00',
    'Hết hạn sau {time}': 'Expires in {time}',
    'Đang đồng bộ…': 'Syncing…',
  };

  const dictionary =
    document.documentElement.lang === 'en' ? new Map(Object.entries(EN)) : null;

  function translate(text) {
    return dictionary?.get(text) ?? text;
  }

  /** Dịch một chuỗi và điền các chỗ `{tên}` bằng giá trị trong `params`. */
  window.t = (text, params = {}) =>
    translate(text).replace(/\{(\w+)\}/g, (slot, name) =>
      name in params ? String(params[name]) : slot
    );

  if (!dictionary) return;

  // Chạy một lần trước app.js / host.js nên chỉ đụng chữ tĩnh, không đụng nội dung bài thuyết trình
  const walker = document.createTreeWalker(document.documentElement, NodeFilter.SHOW_TEXT);
  while (walker.nextNode()) {
    const node = walker.currentNode;
    const source = node.data.trim().replace(/\s+/g, ' ');
    if (source && translate(source) !== source) {
      node.data = translate(source);
    }
  }
  for (const attr of ['aria-label', 'title', 'placeholder', 'alt']) {
    for (const el of document.querySelectorAll(`[${attr}]`)) {
      el.setAttribute(attr, translate(el.getAttribute(attr)));
    }
  }
})();
