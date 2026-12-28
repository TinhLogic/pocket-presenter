#!/usr/bin/env node
import QRCode from 'qrcode';
import { generateOtpCode } from './auth.ts';
import { startPresenterServer } from './server.ts';

interface CliArgs {
  port: number;
  useHttps: boolean;
  pin: string | null;
  pptxPath?: string;
}

function parseCliArgs(argv: string[]): CliArgs {
  let port = Number.parseInt(process.env.PORT ?? '4321', 10) || 4321;
  let useHttps = false;
  let pin: string | null = generateOtpCode(6);
  let pptxPath: string | undefined;

  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (!arg) continue;
    if (arg === '--https') {
      useHttps = true;
    } else if (arg === '--no-pin') {
      pin = null;
    } else if (arg === '--pin' && argv[i + 1]) {
      pin = String(argv[i + 1]);
      i += 1;
    } else if ((arg === '--port' || arg === '-p') && argv[i + 1]) {
      port = Number.parseInt(String(argv[i + 1]), 10) || 4321;
      i += 1;
    } else if (!arg.startsWith('-') && arg.toLowerCase().endsWith('.pptx')) {
      pptxPath = arg;
    }
  }

  return { port, useHttps, pin, pptxPath };
}

async function main(): Promise<void> {
  const args = parseCliArgs(process.argv.slice(2));
  const running = await startPresenterServer({
    port: args.port,
    useHttps: args.useHttps,
    pin: args.pin,
    initialPptxPath: args.pptxPath,
    onPairingUpdated: (snap, reason) => {
      if (reason === 'qr_claimed' && snap.otp) {
        console.log(`\n[OTP] Điện thoại vừa quét QR và yêu cầu OTP -> Mã OTP: ${snap.otp}\n`);
      } else if (reason === 'connected') {
        console.log('[OTP] Thiết bị đã xác thực thành công — cặp QR + OTP đã tự khóa.');
      } else if (reason === 'expired') {
        console.log('[OTP] Cặp QR + OTP cũ đã hết hạn -> Đã tự tạo cặp mới trên /host.');
      } else if (reason === 'too_many_failures') {
        console.log('[OTP] Cặp QR + OTP cũ bị hủy do nhập sai nhiều lần -> Đã tạo cặp mới trên /host.');
      }
    },
  });

  const qrTerminal = await QRCode.toString(running.primaryQrUrl, {
    type: 'terminal',
    small: true,
  });

  console.log('\n============================================================');
  console.log('  POCKET PRESENTER — macOS -> Xperia XZ2 / iPhone 15 / 17 Pro');
  console.log('============================================================\n');
  console.log('Quét mã QR bằng camera (iPhone 15 / 17 Pro / Xperia XZ2):\n');
  console.log(qrTerminal);

  if (running.endpoints.length > 0) {
    console.log('Địa chỉ kết nối không dây (Wi-Fi LAN / Hotspot):');
    for (const ep of running.endpoints) {
      console.log(`  - ${ep.label}: ${ep.url}`);
    }
  } else {
    console.log('Chưa phát hiện mạng Wi-Fi/Hotspot. Bạn có thể bật Hotspot hoặc dùng cáp USB:');
    console.log(`  - Qua cáp USB (adb reverse): ${running.protocol}://localhost:${running.port}`);
  }

  if (running.pin) {
    console.log('\nXác thực 2 lớp (QR + OTP) đang bật:');
    console.log('  (1) Dùng camera điện thoại quét mã QR trên màn hình.');
    console.log('  (2) Khi điện thoại yêu cầu OTP, mã OTP 6 số sẽ hiện giữa màn hình /host (và tại Terminal này).');
    console.log('  Sau khi kết nối, cặp QR + OTP sẽ tự khóa; mở /host để tạo cặp mới nếu cần nối thêm máy.');
  }

  console.log(`\nBảng điều phối trên máy Mac: ${running.hostDashboardUrl}`);
  console.log('Dự phòng hội trường chặn Wi-Fi: cắm cáp USB và chạy `npm run adb:reverse`');
  console.log('Nhấn Ctrl+C để dừng server.\n');

  const shutdown = async (): Promise<void> => {
    await running.close();
    process.exit(0);
  };

  process.on('SIGINT', () => void shutdown());
  process.on('SIGTERM', () => void shutdown());
}

void main();
