import type { SlideData } from './types.ts';

export const DEMO_DECK_ID = 'demo-xz2-guide';
export const DEMO_DECK_NAME = 'Bản mẫu thử nghiệm — Pocket Presenter';

const RAW_DEMO_SLIDES: Omit<SlideData, 'previewUrl'>[] = [
  {
    index: 1,
    title: 'Pocket Presenter đa thiết bị (XZ2 & iPhone)',
    bodyLines: [
      'Màn hình nhắc bài không dây từ macOS sang Android & iOS',
      'Tối ưu cho Xperia XZ2 (IPS 18:9), iPhone 15 & 17 Pro (OLED 19.5:9)',
      'Đồng bộ hai chiều với Microsoft PowerPoint',
    ],
    notes:
      'Chào mừng bạn đến với bản chạy thử của Pocket Presenter.\n\nGiao diện tự động nhận diện loại thiết bị: trên Sony Xperia XZ2 dùng nền Tối dịu IPS (#111316), còn trên iPhone 15 và iPhone 17 Pro tự động bật nền Đen tuyền OLED (#000000) ôm khít Dynamic Island và kích hoạt phản hồi rung Taptic Engine.\n\nNgay khi bạn mở file .pptx trong Microsoft PowerPoint trên máy Mac, tất cả điện thoại đang kết nối sẽ tự động đồng bộ sang bài thuyết trình thật của bạn.',
  },
  {
    index: 2,
    title: 'Thiết kế tối ưu cho màn hình 18:9 cầm một tay',
    bodyLines: [
      'Ưu tiên không gian cho Speaker Notes chữ lớn',
      'Khung xem trước Slide hiện tại và kế tiếp thu gọn 1 chạm',
      'Xoay ngang máy khi đặt cố định trên bục giảng',
    ],
    notes:
      'Trên màn hình 5.7 inch tỷ lệ 18:9 của Xperia XZ2, chiều dọc ngắn hơn dòng 21:9. Vì vậy phần ảnh xem trước ở phía trên có thể đóng hoặc mở nhanh bằng nút Khung xem trước ở thanh trên để nhường trọn không gian cho lời nhắc.\n\nBạn hãy thử mở mục Tùy chỉnh ở góc trên bên phải rồi bấm A- hoặc A+ để chọn cỡ chữ vừa tầm mắt nhất khi cầm máy cách mặt khoảng 40 đến 50 cm.',
  },
  {
    index: 3,
    title: 'Đồng bộ hai chiều qua AppleEvents trên macOS',
    bodyLines: [
      'Điều khiển PowerPoint không cần cửa sổ đang được focus',
      'Tự nhảy ghi chú khi bấm phím mũi tên trên MacBook',
      'Hỗ trợ chế độ Màn hình đen (Black Screen) trên sân khấu',
    ],
    notes:
      'Khác với cách giả lập phím mũi tên thông thường, Pocket Presenter giao tiếp trực tiếp với tiến trình Microsoft PowerPoint qua AppleScript SDEF gốc.\n\nĐiểm lợi khi thuyết trình online trên Zoom hoặc Google Meet: dù bạn đang để chuột ở cửa sổ họp hay khung chat, bấm Next trên điện thoại vẫn chuyển đúng slide PowerPoint mà không cướp tiêu điểm chuột.',
  },
  {
    index: 4,
    title: 'Kiểm soát nhịp nói với đồng hồ đếm giờ sân khấu',
    bodyLines: [
      'Hiển thị thời gian đã nói và mốc thời lượng mục tiêu',
      'Tự chuyển màu vàng khi còn 20% thời gian',
      'Báo đỏ khi vượt quá thời lượng quy định',
    ],
    notes:
      'Chạm vào cụm đồng hồ ở góc trên để Bắt đầu, Tạm dừng hoặc chọn mốc thời lượng bài nói (ví dụ 10 phút, 15 phút, 30 phút).\n\nKhi còn dưới 20% quỹ thời gian, viền đồng hồ sẽ chuyển sang màu vàng hổ phách để bạn chủ động gói gọn ý, tránh bị cháy giáo án.',
  },
  {
    index: 5,
    title: 'Kết nối thực chiến tại hội trường và phòng họp',
    bodyLines: [
      'Mạng nội bộ / Hotspot: Quét mã QR từ Terminal hoặc trang Host',
      'Hội trường chặn Client Isolation: Bật Hotspot hoặc cắm cáp USB',
      'Lệnh dự phòng qua cáp: npm run adb:reverse',
    ],
    notes:
      'Mẹo đi thuyết trình thực tế: Wi-Fi khách ở nhiều hội trường bật tính năng Client Isolation khiến điện thoại không nhìn thấy IP của MacBook.\n\nKhi gặp tình huống đó, cách nhanh nhất cho thuyết trình cầm tay là phát Hotspot từ điện thoại cho MacBook bắt vào (hoặc ngược lại). Nếu đứng cố định tại bục, chỉ cần cắm cáp USB-C và chạy lệnh npm run adb:reverse là truy cập thẳng qua localhost với độ trễ bằng không.',
  },
];

export function getDemoSlides(): SlideData[] {
  return RAW_DEMO_SLIDES.map((s) => ({
    ...s,
    previewUrl: `/api/slides/${DEMO_DECK_ID}/${s.index}.svg`,
  }));
}
