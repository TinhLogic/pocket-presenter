import assert from 'node:assert/strict';
import os from 'node:os';
import path from 'node:path';
import { describe, it } from 'node:test';
import { strToU8, zipSync } from 'fflate';
import { WebSocket } from 'ws';
import { buildMinimalPptxBytes } from '../scripts/generate-sample-pptx.ts';
import { generateOtpCode } from '../src/auth.ts';
import { parsePptxBuffer } from '../src/pptx-parser.ts';
import { startPresenterServer } from '../src/server.ts';
import { renderSlidePreviewSvg } from '../src/slide-svg.ts';

describe('PPTX OpenXML Parser & SVG Renderer', () => {
  it('bỏ qua các thẻ số thứ tự trang trí (#1, 01, 1) khi chọn tiêu đề slide mẫu Canva', () => {
    const fakeCanvaPptx = zipSync({
      'ppt/slides/slide1.xml': strToU8(`<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:cSld><p:spTree>
    <p:sp><p:txBody><a:p><a:r><a:t>#1</a:t></a:r></a:p></p:txBody></p:sp>
    <p:sp><p:txBody><a:p><a:r><a:t>#2</a:t></a:r></a:p></p:txBody></p:sp>
    <p:sp><p:txBody><a:p><a:r><a:t>Nghiên cứu SeMalBERT</a:t></a:r></a:p></p:txBody></p:sp>
    <p:sp><p:txBody><a:p><a:r><a:t>Tác giả: Nguyễn Duy Tính</a:t></a:r></a:p></p:txBody></p:sp>
  </p:spTree></p:cSld>
</p:sld>`),
    });

    const parsed = parsePptxBuffer(fakeCanvaPptx);
    assert.equal(parsed.slides.length, 1);
    assert.equal(parsed.slides[0]?.title, 'Nghiên cứu SeMalBERT');
    assert.deepEqual(parsed.slides[0]?.bodyLines, ['Tác giả: Nguyễn Duy Tính']);
  });
  it('trích xuất đúng thứ tự slide, tiếng Việt có dấu và loại bỏ số trang khỏi Speaker Notes', () => {
    const pptxBytes = buildMinimalPptxBytes([
      {
        title: 'Mở đầu & Đặt vấn đề',
        bullets: ['Ý chính số 1', 'Ý chính số 2'],
        notes: 'Xin chào mọi người.\nĐoạn nhắc bài số một có ký tự <đặc biệt> & dấu nháy "kép".',
      },
      {
        title: 'Giải pháp kiến trúc',
        bullets: ['Đồng bộ WebSocket < 50ms'],
        notes: 'Nhấn mạnh ưu điểm không cướp focus cửa sổ khi họp Zoom.',
      },
    ]);

    const parsed = parsePptxBuffer(pptxBytes);
    assert.equal(parsed.slides.length, 2);

    const first = parsed.slides[0];
    assert.ok(first);
    assert.equal(first.index, 1);
    assert.equal(first.title, 'Mở đầu & Đặt vấn đề');
    assert.deepEqual(first.bodyLines, ['Ý chính số 1', 'Ý chính số 2']);
    assert.ok(first.notes.includes('Xin chào mọi người.'));
    assert.ok(first.notes.includes('<đặc biệt> & dấu nháy "kép"'));
    // Đảm bảo placeholder sldNum ("1") không bị lẫn vào cuối lời nhắc
    assert.equal(first.notes.endsWith('\n1'), false);
  });

  it('mã hóa an toàn ký tự XML/HTML chống XSS khi dựng ảnh xem trước SVG', () => {
    const svg = renderSlidePreviewSvg(
      {
        index: 1,
        title: '<script>alert("xss")</script>',
        bodyLines: ['<img src=x onerror=alert(1)>'],
        notes: '',
        previewUrl: '/api/slides/test/1.svg',
      },
      3,
      'Deck & <Test>'
    );

    assert.equal(svg.includes('<script>'), false);
    assert.equal(svg.includes('<img '), false);
    assert.ok(svg.includes('&lt;script&gt;'));
  });
});

describe('Pocket Presenter HTTP & WebSocket Server', () => {
  it('xác thực 2 lớp (quét QR rồi nhập OTP gắn với QR), khóa cặp QR+OTP, stream 206 và đồng bộ WebSocket', async () => {
    const server = await startPresenterServer({
      port: 0,
      useHttps: false,
      pin: '2468',
      enablePowerPointPolling: false,
      cacheDir: path.join(os.tmpdir(), `pp-test-${Date.now()}`),
    });

    try {
      const baseUrl = `http://127.0.0.1:${server.port}`;

      // 0. Trước khi điện thoại quét QR yêu cầu OTP, /api/host/info không được lộ OTP
      const hostInfoInitial = await fetch(`${baseUrl}/api/host/info`).then((r) =>
        r.json()
      );
      assert.equal(hostInfoInitial.pairingStatus, 'active');
      assert.equal(hostInfoInitial.otpRequested, false);
      assert.equal(hostInfoInitial.pin, null);

      // 1. Nhập OTP khi chưa quét QR phải bị chặn 403 (qrRequired)
      const otpWithoutQr = await fetch(`${baseUrl}/api/auth`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ otp: '2468' }),
      });
      assert.equal(otpWithoutQr.status, 403);
      const otpWithoutQrBody = (await otpWithoutQr.json()) as {
        qrRequired?: boolean;
      };
      assert.equal(otpWithoutQrBody.qrRequired, true);

      // 2. HEAD không làm cháy QR; quét QR lần 1 chỉ cấp pp_qr_challenge (chưa cấp pp_session) và khóa QR
      const firstQrToken = server.qrToken;
      const headQr = await fetch(`${baseUrl}/?auth=${firstQrToken}`, {
        method: 'HEAD',
        redirect: 'manual',
      });
      assert.equal(headQr.status, 200);
      assert.equal(headQr.headers.get('set-cookie'), null);

      const qrRes = await fetch(`${baseUrl}/?auth=${firstQrToken}`, {
        redirect: 'manual',
      });
      assert.equal(qrRes.status, 302);
      assert.equal(qrRes.headers.get('location'), '/');
      const qrSetCookie = qrRes.headers.get('set-cookie') ?? '';
      assert.ok(qrSetCookie.includes('pp_qr_challenge='));
      assert.equal(qrSetCookie.includes('pp_session='), false);
      const challengeCookie = qrSetCookie.split(';')[0] ?? '';

      // Máy khác quét lại QR đó ngay lập tức bị chặn 410 Gone
      const secondQrRes = await fetch(`${baseUrl}/?auth=${firstQrToken}`, {
        redirect: 'manual',
      });
      assert.equal(secondQrRes.status, 410);
      assert.equal(secondQrRes.headers.get('set-cookie'), null);
      const secondQrHtml = await secondQrRes.text();
      assert.ok(secondQrHtml.includes('Mã QR đã được quét kết nối'));

      // Host info phải báo pairingStatus = qr_claimed, otpRequested = true, ẩn QR và lúc này mới trả OTP để hiện Modal
      const hostInfoClaimed = await fetch(`${baseUrl}/api/host/info`).then((r) =>
        r.json()
      );
      assert.equal(hostInfoClaimed.pairingStatus, 'qr_claimed');
      assert.equal(hostInfoClaimed.otpRequested, true);
      assert.equal(hostInfoClaimed.qrUsed, true);
      assert.equal(hostInfoClaimed.qrDataUrl, null);
      assert.equal(hostInfoClaimed.pin, '2468');

      // Kiểm tra điện thoại có thể gửi lại yêu cầu mở Modal OTP trên host (/api/auth/request-otp-display)
      const hostWs = new WebSocket(`ws://127.0.0.1:${server.port}/ws?role=host`);
      await new Promise<void>((resolve, reject) => {
        hostWs.once('message', () => resolve());
        hostWs.once('error', reject);
      });
      const reopenEventPromise = new Promise<any>((resolve, reject) => {
        const timer = setTimeout(() => reject(new Error('Host WS timeout')), 3000);
        hostWs.once('message', (raw) => {
          clearTimeout(timer);
          resolve(JSON.parse(raw.toString('utf8')));
        });
      });
      const reqDisplayRes = await fetch(
        `${baseUrl}/api/auth/request-otp-display`,
        {
          method: 'POST',
          headers: { Cookie: challengeCookie },
        }
      );
      assert.equal(reqDisplayRes.status, 200);
      const reopenMsg = await reopenEventPromise;
      assert.equal(reopenMsg.type, 'auth_updated');
      assert.equal(reopenMsg.reopenOtpModal, true);
      hostWs.close();

      // 3. Nhập sai OTP với challenge cookie bị từ chối 401
      const badAuth = await fetch(`${baseUrl}/api/auth`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Cookie: challengeCookie,
        },
        body: JSON.stringify({ otp: '0000' }),
      });
      assert.equal(badAuth.status, 401);

      // 4. Nhập đúng OTP gắn với QR -> cấp pp_session HttpOnly; SameSite=Strict và khóa cả cặp QR + OTP
      const goodAuth = await fetch(`${baseUrl}/api/auth`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Cookie: challengeCookie,
        },
        body: JSON.stringify({ otp: '2468' }),
      });
      assert.equal(goodAuth.status, 200);
      const setCookies = goodAuth.headers.getSetCookie();
      const sessionSetCookie =
        setCookies.find((c) => c.startsWith('pp_session=')) ?? '';
      assert.ok(sessionSetCookie.includes('HttpOnly'));
      assert.ok(sessionSetCookie.includes('SameSite=Strict'));
      const cookiePair = sessionSetCookie.split(';')[0] ?? '';

      // Sau khi kết nối xong, cả QR và OTP của cặp đó đều bị khóa
      assert.equal(server.pin, null);
      const hostInfoLocked = await fetch(`${baseUrl}/api/host/info`).then((r) =>
        r.json()
      );
      assert.equal(hostInfoLocked.pairingStatus, 'locked');
      assert.equal(hostInfoLocked.pin, null);
      assert.equal(hostInfoLocked.qrDataUrl, null);

      const replayOtp = await fetch(`${baseUrl}/api/auth`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Cookie: challengeCookie,
        },
        body: JSON.stringify({ otp: '2468' }),
      });
      assert.equal(replayOtp.status, 401);

      // 5. Kiểm tra HTTP Range 206 Partial Content cho /keepawake.mp4 và biểu tượng iOS /apple-touch-icon.png
      const videoRes = await fetch(`${baseUrl}/keepawake.mp4`, {
        headers: { Range: 'bytes=0-63' },
      });
      assert.equal(videoRes.status, 206);
      assert.equal(videoRes.headers.get('accept-ranges'), 'bytes');
      const chunk = await videoRes.arrayBuffer();
      assert.equal(chunk.byteLength, 64);

      const iconRes = await fetch(`${baseUrl}/apple-touch-icon.png`);
      assert.equal(iconRes.status, 200);
      assert.equal(iconRes.headers.get('content-type'), 'image/png');
      assert.ok(
        (iconRes.headers.get('content-security-policy') ?? '').includes(
          "frame-ancestors 'self'"
        )
      );

      // 6. Tải file .pptx lên Host API và kiểm tra đồng bộ WebSocket tức thì
      const samplePptx = buildMinimalPptxBytes([
        { title: 'Trang Một', bullets: ['A'], notes: 'Ghi chú trang 1' },
        { title: 'Trang Hai', bullets: ['B'], notes: 'Ghi chú trang 2' },
        { title: 'Trang Ba', bullets: ['C'], notes: 'Ghi chú trang 3' },
      ]);

      const uploadRes = await fetch(`${baseUrl}/api/host/upload-pptx`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/octet-stream',
          'X-File-Name': 'bai-thuyet-trinh.pptx',
        },
        body: samplePptx,
      });
      assert.equal(uploadRes.status, 200);

      const ws = new WebSocket(`ws://127.0.0.1:${server.port}/ws`, {
        headers: { Cookie: cookiePair },
      });

      const waitNextState = (): Promise<any> =>
        new Promise((resolve, reject) => {
          const timer = setTimeout(() => reject(new Error('WS timeout')), 3000);
          ws.once('message', (raw) => {
            clearTimeout(timer);
            const parsed = JSON.parse(raw.toString('utf8'));
            resolve(parsed.state);
          });
        });

      const initialState = await waitNextState();
      assert.equal(initialState.source, 'pptx-file');
      assert.equal(initialState.totalSlides, 3);
      assert.equal(initialState.currentSlide, 1);

      ws.send(JSON.stringify({ type: 'next' }));
      const afterNext = await waitNextState();
      assert.equal(afterNext.currentSlide, 2);
      assert.equal(afterNext.slides[1].notes, 'Ghi chú trang 2');

      ws.send(JSON.stringify({ type: 'goto', slide: 3 }));
      const afterGoto = await waitNextState();
      assert.equal(afterGoto.currentSlide, 3);

      ws.send(JSON.stringify({ type: 'toggle_black' }));
      const afterBlack = await waitNextState();
      assert.equal(afterBlack.screenMode, 'black');

      ws.close();
    } finally {
      await server.close();
    }
  });

  it('bảo vệ OTP chống brute-force (lockout 429), hết hạn TTL cặp QR+OTP, đổi cặp mới và thu hồi phiên', async () => {
    let fakeNow = 1_700_000_000_000;
    const rotatedEvents: Array<{ otp: string; reason: string }> = [];

    const otpSample = generateOtpCode(6);
    assert.match(otpSample, /^\d{6}$/);

    const server = await startPresenterServer({
      port: 0,
      useHttps: false,
      pin: '654321',
      otpTtlMs: 30_000,
      maxOtpAttemptsPerIp: 3,
      ipLockoutMs: 60_000,
      maxTotalOtpFailures: 4,
      now: () => fakeNow,
      onOtpRotated: (otp, reason) => rotatedEvents.push({ otp, reason }),
      enablePowerPointPolling: false,
      cacheDir: path.join(os.tmpdir(), `pp-sec-test-${Date.now()}`),
    });

    try {
      const baseUrl = `http://127.0.0.1:${server.port}`;

      // Quét QR để lấy challenge cookie cho cặp 1
      const qr1 = server.qrToken;
      const scan1 = await fetch(`${baseUrl}/?auth=${qr1}`, { redirect: 'manual' });
      assert.equal(scan1.status, 302);
      const challenge1 =
        (scan1.headers.get('set-cookie') ?? '').split(';')[0] ?? '';

      // 1. Nhập sai 2 lần trả 401 kèm số lần còn lại, lần thứ 3 bị khóa 429 + Retry-After
      for (let i = 1; i <= 2; i += 1) {
        const res = await fetch(`${baseUrl}/api/auth`, {
          method: 'POST',
          headers: {
            'Content-Type': 'application/json',
            Cookie: challenge1,
          },
          body: JSON.stringify({ otp: '111111' }),
        });
        assert.equal(res.status, 401);
        const body = (await res.json()) as { remainingAttempts?: number };
        assert.equal(body.remainingAttempts, 3 - i);
      }

      const lockedRes = await fetch(`${baseUrl}/api/auth`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Cookie: challenge1,
        },
        body: JSON.stringify({ otp: '111111' }),
      });
      assert.equal(lockedRes.status, 429);
      assert.equal(lockedRes.headers.get('retry-after'), '60');

      // Trong thời gian bị khóa, kể cả nhập đúng OTP cũng bị chặn 429
      const blockedEvenRight = await fetch(`${baseUrl}/api/auth`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Cookie: challenge1,
        },
        body: JSON.stringify({ otp: '654321' }),
      });
      assert.equal(blockedEvenRight.status, 429);

      // 2. Hết thời gian khóa nhưng quá TTL 30s -> cặp QR + OTP hết hạn, tự xoay sang cặp mới
      fakeNow += 61_000;
      const expiredRes = await fetch(`${baseUrl}/api/auth`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Cookie: challenge1,
        },
        body: JSON.stringify({ otp: '654321' }),
      });
      assert.equal(expiredRes.status, 401);
      const expiredBody = (await expiredRes.json()) as { otpExpired?: boolean };
      assert.equal(expiredBody.otpExpired, true);
      assert.notEqual(server.pin, '654321');
      assert.notEqual(server.qrToken, qr1);
      assert.equal(rotatedEvents.at(-1)?.reason, 'expired');

      // Challenge cũ không thể dùng để nhập OTP của cặp mới (phải quét QR mới)
      const staleChallengeAttempt = await fetch(`${baseUrl}/api/auth`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Cookie: challenge1,
        },
        body: JSON.stringify({ otp: server.pin ?? '' }),
      });
      assert.equal(staleChallengeAttempt.status, 403);

      // 3. Quét QR mới + nhập OTP mới thành công -> mở WebSocket hợp lệ & kiểm tra chặn CSWSH Origin
      const qr2 = server.qrToken;
      const otp2 = server.pin ?? '';
      assert.match(otp2, /^\d{6}$/);

      const scan2 = await fetch(`${baseUrl}/?auth=${qr2}`, { redirect: 'manual' });
      assert.equal(scan2.status, 302);
      const challenge2 =
        (scan2.headers.get('set-cookie') ?? '').split(';')[0] ?? '';

      const auth2 = await fetch(`${baseUrl}/api/auth`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Cookie: challenge2,
        },
        body: JSON.stringify({ otp: otp2 }),
      });
      assert.equal(auth2.status, 200);
      const sessionCookie =
        (
          auth2.headers
            .getSetCookie()
            .find((c) => c.startsWith('pp_session=')) ?? ''
        ).split(';')[0] ?? '';

      await new Promise<void>((resolve) => {
        const evilWs = new WebSocket(`ws://127.0.0.1:${server.port}/ws`, {
          headers: {
            Cookie: sessionCookie,
            Origin: 'https://evil.example',
          },
        });
        evilWs.once('unexpected-response', (_req, res) => {
          assert.equal(res.statusCode, 403);
          resolve();
        });
        evilWs.once('error', () => resolve());
      });

      const validWs = new WebSocket(`ws://127.0.0.1:${server.port}/ws`, {
        headers: { Cookie: sessionCookie },
      });
      await new Promise<void>((resolve, reject) => {
        validWs.once('message', () => resolve());
        validWs.once('error', reject);
      });

      // 4. Ngắt phiên hiện tại từ host: tắt hẳn phiên cũ (đóng WS 4001) và mở sẵn QR mới
      const closedPromise = new Promise<number>((resolve) => {
        validWs.once('close', (code) => resolve(code));
      });
      const revokeRes = await fetch(`${baseUrl}/api/host/revoke-sessions`, {
        method: 'POST',
      });
      assert.equal(revokeRes.status, 200);
      assert.equal(await closedPromise, 4001);
      assert.equal(server.getAuthSnapshot().activeSessions, 0);

      const qr3 = server.qrToken;
      const otp3 = server.pin ?? '';
      assert.notEqual(qr3, qr2);
      assert.match(otp3, /^\d{6}$/);

      // QR cũ vẫn bị từ chối 410 dù đã mở phiên mới
      const oldQrAfterRotate = await fetch(`${baseUrl}/?auth=${qr2}`, {
        redirect: 'manual',
      });
      assert.equal(oldQrAfterRotate.status, 410);

      // QR3 quét 1 lần rồi bị khóa ở lần quét thứ 2
      const scan3 = await fetch(`${baseUrl}/?auth=${qr3}`, { redirect: 'manual' });
      assert.equal(scan3.status, 302);
      const challenge3 =
        (scan3.headers.get('set-cookie') ?? '').split(';')[0] ?? '';
      const scan3Again = await fetch(`${baseUrl}/?auth=${qr3}`, {
        redirect: 'manual',
      });
      assert.equal(scan3Again.status, 410);

      // 5. Khi phiên 3 xác thực xong rồi mở phiên 4 (qua rotateOtp/hết hạn), phiên 3 bị tắt hẳn
      const auth3 = await fetch(`${baseUrl}/api/auth`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Cookie: challenge3,
        },
        body: JSON.stringify({ otp: otp3 }),
      });
      assert.equal(auth3.status, 200);
      assert.equal(server.getAuthSnapshot().activeSessions, 1);

      const session3Cookie =
        (
          auth3.headers
            .getSetCookie()
            .find((c) => c.startsWith('pp_session=')) ?? ''
        ).split(';')[0] ?? '';
      const ws3 = new WebSocket(`ws://127.0.0.1:${server.port}/ws`, {
        headers: { Cookie: session3Cookie },
      });
      await new Promise<void>((resolve, reject) => {
        ws3.once('message', () => resolve());
        ws3.once('error', reject);
      });
      const ws3Closed = new Promise<number>((resolve) => {
        ws3.once('close', (code) => resolve(code));
      });

      server.rotateOtp();
      assert.equal(await ws3Closed, 4001);
      assert.equal(server.getAuthSnapshot().activeSessions, 0);
    } finally {
      await server.close();
    }
  });
});
