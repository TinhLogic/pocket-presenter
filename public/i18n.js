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
    'Tiếp theo': 'Next',

    // Trang điều khiển: thanh trên cùng và khung xem trước
    'Mở danh sách chọn slide': 'Open slide list',
    'Đồng hồ thuyết trình và cài đặt': 'Timer and settings',
    'Ẩn hoặc hiện khung ảnh xem trước slide': 'Show or hide slide previews',
    'Khung xem trước': 'Slide previews',
    'Tùy chỉnh cỡ chữ và chế độ trình chiếu': 'Text size and slideshow settings',
    'Tùy chỉnh': 'Settings',
    'Chiếu Full PPT': 'Full screen',
    'Xem trước slide': 'Slide previews',
    'Xem trước slide hiện tại': 'Current slide preview',
    'Xem trước slide kế tiếp': 'Next slide preview',
    'Phóng to slide đang chiếu': 'Enlarge current slide',
    'Phóng to slide kế tiếp': 'Enlarge next slide',
    'Slide cuối cùng': 'Last slide',
    'Ghi chú diễn giả': 'Speaker notes',
    'Đang tải bài thuyết trình…': 'Loading presentation…',

    // Trang điều khiển: thanh nút dưới
    'Lùi về slide trước': 'Previous slide',
    'Chuyển sang slide tiếp theo': 'Next slide',
    'Che đen màn hình máy chiếu': 'Black out screen',
    'Che đen màn hình chiếu (khi có bài)': 'Black out screen (open a presentation first)',
    'Đang che đen — chạm để chiếu lại': 'Screen is black — tap to resume',
    'Bật hoặc thoát trình chiếu toàn màn hình': 'Start or exit full-screen slideshow',
    'Mở trình chiếu toàn màn hình': 'Start full-screen slideshow',
    'Mở trình chiếu toàn màn hình (khi có bài)':
      'Start full-screen slideshow (open a presentation first)',
    'Thoát trình chiếu toàn màn hình': 'Exit full-screen slideshow',

    // Trang điều khiển: danh sách slide
    'Chuyển đến slide': 'Go to slide',
    'Tìm số trang, tiêu đề hoặc ghi chú': 'Search by slide number, title, or notes',
    'Tìm slide': 'Search slides',
    'Xóa tìm kiếm': 'Clear search',
    'Không có slide nào khớp từ khóa': 'No matching slides',
    'Không có ghi chú': 'No notes',

    // Trang điều khiển: đồng hồ và hiển thị
    'Đồng hồ & hiển thị': 'Timer & display',
    'Đồng hồ bài nói': 'Talk timer',
    'Bắt đầu': 'Start',
    'Tạm dừng': 'Pause',
    'Tiếp tục': 'Resume',
    'Đặt lại': 'Reset',
    'Thời lượng bài nói': 'Talk length',
    'Báo vàng khi còn 20%': 'Turns yellow with 20% left',
    '15 phút': '15 min',
    '{minutes} phút': '{minutes} min',
    'Cỡ chữ lời nhắc': 'Notes text size',
    'Giảm cỡ chữ': 'Decrease text size',
    'Tăng cỡ chữ': 'Increase text size',
    'Tông màu màn hình': 'Theme',
    'Tối dịu IPS hoặc đen tuyền OLED': 'Soft dark (IPS), pure black (OLED), or light',
    'Tối dịu (IPS)': 'Soft dark (IPS)',
    'Đen tuyền (OLED)': 'Pure black (OLED)',
    'Sáng (Phòng họp)': 'Light (Bright room)',
    'Giữ màn hình sáng': 'Keep screen awake',
    'Kích hoạt khi chạm màn hình': 'Tap anywhere to enable',
    'Chạm nút bất kỳ để kích hoạt': 'Tap any button to enable',
    'Đang bật (Screen Wake Lock)': 'Active (Wake Lock)',
    'Đang bật (chế độ LAN Keep-Awake)': 'Active (LAN keep-awake)',
    'Kích hoạt': 'Enable',
    'Đang giữ sáng': 'Active',

    // Trang điều khiển: PowerPoint và trạng thái bài
    'Trình chiếu PowerPoint': 'PowerPoint slideshow',
    'Đang kiểm tra PowerPoint…': 'Checking PowerPoint…',
    'Bật toàn màn hình': 'Start full screen',
    'Tắt toàn màn hình': 'Exit full screen',
    'Trình chiếu': 'Present',
    'Mở & trình chiếu': 'Open & present',
    'Chiếu tiếp': 'Resume',
    'Đang bật lại…': 'Resuming…',
    'Đang xử lý…': 'Working…',
    'Đang mở PowerPoint…': 'Opening PowerPoint…',
    'Chưa mở PowerPoint': 'PowerPoint not open',
    'Chưa mở bài': 'No file',
    'PowerPoint đang mở (chưa có bài)': 'PowerPoint is open (no presentation)',
    'Đang trình chiếu: {deck}': 'Presenting: {deck}',
    'Đang soạn thảo: {deck}': 'Editing: {deck}',
    'Đã nạp tệp: {deck}': 'Loaded: {deck}',
    'Máy chiếu đang ở màn hình đen': 'Screen is blacked out',
    'Đang mở tệp độc lập (chưa chiếu trên máy tính)':
      'Previewing file (not presenting on computer)',
    'PowerPoint đang ở màn hình soạn thảo': 'PowerPoint is in editing view',
    'Chưa có bài thuyết trình — mở tệp .pptx trên máy tính để bắt đầu':
      'No presentation yet — open a .pptx file on your computer to start',
    'Chưa có bài thuyết trình': 'No presentation open',
    'Chưa có bài': 'No slides',
    'Hết bài': 'End',
    'Tiếp: {title}': 'Next: {title}',
    'Mở tệp .pptx trên máy tính': 'Open a .pptx file on your computer',
    'Mở tệp trong PowerPoint hoặc kéo thả tệp .pptx trên máy tính để xem ghi chú':
      'Open a file in PowerPoint or drop a .pptx file into the app on your computer to view notes',
    'Slide chưa có ghi chú — nội dung chính:': 'No speaker notes — slide text:',
    'Slide không có ghi chú diễn giả': 'No speaker notes on this slide',

    // Trang điều khiển: xem phóng to
    'Slide đang chiếu': 'Current slide',
    'Slide kế tiếp': 'Next slide',
    'Đóng xem phóng to': 'Close slide view',

    // Trang điều khiển: ghép nối và kết nối mạng
    'Nhập mã OTP': 'Enter OTP',
    'Mã OTP': 'OTP code',
    'Nhập mã OTP 6 số hiển thị trên máy tính': 'Enter the 6-digit OTP shown on your computer',
    'Nhập mã OTP 6 số hiển thị trên máy tính để hoàn tất':
      'Enter the 6-digit OTP shown on your computer to connect',
    'Nhập mã OTP 6 số hiển thị trên máy tính để hoàn tất. Chạm vào màn hình để mở bàn phím':
      'Enter the 6-digit OTP shown on your computer to connect. Tap anywhere to open the keyboard',
    'Kết nối': 'Connect',
    'Hiện lại OTP trên máy tính': 'Show OTP on computer',
    'Kiểm tra lại': 'Check again',
    'Quét mã QR để kết nối': 'Scan QR code to connect',
    'Mở camera quét mã QR trên máy tính, sau đó nhập mã OTP':
      'Scan the QR code on your computer with your camera, then enter the OTP',
    'Thiết bị vừa đổi IP/mạng sau khi quét QR — tạo và quét lại mã QR mới trên máy tính':
      'Your network changed after scanning. Create a new QR code on your computer and scan it again',
    'Cần quét lại mã QR mới trên máy tính': 'Scan a new QR code on your computer',
    'Quá số lần thử — thử lại sau {seconds} giây': 'Too many attempts — try again in {seconds}s',
    'Mã OTP chưa đúng': 'Incorrect OTP',
    'Không kết nối được tới máy tính': "Couldn't reach your computer",
    'Mất kết nối mạng nội bộ': 'Lost connection to your computer',
    'Đang kết nối lại tới máy tính…': 'Reconnecting to your computer…',
    'Điện thoại đã mất kết nối Wi-Fi / Hotspot': 'No Wi-Fi or hotspot connection',

    // Bảng điều phối trên máy tính
    'Pocket Presenter — Bảng điều phối': 'Pocket Presenter — Control Panel',
    'Ngôn ngữ': 'Language',
    'Quét mã để kết nối': 'Scan to connect',
    'Mã QR kết nối thiết bị': 'QR code to connect a device',
    'Mã QR đã khóa': 'QR code locked',
    'Đã ghép nối phiên điều khiển hiện tại': 'A device is connected',
    'Đã quét QR — chờ nhập OTP': 'QR scanned — waiting for OTP',
    'Nhập mã OTP hiển thị trên máy tính để hoàn tất kết nối':
      'Enter the OTP shown on screen to finish connecting',
    'Đã kết nối phiên hiện tại': 'Device connected',
    'Mã QR đã khóa để không thể quét lại': "QR code locked — can't be scanned again",
    'Hiện mã OTP': 'Show OTP',
    'Tạo mã QR mới': 'New QR code',
    'Mạng kết nối': 'Network',
    'Đang dò mạng': 'Detecting networks…',
    'Ngắt phiên hiện tại': 'Disconnect device',
    'Bài thuyết trình': 'Presentation',
    'Điều khiển từ xa với Microsoft PowerPoint': 'Remote control for Microsoft PowerPoint',
    'Trạng thái': 'Status',
    'Đang kiểm tra': 'Checking…',
    'Tệp đang mở': 'Open file',
    'Slide hiện tại': 'Current slide',
    'Trình chiếu toàn màn hình': 'Present full screen',
    'Mở & trình chiếu toàn màn hình': 'Open & present full screen',
    'Trình chiếu trong cửa sổ': 'Present in a window',
    'Đang tắt…': 'Exiting…',
    'Đang mở cửa sổ…': 'Opening…',
    'Đang trình chiếu trên PowerPoint': 'Presenting in PowerPoint',
    'Đã kết nối PowerPoint — đang soạn thảo': 'Connected to PowerPoint — editing',
    'Đã nạp tệp .pptx — chưa trình chiếu': 'File loaded — not presenting',
    'Chưa mở bài trong PowerPoint': 'No presentation open in PowerPoint',
    'Chọn hoặc kéo thả tệp .pptx để đọc ghi chú và trình chiếu':
      'Drop a .pptx file or click to browse',
    'Kéo thả tệp .pptx hoặc bấm để chọn': 'Drop a .pptx file here, or click to browse',
    'Hỗ trợ đọc ghi chú diễn giả và trình chiếu độc lập':
      'View speaker notes and slides without PowerPoint',
    'Vui lòng chọn tệp định dạng .pptx': 'Please select a .pptx file',
    'Đang đọc {file}…': 'Loading {file}…',
    'Đã nạp {deck} ({count} slide) — bấm trình chiếu để bắt đầu':
      'Loaded {deck} ({count} slides) — click Present to start',
    'Không đọc được tệp .pptx này': "Couldn't read this .pptx file",
    'Thông tin ứng dụng': 'About',
    'Điều khiển PowerPoint và xem ghi chú từ điện thoại, iPad':
      'Control PowerPoint and read speaker notes from your phone or iPad',
    'Phiên bản': 'Version',
    'Tác giả': 'Author',
    'Mã nguồn trên GitHub': 'Source on GitHub',
    'Báo lỗi': 'Report an issue',
    'Mã OTP kết nối': 'Connection OTP',
    'Nhập 6 số dưới đây trên thiết bị vừa quét mã':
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
