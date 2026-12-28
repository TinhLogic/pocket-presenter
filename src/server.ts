import crypto from 'node:crypto';
import fs from 'node:fs';
import http from 'node:http';
import https from 'node:https';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import QRCode from 'qrcode';
import { WebSocket, WebSocketServer } from 'ws';
import {
  AuthManager,
  type AuthSnapshot,
  type PairingUpdateReason,
} from './auth.ts';
import { DEMO_DECK_ID, DEMO_DECK_NAME, getDemoSlides } from './demo-deck.ts';
import {
  discoverNetworkEndpoints,
  ensureSelfSignedTls,
  type NetworkEndpoint,
} from './network.ts';
import { MacPowerPointBridge } from './powerpoint-bridge.ts';
import { parsePptxBuffer } from './pptx-parser.ts';
import { renderSlidePreviewSvg } from './slide-svg.ts';
import type {
  ClientActionMessage,
  PresenterState,
  ScreenMode,
  SlideData,
  TimerState,
} from './types.ts';

export interface ServerOptions {
  port: number;
  useHttps: boolean;
  pin: string | null;
  initialPptxPath?: string;
  enablePowerPointPolling?: boolean;
  cacheDir?: string;
  otpTtlMs?: number;
  maxOtpAttemptsPerIp?: number;
  ipLockoutMs?: number;
  maxTotalOtpFailures?: number;
  now?: () => number;
  onOtpRotated?: (newOtp: string, reason: PairingUpdateReason) => void;
  onPairingUpdated?: (
    snapshot: AuthSnapshot,
    reason: PairingUpdateReason
  ) => void;
}

interface StandaloneDeck {
  deckId: string;
  deckName: string;
  filePath: string;
  slides: SlideData[];
  currentSlide: number;
  screenMode: ScreenMode;
}

const SESSION_COOKIE_NAME = 'pp_session';
const QR_CHALLENGE_COOKIE_NAME = 'pp_qr_challenge';
const MAX_UPLOAD_BYTES = 80 * 1024 * 1024;

function parseCookies(cookieHeader: string | undefined): Record<string, string> {
  if (!cookieHeader) return {};
  const result: Record<string, string> = {};
  for (const pair of cookieHeader.split(';')) {
    const eqIdx = pair.indexOf('=');
    if (eqIdx <= 0) continue;
    const k = pair.slice(0, eqIdx).trim();
    const v = pair.slice(eqIdx + 1).trim();
    result[k] = decodeURIComponent(v);
  }
  return result;
}

function isLoopbackAddress(remoteAddress: string | undefined): boolean {
  if (!remoteAddress) return false;
  return (
    remoteAddress === '127.0.0.1' ||
    remoteAddress === '::1' ||
    remoteAddress === '::ffff:127.0.0.1'
  );
}

function readRequestBody(
  req: http.IncomingMessage,
  maxBytes: number
): Promise<Buffer> {
  return new Promise((resolve, reject) => {
    const chunks: Buffer[] = [];
    let total = 0;
    req.on('data', (chunk: Buffer) => {
      total += chunk.length;
      if (total > maxBytes) {
        req.destroy();
        reject(new Error('PAYLOAD_TOO_LARGE'));
        return;
      }
      chunks.push(chunk);
    });
    req.on('end', () => resolve(Buffer.concat(chunks)));
    req.on('error', reject);
  });
}

export interface RunningPresenterServer {
  port: number;
  protocol: 'http' | 'https';
  readonly pin: string | null;
  readonly qrToken: string;
  endpoints: NetworkEndpoint[];
  readonly primaryQrUrl: string;
  hostDashboardUrl: string;
  getAuthSnapshot: () => AuthSnapshot;
  rotateQr: () => string;
  rotateOtp: () => string | null;
  close: () => Promise<void>;
}

export async function startPresenterServer(
  options: ServerOptions
): Promise<RunningPresenterServer> {
  const __dirname = path.dirname(fileURLToPath(import.meta.url));
  const publicDir = path.resolve(__dirname, '..', 'public');
  const cacheDir =
    options.cacheDir ?? path.resolve(__dirname, '..', '.cache');

  let wss: WebSocketServer;
  const hostSockets = new Set<WebSocket>();
  const deviceSockets = new Set<WebSocket>();

  const notifyHostAuthUpdated = (reopenOtpModal = false): void => {
    const payload = JSON.stringify({ type: 'auth_updated', reopenOtpModal });
    for (const client of hostSockets) {
      if (client.readyState === WebSocket.OPEN) {
        client.send(payload);
      }
    }
  };

  const disconnectAllDeviceSockets = (reason: string): void => {
    for (const client of deviceSockets) {
      if (client.readyState === WebSocket.OPEN) {
        client.close(4001, reason);
      } else {
        client.terminate();
      }
    }
  };

  const auth = new AuthManager({
    initialOtp: options.pin,
    otpTtlMs: options.otpTtlMs,
    maxOtpAttemptsPerIp: options.maxOtpAttemptsPerIp,
    ipLockoutMs: options.ipLockoutMs,
    maxTotalOtpFailures: options.maxTotalOtpFailures,
    now: options.now,
    onSessionsInvalidated: () => {
      disconnectAllDeviceSockets('Session replaced');
    },
    onPairingUpdated: (snap, reason) => {
      if (snap.otp && (reason === 'expired' || reason === 'too_many_failures' || reason === 'manual')) {
        options.onOtpRotated?.(snap.otp, reason);
      }
      options.onPairingUpdated?.(snap, reason);
      notifyHostAuthUpdated();
    },
  });

  const isRequestAuthenticated = (req: http.IncomingMessage): boolean => {
    if (!auth.isEnabled()) return true;
    const cookies = parseCookies(req.headers.cookie);
    return auth.verifySessionToken(cookies[SESSION_COOKIE_NAME]) !== null;
  };

  const buildSessionCookie = (sessionToken: string): string => {
    const parts = [
      `${SESSION_COOKIE_NAME}=${sessionToken}`,
      'HttpOnly',
      'SameSite=Strict',
      'Path=/',
      'Max-Age=43200',
    ];
    if (options.useHttps) {
      parts.push('Secure');
    }
    return parts.join('; ');
  };

  const buildQrChallengeCookie = (challengeToken: string): string => {
    const parts = [
      `${QR_CHALLENGE_COOKIE_NAME}=${challengeToken}`,
      'HttpOnly',
      'SameSite=Strict',
      'Path=/',
      'Max-Age=300',
    ];
    if (options.useHttps) {
      parts.push('Secure');
    }
    return parts.join('; ');
  };

  const clearQrChallengeCookie = (): string => {
    const parts = [
      `${QR_CHALLENGE_COOKIE_NAME}=`,
      'HttpOnly',
      'SameSite=Strict',
      'Path=/',
      'Max-Age=0',
    ];
    if (options.useHttps) {
      parts.push('Secure');
    }
    return parts.join('; ');
  };

  const pptBridge = new MacPowerPointBridge(path.join(cacheDir, 'slides'));

  const uploadsDir = path.join(cacheDir, 'uploads');
  fs.mkdirSync(uploadsDir, { recursive: true });
  const sampleFallbackPath = path.resolve(
    __dirname,
    '..',
    'samples',
    'xz2-demo-deck.pptx'
  );

  let standaloneDeck: StandaloneDeck | null = null;
  const createStandaloneDeck = (
    fileName: string,
    bytes: Uint8Array,
    existingFilePath?: string
  ): StandaloneDeck => {
    const parsed = parsePptxBuffer(bytes);
    if (parsed.slides.length === 0) {
      throw new Error('EMPTY_PPTX');
    }
    const hash = crypto
      .createHash('sha1')
      .update(fileName)
      .update(bytes)
      .digest('hex')
      .slice(0, 10);
    const deckId = `file-${hash}`;
    const cleanName = path.basename(fileName);
    let savedPath = existingFilePath ?? '';
    if (!savedPath) {
      const safeDiskName = cleanName.replace(/[^a-zA-Z0-9._-\u00C0-\u1EF9 ]/g, '_');
      savedPath = path.join(
        uploadsDir,
        safeDiskName.toLowerCase().endsWith('.pptx')
          ? safeDiskName
          : `${safeDiskName}.pptx`
      );
      fs.writeFileSync(savedPath, bytes);
    }

    return {
      deckId,
      deckName: cleanName,
      filePath: savedPath,
      currentSlide: 1,
      screenMode: 'standalone',
      slides: parsed.slides.map((s) => ({
        ...s,
        previewUrl: `/api/slides/${deckId}/${s.index}.svg`,
      })),
    };
  };

  if (options.initialPptxPath) {
    const fullInitPath = path.resolve(options.initialPptxPath);
    const buf = fs.readFileSync(fullInitPath);
    standaloneDeck = createStandaloneDeck(
      path.basename(fullInitPath),
      new Uint8Array(buf),
      fullInitPath
    );
  }

  let demoSlideIndex = 1;
  let demoScreenMode: ScreenMode = 'standalone';

  const timer: TimerState = {
    status: 'idle',
    targetSeconds: 15 * 60,
    accumulatedMs: 0,
    startedAtMs: null,
  };

  let currentState: PresenterState = {
    deckId: standaloneDeck?.deckId ?? DEMO_DECK_ID,
    deckName: standaloneDeck?.deckName ?? DEMO_DECK_NAME,
    source: standaloneDeck ? 'pptx-file' : 'demo',
    powerpointRunning: false,
    slideShowActive: false,
    canLaunchPowerPoint:
      Boolean(standaloneDeck?.filePath) || fs.existsSync(sampleFallbackPath),
    canExportPng: false,
    pngExported: false,
    exportingPng: false,
    currentSlide: 1,
    totalSlides: standaloneDeck?.slides.length ?? getDemoSlides().length,
    screenMode: 'standalone',
    slides: standaloneDeck?.slides ?? getDemoSlides(),
    timer,
    serverTimeMs: Date.now(),
  };

  let lastStateSignature = '';
  const computeSignature = (st: PresenterState): string =>
    JSON.stringify({
      deckId: st.deckId,
      deckName: st.deckName,
      source: st.source,
      powerpointRunning: st.powerpointRunning,
      slideShowActive: st.slideShowActive,
      canLaunchPowerPoint: st.canLaunchPowerPoint,
      canExportPng: st.canExportPng,
      pngExported: st.pngExported,
      exportingPng: st.exportingPng,
      currentSlide: st.currentSlide,
      totalSlides: st.totalSlides,
      screenMode: st.screenMode,
      timer: st.timer,
    });

  const broadcastState = (force = false): void => {
    currentState = {
      ...currentState,
      timer: { ...timer },
      serverTimeMs: Date.now(),
    };
    const sig = computeSignature(currentState);
    if (!force && sig === lastStateSignature) {
      return;
    }
    lastStateSignature = sig;
    if (!wss) return;
    const payload = JSON.stringify({ type: 'state', state: currentState });
    for (const client of wss.clients) {
      if (client.readyState === WebSocket.OPEN) {
        client.send(payload);
      }
    }
  };

  let pollInFlight = false;
  const syncPresenterState = async (forceBroadcast = false): Promise<void> => {
    if (pollInFlight) return;
    pollInFlight = true;
    try {
      if (options.enablePowerPointPolling !== false) {
        const live = await pptBridge.pollStatus();
        if (live.running && live.hasPresentation) {
          const loaded = await pptBridge.ensureDeckLoaded(
            live,
            standaloneDeck?.filePath ?? null
          );
          currentState = {
            deckId: loaded.deckId,
            deckName: live.presentationName,
            source: 'powerpoint-live',
            powerpointRunning: true,
            slideShowActive: live.slideShowActive,
            canLaunchPowerPoint: true,
            canExportPng: loaded.canExportPng,
            pngExported: loaded.pngExported,
            exportingPng: pptBridge.isExportingPng(),
            currentSlide: live.currentSlide,
            totalSlides: loaded.slides.length || live.totalSlides,
            screenMode: live.screenMode,
            slides: loaded.slides,
            timer: { ...timer },
            serverTimeMs: Date.now(),
          };
          broadcastState(forceBroadcast);
          return;
        }

        if (standaloneDeck) {
          currentState = {
            deckId: standaloneDeck.deckId,
            deckName: standaloneDeck.deckName,
            source: 'pptx-file',
            powerpointRunning: live.running,
            slideShowActive: false,
            canLaunchPowerPoint: Boolean(standaloneDeck.filePath),
            canExportPng: false,
            pngExported: false,
            exportingPng: false,
            currentSlide: standaloneDeck.currentSlide,
            totalSlides: standaloneDeck.slides.length,
            screenMode: standaloneDeck.screenMode,
            slides: standaloneDeck.slides,
            timer: { ...timer },
            serverTimeMs: Date.now(),
          };
          broadcastState(forceBroadcast);
          return;
        }

        const demoSlides = getDemoSlides();
        currentState = {
          deckId: DEMO_DECK_ID,
          deckName: DEMO_DECK_NAME,
          source: 'demo',
          powerpointRunning: live.running,
          slideShowActive: false,
          canLaunchPowerPoint: fs.existsSync(sampleFallbackPath),
          canExportPng: false,
          pngExported: false,
          exportingPng: false,
          currentSlide: demoSlideIndex,
          totalSlides: demoSlides.length,
          screenMode: demoScreenMode,
          slides: demoSlides,
          timer: { ...timer },
          serverTimeMs: Date.now(),
        };
        broadcastState(forceBroadcast);
        return;
      }

      if (standaloneDeck) {
        currentState = {
          deckId: standaloneDeck.deckId,
          deckName: standaloneDeck.deckName,
          source: 'pptx-file',
          powerpointRunning: false,
          slideShowActive: false,
          canLaunchPowerPoint: false,
          canExportPng: false,
          pngExported: false,
          exportingPng: false,
          currentSlide: standaloneDeck.currentSlide,
          totalSlides: standaloneDeck.slides.length,
          screenMode: standaloneDeck.screenMode,
          slides: standaloneDeck.slides,
          timer: { ...timer },
          serverTimeMs: Date.now(),
        };
      } else {
        const demoSlides = getDemoSlides();
        currentState = {
          deckId: DEMO_DECK_ID,
          deckName: DEMO_DECK_NAME,
          source: 'demo',
          powerpointRunning: false,
          slideShowActive: false,
          canLaunchPowerPoint: false,
          canExportPng: false,
          pngExported: false,
          exportingPng: false,
          currentSlide: demoSlideIndex,
          totalSlides: demoSlides.length,
          screenMode: demoScreenMode,
          slides: demoSlides,
          timer: { ...timer },
          serverTimeMs: Date.now(),
        };
      }
      broadcastState(forceBroadcast);
    } finally {
      pollInFlight = false;
    }
  };

  const handleClientAction = async (msg: ClientActionMessage): Promise<void> => {
    switch (msg.type) {
      case 'timer_start': {
        if (timer.status !== 'running') {
          timer.status = 'running';
          timer.startedAtMs = Date.now();
          broadcastState(true);
        }
        return;
      }
      case 'timer_pause': {
        if (timer.status === 'running' && timer.startedAtMs !== null) {
          timer.accumulatedMs += Date.now() - timer.startedAtMs;
          timer.startedAtMs = null;
          timer.status = 'paused';
          broadcastState(true);
        }
        return;
      }
      case 'timer_reset': {
        timer.status = 'idle';
        timer.accumulatedMs = 0;
        timer.startedAtMs = null;
        broadcastState(true);
        return;
      }
      case 'timer_target': {
        const sec = Math.min(
          180 * 60,
          Math.max(60, Math.trunc(Number(msg.targetSeconds) || 900))
        );
        timer.targetSeconds = sec;
        broadcastState(true);
        return;
      }
      case 'refresh': {
        await syncPresenterState(true);
        return;
      }
      case 'export_png': {
        if (currentState.source === 'powerpoint-live') {
          currentState = { ...currentState, exportingPng: true };
          broadcastState(true);
          await pptBridge.exportCurrentDeckPngs();
          await syncPresenterState(true);
        }
        return;
      }
      case 'start_show': {
        const launchMode = msg.mode === 'window' ? 'window' : 'fullscreen';
        if (currentState.source === 'powerpoint-live') {
          await pptBridge.startSlideShow(launchMode, currentState.currentSlide);
          await syncPresenterState(true);
        } else if (standaloneDeck?.filePath) {
          await pptBridge.openFileAndStartSlideShow(
            standaloneDeck.filePath,
            standaloneDeck.currentSlide,
            launchMode
          );
          await syncPresenterState(true);
        } else if (fs.existsSync(sampleFallbackPath)) {
          await pptBridge.openFileAndStartSlideShow(
            sampleFallbackPath,
            1,
            launchMode
          );
          await syncPresenterState(true);
        }
        return;
      }
      case 'exit_show': {
        if (currentState.source === 'powerpoint-live') {
          await pptBridge.exitSlideShow();
          await syncPresenterState(true);
        }
        return;
      }
      case 'next': {
        if (currentState.source === 'powerpoint-live') {
          await pptBridge.nextSlide();
          await syncPresenterState(true);
        } else if (standaloneDeck) {
          standaloneDeck.currentSlide = Math.min(
            standaloneDeck.slides.length,
            standaloneDeck.currentSlide + 1
          );
          await syncPresenterState(true);
        } else {
          demoSlideIndex = Math.min(getDemoSlides().length, demoSlideIndex + 1);
          await syncPresenterState(true);
        }
        return;
      }
      case 'prev': {
        if (currentState.source === 'powerpoint-live') {
          await pptBridge.prevSlide();
          await syncPresenterState(true);
        } else if (standaloneDeck) {
          standaloneDeck.currentSlide = Math.max(
            1,
            standaloneDeck.currentSlide - 1
          );
          await syncPresenterState(true);
        } else {
          demoSlideIndex = Math.max(1, demoSlideIndex - 1);
          await syncPresenterState(true);
        }
        return;
      }
      case 'goto': {
        const requested = Math.max(
          1,
          Math.min(currentState.totalSlides, Math.trunc(Number(msg.slide) || 1))
        );
        if (currentState.source === 'powerpoint-live') {
          await pptBridge.gotoSlide(requested);
          await syncPresenterState(true);
        } else if (standaloneDeck) {
          standaloneDeck.currentSlide = requested;
          await syncPresenterState(true);
        } else {
          demoSlideIndex = requested;
          await syncPresenterState(true);
        }
        return;
      }
      case 'toggle_black':
      case 'toggle_white': {
        const mode = msg.type === 'toggle_black' ? 'black' : 'white';
        if (currentState.source === 'powerpoint-live') {
          await pptBridge.toggleScreenState(mode);
          await syncPresenterState(true);
        } else if (standaloneDeck) {
          standaloneDeck.screenMode =
            standaloneDeck.screenMode === mode ? 'standalone' : mode;
          await syncPresenterState(true);
        } else {
          demoScreenMode = demoScreenMode === mode ? 'standalone' : mode;
          await syncPresenterState(true);
        }
        return;
      }
    }
  };

  const setSecurityHeaders = (res: http.ServerResponse): void => {
    res.setHeader(
      'Content-Security-Policy',
      "default-src 'self'; img-src 'self' data:; media-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self'; connect-src 'self' ws: wss:; frame-ancestors 'self'"
    );
    res.setHeader('X-Content-Type-Options', 'nosniff');
    res.setHeader('Referrer-Policy', 'no-referrer');
  };

  const sendJson = (
    res: http.ServerResponse,
    statusCode: number,
    data: unknown
  ): void => {
    setSecurityHeaders(res);
    res.writeHead(statusCode, {
      'Content-Type': 'application/json; charset=utf-8',
      'Cache-Control': 'no-store',
    });
    res.end(JSON.stringify(data));
  };

  const serveStaticFile = (
    req: http.IncomingMessage,
    res: http.ServerResponse,
    filePath: string,
    contentType: string
  ): void => {
    if (!fs.existsSync(filePath)) {
      res.writeHead(404);
      res.end('Not found');
      return;
    }
    setSecurityHeaders(res);
    const stat = fs.statSync(filePath);
    const rangeHeader = req.headers.range;

    if (rangeHeader && contentType.startsWith('video/')) {
      const match = /bytes=(\d*)-(\d*)/.exec(rangeHeader);
      const start = match?.[1] ? Number.parseInt(match[1], 10) : 0;
      const end = match?.[2]
        ? Math.min(stat.size - 1, Number.parseInt(match[2], 10))
        : stat.size - 1;
      if (start >= 0 && start <= end && end < stat.size) {
        res.writeHead(206, {
          'Content-Type': contentType,
          'Content-Range': `bytes ${start}-${end}/${stat.size}`,
          'Accept-Ranges': 'bytes',
          'Content-Length': end - start + 1,
          'Cache-Control': 'public, max-age=3600',
        });
        fs.createReadStream(filePath, { start, end }).pipe(res);
        return;
      }
    }

    res.writeHead(200, {
      'Content-Type': contentType,
      'Content-Length': stat.size,
      'Accept-Ranges': 'bytes',
      'Cache-Control': 'no-cache',
    });
    fs.createReadStream(filePath).pipe(res);
  };

  const sendQrRejectedHtml = (
    res: http.ServerResponse,
    statusCode: number,
    title: string,
    description: string
  ): void => {
    setSecurityHeaders(res);
    res.writeHead(statusCode, {
      'Content-Type': 'text/html; charset=utf-8',
      'Cache-Control': 'no-store',
    });
    res.end(`<!DOCTYPE html>
<html lang="vi" data-theme="dark">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0, viewport-fit=cover" />
  <title>${title} — Pocket Presenter</title>
  <link rel="stylesheet" href="/styles.css" />
</head>
<body>
  <div class="pin-overlay">
    <div class="pin-card" role="alert">
      <h1 class="pin-title">${title}</h1>
      <p class="pin-desc">${description}</p>
      <a href="/" class="ctrl-btn ctrl-btn-next" style="width:100%;text-decoration:none">
        Mở màn hình nhập OTP
      </a>
    </div>
  </div>
</body>
</html>`);
  };

  const requestHandler = async (
    req: http.IncomingMessage,
    res: http.ServerResponse
  ): Promise<void> => {
    try {
      const parsedUrl = new URL(
        req.url ?? '/',
        `${options.useHttps ? 'https' : 'http'}://${req.headers.host ?? 'localhost'}`
      );
      const pathname = parsedUrl.pathname;

      // Bước 1 xác thực 2 lớp: Quét mã QR (?auth=<qrToken>) để nhận challenge cookie tạm và khóa QR không cho quét lại
      const authParam = parsedUrl.searchParams.get('auth');
      if (pathname === '/' && authParam !== null) {
        if (req.method === 'HEAD') {
          const used = auth.isQrTokenAlreadyUsed(authParam);
          setSecurityHeaders(res);
          res.writeHead(used ? 410 : 200, { 'Cache-Control': 'no-store' });
          res.end();
          return;
        }

        if (req.method === 'GET') {
          const qrResult = auth.consumeQrToken(
            authParam,
            req.socket.remoteAddress
          );
          if (qrResult.ok) {
            setSecurityHeaders(res);
            const headers: Record<string, string> = {
              Location: '/',
              'Cache-Control': 'no-store',
            };
            if (qrResult.challengeToken) {
              headers['Set-Cookie'] = buildQrChallengeCookie(
                qrResult.challengeToken
              );
            }
            res.writeHead(302, headers);
            res.end();
            return;
          }

          if (qrResult.reason === 'already_used') {
            sendQrRejectedHtml(
              res,
              410,
              'Mã QR đã được quét kết nối',
              'Mã QR chỉ dùng một lần và đã có thiết bị quét trước đó. Bấm Tạo mã QR mới trên máy Mac nếu cần kết nối lại'
            );
            return;
          }

          if (qrResult.reason === 'expired') {
            sendQrRejectedHtml(
              res,
              410,
              'Mã QR đã hết hạn',
              'Mã QR này đã hết hiệu lực và máy Mac vừa tạo mã mới. Quét lại mã QR mới để tiếp tục'
            );
            return;
          }

          if (qrResult.reason === 'locked') {
            setSecurityHeaders(res);
            res.setHeader('Retry-After', String(qrResult.retryAfterSeconds));
            sendQrRejectedHtml(
              res,
              429,
              'Tạm khóa truy cập QR',
              `Quá nhiều lượt thử mã QR không hợp lệ — thử lại sau ${qrResult.retryAfterSeconds} giây`
            );
            return;
          }

          sendQrRejectedHtml(
            res,
            403,
            'Mã QR không hợp lệ',
            'Liên kết QR không khớp với phiên hiện tại hoặc đã bị thay thế trên máy Mac'
          );
          return;
        }
      }

      if (req.method === 'GET' && pathname === '/api/session') {
        const cookies = parseCookies(req.headers.cookie);
        const snap = auth.getSnapshot();
        sendJson(res, 200, {
          authenticated:
            isRequestAuthenticated(req) ||
            isLoopbackAddress(req.socket.remoteAddress),
          pinRequired: auth.isEnabled(),
          qrScanned: auth.hasActiveQrChallenge(
            cookies[QR_CHALLENGE_COOKIE_NAME]
          ),
          pairingStatus: snap.pairingStatus,
          otpExpiresAtMs: snap.otpExpiresAtMs,
        });
        return;
      }

      if (req.method === 'POST' && pathname === '/api/auth/request-otp-display') {
        const cookies = parseCookies(req.headers.cookie);
        if (!auth.hasActiveQrChallenge(cookies[QR_CHALLENGE_COOKIE_NAME])) {
          sendJson(res, 403, {
            error: 'Vui lòng quét mã QR trên máy Mac trước khi yêu cầu hiển thị OTP.',
            qrRequired: true,
          });
          return;
        }
        notifyHostAuthUpdated(true);
        sendJson(res, 200, { ok: true });
        return;
      }

      if (req.method === 'POST' && pathname === '/api/auth') {
        const rawBody = await readRequestBody(req, 4096);
        let submittedOtp = '';
        try {
          const parsed = JSON.parse(rawBody.toString('utf8')) as {
            otp?: string;
            pin?: string;
          };
          submittedOtp = String(parsed.otp ?? parsed.pin ?? '').trim();
        } catch {
          sendJson(res, 400, { error: 'Dữ liệu không hợp lệ' });
          return;
        }

        if (auth.isEnabled() && submittedOtp.length === 0) {
          sendJson(res, 400, { error: 'Vui lòng nhập mã OTP' });
          return;
        }

        const cookies = parseCookies(req.headers.cookie);
        const challengeToken = cookies[QR_CHALLENGE_COOKIE_NAME];
        const result = auth.verifyOtp(
          submittedOtp,
          challengeToken,
          req.socket.remoteAddress
        );
        if (result.ok) {
          setSecurityHeaders(res);
          res.writeHead(200, {
            'Content-Type': 'application/json; charset=utf-8',
            'Set-Cookie': [
              buildSessionCookie(result.sessionToken),
              clearQrChallengeCookie(),
            ],
            'Cache-Control': 'no-store',
          });
          res.end(JSON.stringify({ authenticated: true }));
          return;
        }

        if (result.reason === 'locked') {
          setSecurityHeaders(res);
          res.writeHead(429, {
            'Content-Type': 'application/json; charset=utf-8',
            'Cache-Control': 'no-store',
            'Retry-After': String(result.retryAfterSeconds ?? 60),
          });
          res.end(
            JSON.stringify({
              error: `Quá số lần thử — thử lại sau ${result.retryAfterSeconds ?? 60} giây`,
              retryAfterSeconds: result.retryAfterSeconds ?? 60,
            })
          );
          return;
        }

        if (result.reason === 'qr_required') {
          sendJson(res, 403, {
            error: 'Quét mã QR trên máy Mac trước khi nhập OTP',
            qrRequired: true,
          });
          return;
        }

        if (result.reason === 'pair_locked') {
          sendJson(res, 401, {
            error: 'Phiên QR + OTP này đã khóa — tạo mã QR mới trên máy Mac',
            pairLocked: true,
          });
          return;
        }

        if (result.reason === 'expired') {
          sendJson(res, 401, {
            error: 'Mã QR & OTP đã hết hạn — quét lại mã mới trên máy Mac',
            otpExpired: true,
          });
          return;
        }

        if (result.reason === 'rotated_after_failures') {
          sendJson(res, 401, {
            error: 'OTP đã hủy do nhập sai nhiều lần — quét mã QR mới trên máy Mac',
            otpRotated: true,
          });
          return;
        }

        sendJson(res, 401, {
          error: `Mã OTP chưa đúng (còn ${result.remainingAttempts ?? 0} lần thử)`,
          remainingAttempts: result.remainingAttempts ?? 0,
        });
        return;
      }

      // Trang điều phối trên máy Mac (/host) chỉ mở cho kết nối loopback trên chính MacBook
      if (pathname === '/host' || pathname.startsWith('/api/host/')) {
        if (!isLoopbackAddress(req.socket.remoteAddress)) {
          sendJson(res, 403, {
            error: 'Trang điều phối Host chỉ cho phép mở trực tiếp trên máy Mac',
          });
          return;
        }

        if (req.method === 'GET' && pathname === '/host') {
          serveStaticFile(
            req,
            res,
            path.join(publicDir, 'host.html'),
            'text/html; charset=utf-8'
          );
          return;
        }

        if (req.method === 'GET' && pathname === '/api/host/info') {
          const snap = auth.getSnapshot();
          const protocol = options.useHttps ? 'https' : 'http';
          const endpoints = discoverNetworkEndpoints(actualPort, protocol);
          const selectedBaseUrl =
            parsedUrl.searchParams.get('baseUrl') ||
            endpoints[0]?.url ||
            `${protocol}://localhost:${actualPort}`;
          const targetUrl =
            snap.enabled && !snap.qrUsed
              ? `${selectedBaseUrl}/?auth=${snap.qrToken}`
              : !snap.enabled
              ? selectedBaseUrl
              : null;
          const qrDataUrl = targetUrl
            ? await QRCode.toDataURL(targetUrl, {
                margin: 1,
                width: 280,
                color: {
                  dark: '#ECEEF2',
                  light: '#20242B',
                },
              })
            : null;

          sendJson(res, 200, {
            port: actualPort,
            protocol,
            pin: snap.pairingStatus === 'qr_claimed' ? snap.otp : null,
            otpRequested: snap.pairingStatus === 'qr_claimed',
            otpEnabled: snap.enabled,
            pairingStatus: snap.pairingStatus,
            otpExpiresAtMs: snap.otpExpiresAtMs,
            otpRemainingSeconds: snap.otpRemainingSeconds,
            qrUsed: snap.qrUsed,
            qrConnected: snap.qrConnected,
            qrUsedAtMs: snap.qrUsedAtMs,
            activeSessions: snap.activeSessions,
            endpoints,
            usbUrl:
              snap.enabled && !snap.qrUsed
                ? `${protocol}://localhost:${actualPort}/?auth=${snap.qrToken}`
                : `${protocol}://localhost:${actualPort}`,
            selectedBaseUrl,
            qrTargetUrl: targetUrl,
            qrDataUrl,
            connectedClients: wss.clients.size,
            externalClients: deviceSockets.size,
            state: currentState,
          });
          return;
        }

        if (
          req.method === 'POST' &&
          (pathname === '/api/host/rotate-pairing' ||
            pathname === '/api/host/rotate-qr' ||
            pathname === '/api/host/rotate-otp')
        ) {
          const snap = auth.rotatePairingPair('manual');
          sendJson(res, 200, {
            ok: true,
            pin: snap.otp,
            pairingStatus: snap.pairingStatus,
            qrUsed: snap.qrUsed,
            otpExpiresAtMs: snap.otpExpiresAtMs,
            otpRemainingSeconds: snap.otpRemainingSeconds,
          });
          return;
        }

        if (req.method === 'POST' && pathname === '/api/host/revoke-sessions') {
          const revokedCount = auth.revokeAllSessions();
          disconnectAllDeviceSockets('Session revoked');
          auth.rotatePairingPair('manual');
          sendJson(res, 200, { ok: true, revokedCount });
          return;
        }

        if (req.method === 'POST' && pathname === '/api/host/upload-pptx') {
          const fileName = decodeURIComponent(
            String(req.headers['x-file-name'] ?? 'uploaded-deck.pptx')
          );
          const buf = await readRequestBody(req, MAX_UPLOAD_BYTES);
          standaloneDeck = createStandaloneDeck(fileName, new Uint8Array(buf));
          await syncPresenterState(true);
          sendJson(res, 200, {
            ok: true,
            deckName: standaloneDeck.deckName,
            totalSlides: standaloneDeck.slides.length,
          });
          return;
        }
      }

      // Ảnh xem trước slide (.svg hoặc .png) yêu cầu đã xác thực phiên
      const slideMatch = /^\/api\/slides\/([a-zA-Z0-9_-]+)\/(\d+)\.(svg|png)$/.exec(
        pathname
      );
      if (req.method === 'GET' && slideMatch) {
        if (
          !isRequestAuthenticated(req) &&
          !isLoopbackAddress(req.socket.remoteAddress)
        ) {
          res.writeHead(401);
          res.end('Unauthorized');
          return;
        }

        const deckId = slideMatch[1] ?? '';
        const slideIdx = Number.parseInt(slideMatch[2] ?? '1', 10);
        const ext = slideMatch[3];

        if (ext === 'png') {
          const pngPath = pptBridge.getExportedPngPath(deckId, slideIdx);
          if (pngPath) {
            setSecurityHeaders(res);
            res.writeHead(200, {
              'Content-Type': 'image/png',
              'Cache-Control': 'private, max-age=300',
            });
            fs.createReadStream(pngPath).pipe(res);
            return;
          }
        }

        const slide =
          currentState.slides.find((s) => s.index === slideIdx) ??
          currentState.slides[0];
        if (!slide) {
          res.writeHead(404);
          res.end('Slide not found');
          return;
        }

        const svg = renderSlidePreviewSvg(
          slide,
          currentState.totalSlides,
          currentState.deckName
        );
        res.writeHead(200, {
          'Content-Type': 'image/svg+xml; charset=utf-8',
          'Content-Security-Policy':
            "default-src 'none'; style-src 'unsafe-inline'",
          'Cache-Control': 'no-cache',
        });
        res.end(svg);
        return;
      }

      if (req.method === 'GET' && pathname === '/api/state') {
        if (
          !isRequestAuthenticated(req) &&
          !isLoopbackAddress(req.socket.remoteAddress)
        ) {
          sendJson(res, 401, { error: 'Chưa xác thực mã PIN' });
          return;
        }
        sendJson(res, 200, currentState);
        return;
      }

      // Tài nguyên tĩnh giao diện Web
      const staticRoutes: Record<string, { file: string; mime: string }> = {
        '/': { file: 'index.html', mime: 'text/html; charset=utf-8' },
        '/styles.css': { file: 'styles.css', mime: 'text/css; charset=utf-8' },
        '/app.js': {
          file: 'app.js',
          mime: 'application/javascript; charset=utf-8',
        },
        '/host.js': {
          file: 'host.js',
          mime: 'application/javascript; charset=utf-8',
        },
        '/manifest.webmanifest': {
          file: 'manifest.webmanifest',
          mime: 'application/manifest+json; charset=utf-8',
        },
        '/icon.svg': {
          file: 'icon.svg',
          mime: 'image/svg+xml; charset=utf-8',
        },
        '/apple-touch-icon.png': {
          file: 'apple-touch-icon.png',
          mime: 'image/png',
        },
        '/keepawake.mp4': {
          file: 'keepawake.mp4',
          mime: 'video/mp4',
        },
      };

      const route = staticRoutes[pathname];
      if (req.method === 'GET' && route) {
        serveStaticFile(req, res, path.join(publicDir, route.file), route.mime);
        return;
      }

      res.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' });
      res.end('404 Not Found');
    } catch (err) {
      const message =
        err instanceof Error ? err.message : 'Lỗi máy chủ nội bộ';
      sendJson(res, 500, { error: message });
    }
  };

  const preEndpoints = discoverNetworkEndpoints(
    options.port,
    options.useHttps ? 'https' : 'http'
  );

  const server: http.Server | https.Server = options.useHttps
    ? https.createServer(
        ensureSelfSignedTls(
          path.join(cacheDir, 'tls'),
          preEndpoints.map((e) => e.address)
        ),
        (req, res) => {
          void requestHandler(req, res);
        }
      )
    : http.createServer((req, res) => {
        void requestHandler(req, res);
      });

  wss = new WebSocketServer({ noServer: true });

  server.on('upgrade', (req, socket, head) => {
    const parsedUrl = new URL(
      req.url ?? '/',
      `http://${req.headers.host ?? 'localhost'}`
    );
    if (parsedUrl.pathname !== '/ws') {
      socket.destroy();
      return;
    }

    const originHeader = req.headers.origin;
    if (originHeader) {
      try {
        const originUrl = new URL(originHeader);
        if (req.headers.host && originUrl.host !== req.headers.host) {
          socket.write('HTTP/1.1 403 Forbidden\r\n\r\n');
          socket.destroy();
          return;
        }
      } catch {
        socket.write('HTTP/1.1 403 Forbidden\r\n\r\n');
        socket.destroy();
        return;
      }
    }

    const authorized =
      isRequestAuthenticated(req) || isLoopbackAddress(req.socket.remoteAddress);

    if (!authorized) {
      socket.write('HTTP/1.1 401 Unauthorized\r\n\r\n');
      socket.destroy();
      return;
    }

    wss.handleUpgrade(req, socket, head, (ws) => {
      wss.emit('connection', ws, req);
    });
  });

  wss.on('connection', (ws, req) => {
    const reqUrl = new URL(
      req.url ?? '/ws',
      `http://${req.headers.host ?? 'localhost'}`
    );
    const isHostSocket =
      isLoopbackAddress(req.socket.remoteAddress) &&
      reqUrl.searchParams.get('role') === 'host';
    if (isHostSocket) {
      hostSockets.add(ws);
    } else {
      deviceSockets.add(ws);
    }

    ws.on('close', () => {
      hostSockets.delete(ws);
      deviceSockets.delete(ws);
    });

    ws.send(
      JSON.stringify({
        type: 'state',
        state: {
          ...currentState,
          timer: { ...timer },
          serverTimeMs: Date.now(),
        },
      })
    );

    ws.on('message', (raw) => {
      try {
        const msg = JSON.parse(raw.toString('utf8')) as ClientActionMessage;
        void handleClientAction(msg);
      } catch {
        // Bỏ qua gói tin JSON không hợp lệ
      }
    });
  });

  await syncPresenterState(true);

  const pollTimer = setInterval(() => {
    void syncPresenterState(false);
  }, 350);

  await new Promise<void>((resolve, reject) => {
    server.once('error', reject);
    server.listen(options.port, '0.0.0.0', () => resolve());
  });

  const addr = server.address();
  const actualPort =
    typeof addr === 'object' && addr ? addr.port : options.port;
  const protocol = options.useHttps ? 'https' : 'http';
  const endpoints = discoverNetworkEndpoints(actualPort, protocol);
  const primaryBase =
    endpoints[0]?.url ?? `${protocol}://localhost:${actualPort}`;
  const hostDashboardUrl = `${protocol}://localhost:${actualPort}/host`;

  const close = async (): Promise<void> => {
    clearInterval(pollTimer);
    for (const client of wss.clients) {
      client.terminate();
    }
    await new Promise<void>((resolve) => wss.close(() => resolve()));
    await new Promise<void>((resolve) => server.close(() => resolve()));
  };

  return {
    port: actualPort,
    protocol,
    get pin() {
      return auth.getSnapshot().otp;
    },
    get qrToken() {
      return auth.getSnapshot().qrToken;
    },
    endpoints,
    get primaryQrUrl() {
      const snap = auth.getSnapshot();
      return snap.enabled ? `${primaryBase}/?auth=${snap.qrToken}` : primaryBase;
    },
    hostDashboardUrl,
    getAuthSnapshot: () => auth.getSnapshot(),
    rotateQr: () => auth.rotatePairingPair('manual').qrToken,
    rotateOtp: () => auth.rotatePairingPair('manual').otp,
    close,
  };
}
