// Dịch giao diện sang ngôn ngữ mà server ghi ở <html lang>. Chuỗi tiếng Việt trong HTML/JS
// chính là khóa tra cứu, thiếu bản dịch thì hiện nguyên tiếng Việt.
// Thêm chữ mới: viết tiếng Việt tại chỗ (trong JS bọc bằng t()), rồi thêm một dòng vào bảng dưới.
(() => {
  'use strict';

  const EN = {
    // Dùng chung
    'Đóng': 'Close',
    'Đang chiếu': 'Now showing',
    'Kế tiếp': 'Up next',
    'Trước': 'Back',
    'Tiếp theo': 'Next',

    // Trang điều khiển: thanh trên cùng và khung xem trước
    'Mở danh sách chọn slide': 'Open the slide list',
    'Đồng hồ thuyết trình và cài đặt': 'Presentation timer and settings',
    'Ẩn hoặc hiện khung ảnh xem trước slide': 'Show or hide slide previews',
    'Khung xem trước': 'Slide previews',
    'Tùy chỉnh cỡ chữ và chế độ trình chiếu': 'Text size and slide show settings',
    'Tùy chỉnh': 'Settings',
    'Chiếu Full PPT': 'Full screen',
    'Xem trước slide': 'Slide previews',
    'Xem trước slide hiện tại': 'Current slide preview',
    'Xem trước slide kế tiếp': 'Next slide preview',
    'Phóng to slide đang chiếu': 'Enlarge the current slide',
    'Phóng to slide kế tiếp': 'Enlarge the next slide',
    'Slide cuối cùng': 'Last slide',
    'Ghi chú diễn giả': 'Speaker notes',
    'Đang tải bài thuyết trình…': 'Loading presentation…',

    // Trang điều khiển: thanh nút dưới
    'Lùi về slide trước': 'Go to the previous slide',
    'Chuyển sang slide tiếp theo': 'Go to the next slide',
    'Che đen màn hình máy chiếu': 'Black out the projector',
    'Che đen màn hình chiếu (khi có bài)': 'Black out the projector (needs an open deck)',
    'Đang che đen — chạm để chiếu lại': 'Screen is black — tap to show slides again',
    'Bật hoặc thoát trình chiếu toàn màn hình': 'Start or exit the full-screen slide show',
    'Mở trình chiếu toàn màn hình': 'Start the full-screen slide show',
    'Mở trình chiếu toàn màn hình (khi có bài)':
      'Start the full-screen slide show (needs an open deck)',
    'Thoát trình chiếu toàn màn hình': 'Exit the full-screen slide show',

    // Trang điều khiển: danh sách slide
    'Chuyển đến slide': 'Go to slide',
    'Tìm số trang, tiêu đề hoặc ghi chú': 'Search number, title or notes',
    'Tìm slide': 'Search slides',
    'Xóa tìm kiếm': 'Clear search',
    'Không có slide nào khớp từ khóa': 'No slides match your search',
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
    'Tông màu màn hình': 'Screen theme',
    'Tối dịu IPS hoặc đen tuyền OLED': 'Soft dark for IPS or black for OLED',
    'Tối dịu (IPS)': 'Soft dark (IPS)',
    'Đen tuyền (OLED)': 'Black (OLED)',
    'Sáng (Phòng họp)': 'Light (Meeting room)',
    'Giữ màn hình sáng': 'Keep screen awake',
    'Kích hoạt khi chạm màn hình': 'Turns on when you tap the screen',
    'Chạm nút bất kỳ để kích hoạt': 'Tap any button to turn on',
    'Đang bật (Screen Wake Lock)': 'On (Screen Wake Lock)',
    'Đang bật (chế độ LAN Keep-Awake)': 'On (LAN keep-awake mode)',
    'Kích hoạt': 'Turn on',
    'Đang giữ sáng': 'Staying awake',

    // Trang điều khiển: PowerPoint và trạng thái bài
    'Trình chiếu PowerPoint': 'PowerPoint slide show',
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
    'Chưa mở bài': 'No deck open',
    'PowerPoint đang mở (chưa có bài)': 'PowerPoint is open (no deck)',
    'Đang trình chiếu: {deck}': 'Presenting: {deck}',
    'Đang soạn thảo: {deck}': 'Editing: {deck}',
    'Đã nạp tệp: {deck}': 'File loaded: {deck}',
    'Máy chiếu đang ở màn hình đen': 'The projector screen is black',
    'Đang mở tệp độc lập (chưa chiếu trên máy tính)':
      'Standalone file (not presenting on the computer)',
    'PowerPoint đang ở màn hình soạn thảo': 'PowerPoint is in editing view',
    'Chưa có bài thuyết trình — mở tệp .pptx trên máy tính để bắt đầu':
      'No presentation yet — open a .pptx file on the computer to start',
    'Chưa có bài thuyết trình': 'No presentation',
    'Chưa có bài': 'No deck',
    'Hết bài': 'End',
    'Tiếp: {title}': 'Next: {title}',
    'Mở tệp .pptx trên máy tính': 'Open a .pptx file on the computer',
    'Mở tệp trong PowerPoint hoặc kéo thả tệp .pptx trên máy tính để xem ghi chú':
      'Open a file in PowerPoint or drop a .pptx file into the app on the computer to see notes',
    'Slide chưa có ghi chú — nội dung chính:': 'No notes on this slide — main content:',
    'Slide không có ghi chú diễn giả': 'This slide has no speaker notes',

    // Trang điều khiển: xem phóng to
    'Slide đang chiếu': 'Current slide',
    'Slide kế tiếp': 'Next slide',
    'Đóng xem phóng to': 'Close enlarged view',

    // Trang điều khiển: ghép nối và kết nối mạng
    'Nhập mã OTP': 'Enter the OTP',
    'Mã OTP': 'OTP',
    'Nhập mã OTP 6 số hiển thị trên máy tính': 'Enter the 6-digit OTP shown on the computer',
    'Nhập mã OTP 6 số hiển thị trên máy tính để hoàn tất':
      'Enter the 6-digit OTP shown on the computer to finish',
    'Nhập mã OTP 6 số hiển thị trên máy tính để hoàn tất. Chạm vào màn hình để mở bàn phím':
      'Enter the 6-digit OTP shown on the computer to finish. Tap the screen to open the keyboard',
    'Kết nối': 'Connect',
    'Hiện lại OTP trên máy tính': 'Show OTP on the computer again',
    'Kiểm tra lại': 'Check again',
    'Quét mã QR để kết nối': 'Scan the QR code to connect',
    'Mở camera quét mã QR trên máy tính, sau đó nhập mã OTP':
      'Scan the QR code on the computer with your camera, then enter the OTP',
    'Thiết bị vừa đổi IP/mạng sau khi quét QR — tạo và quét lại mã QR mới trên máy tính':
      'Your device changed network after scanning — create a new QR code on the computer and scan it',
    'Cần quét lại mã QR mới trên máy tính': 'Scan the new QR code on the computer',
    'Quá số lần thử — thử lại sau {seconds} giây': 'Too many attempts — try again in {seconds}s',
    'Mã OTP chưa đúng': 'Wrong OTP',
    'Không kết nối được tới máy tính': "Can't reach the computer",
    'Mất kết nối mạng nội bộ': 'Local network connection lost',
    'Đang kết nối lại tới máy tính…': 'Reconnecting to the computer…',
    'Điện thoại đã mất kết nối Wi-Fi / Hotspot': 'This device lost its Wi-Fi / hotspot connection',

    // Bảng điều phối trên máy tính
    'Pocket Presenter — Bảng điều phối': 'Pocket Presenter — Control Panel',
    'Ngôn ngữ': 'Language',
    'Quét mã để kết nối': 'Scan to connect',
    'Mã QR kết nối thiết bị': 'QR code to connect a device',
    'Mã QR đã khóa': 'QR code locked',
    'Đã ghép nối phiên điều khiển hiện tại': 'Paired with the current session',
    'Đã quét QR — chờ nhập OTP': 'QR scanned — waiting for OTP',
    'Nhập mã OTP hiển thị trên máy tính để hoàn tất kết nối':
      'Enter the OTP shown on this computer to finish connecting',
    'Đã kết nối phiên hiện tại': 'Device connected',
    'Mã QR đã khóa để không thể quét lại': "The QR code is locked and can't be scanned again",
    'Hiện mã OTP': 'Show OTP',
    'Tạo mã QR mới': 'Create new QR code',
    'Mạng kết nối': 'Network',
    'Đang dò mạng': 'Finding networks',
    'Ngắt phiên hiện tại': 'End current session',
    'Bài thuyết trình': 'Presentation',
    'Điều khiển từ xa với Microsoft PowerPoint': 'Remote control for Microsoft PowerPoint',
    'Trạng thái': 'Status',
    'Đang kiểm tra': 'Checking',
    'Tệp đang mở': 'Open file',
    'Slide hiện tại': 'Current slide',
    'Trình chiếu toàn màn hình': 'Present full screen',
    'Mở & trình chiếu toàn màn hình': 'Open & present full screen',
    'Trình chiếu trong cửa sổ': 'Present in a window',
    'Đang tắt…': 'Exiting…',
    'Đang mở cửa sổ…': 'Opening window…',
    'Đang trình chiếu trên PowerPoint': 'Presenting in PowerPoint',
    'Đã kết nối PowerPoint — đang soạn thảo': 'Connected to PowerPoint — editing',
    'Đã nạp tệp .pptx — chưa trình chiếu': '.pptx file loaded — not presenting',
    'Chưa mở bài trong PowerPoint': 'No deck open in PowerPoint',
    'Chọn hoặc kéo thả tệp .pptx để đọc ghi chú và trình chiếu':
      'Choose or drop a .pptx file to read its notes and present',
    'Kéo thả tệp .pptx hoặc bấm để chọn': 'Drop a .pptx file here or click to choose',
    'Hỗ trợ đọc ghi chú diễn giả và trình chiếu độc lập':
      'Reads speaker notes and works without PowerPoint',
    'Vui lòng chọn tệp định dạng .pptx': 'Choose a .pptx file',
    'Đang đọc {file}…': 'Reading {file}…',
    'Đã nạp {deck} ({count} slide) — bấm trình chiếu để bắt đầu':
      'Loaded {deck} (slides: {count}) — press Present to start',
    'Không đọc được tệp .pptx này': "Couldn't read this .pptx file",
    'Thông tin ứng dụng': 'About this app',
    'Điều khiển PowerPoint và xem ghi chú từ điện thoại, iPad':
      'Control PowerPoint and read your notes from a phone or iPad',
    'Phiên bản': 'Version',
    'Tác giả': 'Author',
    'Mã nguồn trên GitHub': 'Source on GitHub',
    'Báo lỗi': 'Report a problem',
    'Mã OTP kết nối': 'Connection OTP',
    'Nhập 6 số dưới đây trên thiết bị vừa quét mã':
      'Enter these 6 digits on the device that scanned the code',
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
