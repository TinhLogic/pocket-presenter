import crypto from 'node:crypto';

export type PairingStatus = 'active' | 'qr_claimed' | 'locked';

export type PairingUpdateReason =
  | 'initial'
  | 'qr_claimed'
  | 'connected'
  | 'expired'
  | 'too_many_failures'
  | 'manual';

export interface AuthManagerOptions {
  /** Initial OTP/PIN; pass `null` to disable authentication (--no-pin) */
  initialOtp: string | null;
  /** How long each (QR + OTP) pairing remains valid in ms (default: 5 minutes) */
  otpTtlMs?: number;
  /** Max wrong OTP attempts per client IP before temporary lockout (default: 5) */
  maxOtpAttemptsPerIp?: number;
  /** Base IP lockout duration in ms; doubles per consecutive lockout (default: 60s) */
  ipLockoutMs?: number;
  /** Max total failed OTP attempts across all IPs before rotating pair (default: 10) */
  maxTotalOtpFailures?: number;
  /** Session lifetime in ms (default: 12 hours) */
  sessionTtlMs?: number;
  /** Optional clock override for deterministic testing */
  now?: () => number;
  /** Optional callback fired whenever the pairing state updates or rotates */
  onPairingUpdated?: (
    snapshot: AuthSnapshot,
    reason: PairingUpdateReason
  ) => void;
  /** Optional callback fired whenever existing sessions are terminated */
  onSessionsInvalidated?: () => void;
}

export interface SessionRecord {
  id: string;
  method: 'qr_otp' | 'open';
  clientIp: string;
  createdAtMs: number;
  expiresAtMs: number;
}

export type VerifyOtpResult =
  | {
      ok: true;
      sessionToken: string;
      sessionId: string;
    }
  | {
      ok: false;
      reason:
        | 'locked'
        | 'qr_required'
        | 'pair_locked'
        | 'expired'
        | 'rotated_after_failures'
        | 'invalid';
      retryAfterSeconds?: number;
      remainingAttempts?: number;
    };

export type ConsumeQrResult =
  | {
      ok: true;
      authDisabled: boolean;
      challengeToken: string | null;
    }
  | {
      ok: false;
      reason: 'already_used' | 'expired' | 'invalid';
    }
  | {
      ok: false;
      reason: 'locked';
      retryAfterSeconds: number;
    };

export interface AuthSnapshot {
  enabled: boolean;
  pairingStatus: PairingStatus;
  otp: string | null;
  otpCreatedAtMs: number;
  otpExpiresAtMs: number;
  otpRemainingSeconds: number;
  qrToken: string;
  qrUsed: boolean;
  qrConnected: boolean;
  qrUsedAtMs: number | null;
  activeSessions: number;
}

interface IpAttemptState {
  failures: number;
  lockoutCount: number;
  lockedUntilMs: number;
  lastAttemptMs: number;
}

const DEFAULT_OTP_TTL_MS = 5 * 60 * 1000;
const DEFAULT_MAX_ATTEMPTS_PER_IP = 5;
const DEFAULT_IP_LOCKOUT_MS = 60 * 1000;
const DEFAULT_MAX_TOTAL_OTP_FAILURES = 10;
const DEFAULT_SESSION_TTL_MS = 12 * 60 * 60 * 1000;
const MAX_LOCKOUT_MS = 15 * 60 * 1000;
const MAX_TRACKED_CONSUMED_QR = 500;
const MAX_TRACKED_IPS = 2000;

export function generateOtpCode(digits = 6): string {
  const max = 10 ** digits;
  return String(crypto.randomInt(0, max)).padStart(digits, '0');
}

export function generateQrToken(): string {
  return crypto.randomBytes(24).toString('base64url');
}

function sha256Hex(value: string): string {
  return crypto.createHash('sha256').update(value).digest('hex');
}

function constantTimeEqual(a: string, b: string): boolean {
  const digestA = crypto.createHash('sha256').update(a).digest();
  const digestB = crypto.createHash('sha256').update(b).digest();
  return crypto.timingSafeEqual(digestA, digestB);
}

export function normalizeClientIp(remoteAddress: string | undefined): string {
  if (!remoteAddress) return 'unknown';
  if (remoteAddress.startsWith('::ffff:')) {
    return remoteAddress.slice(7);
  }
  return remoteAddress;
}

export class AuthManager {
  private readonly enabled: boolean;
  private readonly otpTtlMs: number;
  private readonly maxOtpAttemptsPerIp: number;
  private readonly ipLockoutMs: number;
  private readonly maxTotalOtpFailures: number;
  private readonly sessionTtlMs: number;
  private readonly now: () => number;
  private readonly onPairingUpdated?: (
    snapshot: AuthSnapshot,
    reason: PairingUpdateReason
  ) => void;
  private readonly onSessionsInvalidated?: () => void;

  private pairingStatus: PairingStatus = 'active';
  private currentOtp: string | null;
  private otpCreatedAtMs: number;
  private otpExpiresAtMs: number;
  private currentOtpFailures = 0;

  private currentQrToken: string;
  private challengeTokenHash: string | null = null;
  private qrUsedAtMs: number | null = null;
  private readonly consumedQrTokenHashes = new Set<string>();
  private readonly revokedQrTokenHashes = new Set<string>();

  private readonly sessionsByTokenHash = new Map<string, SessionRecord>();
  private readonly otpAttemptsByIp = new Map<string, IpAttemptState>();
  private readonly qrAttemptsByIp = new Map<string, IpAttemptState>();

  constructor(options: AuthManagerOptions) {
    this.enabled = options.initialOtp !== null;
    this.otpTtlMs = Math.max(1000, options.otpTtlMs ?? DEFAULT_OTP_TTL_MS);
    this.maxOtpAttemptsPerIp = Math.max(
      1,
      options.maxOtpAttemptsPerIp ?? DEFAULT_MAX_ATTEMPTS_PER_IP
    );
    this.ipLockoutMs = Math.max(1000, options.ipLockoutMs ?? DEFAULT_IP_LOCKOUT_MS);
    this.maxTotalOtpFailures = Math.max(
      1,
      options.maxTotalOtpFailures ?? DEFAULT_MAX_TOTAL_OTP_FAILURES
    );
    this.sessionTtlMs = Math.max(
      1000,
      options.sessionTtlMs ?? DEFAULT_SESSION_TTL_MS
    );
    this.now = options.now ?? (() => Date.now());
    this.onPairingUpdated = options.onPairingUpdated;
    this.onSessionsInvalidated = options.onSessionsInvalidated;

    const nowMs = this.now();
    this.currentOtp = this.enabled ? options.initialOtp : null;
    this.otpCreatedAtMs = nowMs;
    this.otpExpiresAtMs = nowMs + this.otpTtlMs;
    this.currentQrToken = generateQrToken();
    if (!this.enabled) {
      this.pairingStatus = 'locked';
    }
  }

  public isEnabled(): boolean {
    return this.enabled;
  }

  private buildSnapshot(nowMs: number): AuthSnapshot {
    this.pruneExpiredSessions(nowMs);
    const remainingMs =
      this.enabled && this.pairingStatus !== 'locked'
        ? Math.max(0, this.otpExpiresAtMs - nowMs)
        : 0;

    return {
      enabled: this.enabled,
      pairingStatus: this.pairingStatus,
      otp:
        this.enabled && this.pairingStatus !== 'locked'
          ? this.currentOtp
          : null,
      otpCreatedAtMs: this.otpCreatedAtMs,
      otpExpiresAtMs: this.otpExpiresAtMs,
      otpRemainingSeconds: Math.ceil(remainingMs / 1000),
      qrToken: this.currentQrToken,
      qrUsed: this.pairingStatus !== 'active',
      qrConnected: this.pairingStatus === 'locked',
      qrUsedAtMs: this.qrUsedAtMs,
      activeSessions: this.sessionsByTokenHash.size,
    };
  }

  private rotatePairingInternal(
    reason: PairingUpdateReason,
    nowMs: number
  ): AuthSnapshot {
    if (!this.enabled) {
      return this.buildSnapshot(nowMs);
    }

    // Mỗi lần mở cặp/phiên mới thì tắt hẳn toàn bộ phiên cũ
    if (this.sessionsByTokenHash.size > 0) {
      this.sessionsByTokenHash.clear();
    }
    this.onSessionsInvalidated?.();

    const prevHash = sha256Hex(this.currentQrToken);
    if (this.pairingStatus !== 'active') {
      this.trackBoundedHash(this.consumedQrTokenHashes, prevHash);
    } else {
      this.trackBoundedHash(this.revokedQrTokenHashes, prevHash);
    }

    this.currentQrToken = generateQrToken();
    this.currentOtp = generateOtpCode(6);
    this.pairingStatus = 'active';
    this.challengeTokenHash = null;
    this.qrUsedAtMs = null;
    this.otpCreatedAtMs = nowMs;
    this.otpExpiresAtMs = nowMs + this.otpTtlMs;
    this.currentOtpFailures = 0;

    const snap = this.buildSnapshot(nowMs);
    this.onPairingUpdated?.(snap, reason);
    return snap;
  }

  public rotatePairingPair(
    reason: PairingUpdateReason = 'manual'
  ): AuthSnapshot {
    return this.rotatePairingInternal(reason, this.now());
  }

  private recordFailureForIp(
    map: Map<string, IpAttemptState>,
    ip: string,
    maxAttempts: number,
    nowMs: number
  ): { locked: boolean; retryAfterSeconds: number; remainingAttempts: number } {
    if (map.size >= MAX_TRACKED_IPS && !map.has(ip)) {
      const oldestKey = map.keys().next().value;
      if (oldestKey !== undefined) map.delete(oldestKey);
    }

    const entry = map.get(ip) ?? {
      failures: 0,
      lockoutCount: 0,
      lockedUntilMs: 0,
      lastAttemptMs: nowMs,
    };

    if (
      nowMs - entry.lastAttemptMs > MAX_LOCKOUT_MS &&
      entry.lockedUntilMs <= nowMs
    ) {
      entry.failures = 0;
      entry.lockoutCount = 0;
    }

    entry.failures += 1;
    entry.lastAttemptMs = nowMs;

    if (entry.failures >= maxAttempts) {
      entry.lockoutCount += 1;
      const multiplier = Math.min(8, 2 ** (entry.lockoutCount - 1));
      const duration = Math.min(MAX_LOCKOUT_MS, this.ipLockoutMs * multiplier);
      entry.lockedUntilMs = nowMs + duration;
      entry.failures = 0;
      map.set(ip, entry);
      return {
        locked: true,
        retryAfterSeconds: Math.max(1, Math.ceil(duration / 1000)),
        remainingAttempts: 0,
      };
    }

    map.set(ip, entry);
    return {
      locked: false,
      retryAfterSeconds: 0,
      remainingAttempts: Math.max(0, maxAttempts - entry.failures),
    };
  }

  private getLockedSeconds(
    map: Map<string, IpAttemptState>,
    ip: string,
    nowMs: number
  ): number {
    const entry = map.get(ip);
    if (!entry || entry.lockedUntilMs <= nowMs) return 0;
    return Math.max(1, Math.ceil((entry.lockedUntilMs - nowMs) / 1000));
  }

  private createSession(
    method: 'qr_otp' | 'open',
    clientIp: string,
    nowMs: number
  ): { sessionToken: string; sessionId: string } {
    const sessionToken = crypto.randomBytes(32).toString('hex');
    const sessionId = crypto.randomBytes(8).toString('hex');
    const tokenHash = sha256Hex(sessionToken);

    this.pruneExpiredSessions(nowMs);
    this.sessionsByTokenHash.set(tokenHash, {
      id: sessionId,
      method,
      clientIp,
      createdAtMs: nowMs,
      expiresAtMs: nowMs + this.sessionTtlMs,
    });

    return { sessionToken, sessionId };
  }

  public isQrTokenAlreadyUsed(token: string): boolean {
    if (!this.enabled) return false;
    const tokenHash = sha256Hex(token);
    if (constantTimeEqual(token, this.currentQrToken)) {
      return this.pairingStatus !== 'active';
    }
    return this.consumedQrTokenHashes.has(tokenHash);
  }

  public hasActiveQrChallenge(rawChallengeToken: string | undefined): boolean {
    if (!this.enabled) return false;
    if (this.pairingStatus !== 'qr_claimed' || !this.challengeTokenHash) {
      return false;
    }
    if (!rawChallengeToken) return false;
    const nowMs = this.now();
    if (nowMs >= this.otpExpiresAtMs) {
      this.rotatePairingInternal('expired', nowMs);
      return false;
    }
    return constantTimeEqual(
      sha256Hex(rawChallengeToken),
      this.challengeTokenHash
    );
  }

  /**
   * Bước 1 của xác thực 2 lớp: Quét QR để chiếm quyền thử OTP cho đúng cặp (QR + OTP) hiện tại.
   * Không cấp phiên đăng nhập tại bước này; đồng thời khóa QR để không thiết bị khác nào quét lại được.
   */
  public consumeQrToken(
    token: string,
    remoteAddress?: string
  ): ConsumeQrResult {
    const nowMs = this.now();
    const ip = normalizeClientIp(remoteAddress);

    if (!this.enabled) {
      return {
        ok: true,
        authDisabled: true,
        challengeToken: null,
      };
    }

    const lockedSec = this.getLockedSeconds(this.qrAttemptsByIp, ip, nowMs);
    if (lockedSec > 0) {
      return { ok: false, reason: 'locked', retryAfterSeconds: lockedSec };
    }

    const tokenHash = sha256Hex(token);
    if (constantTimeEqual(token, this.currentQrToken)) {
      if (this.pairingStatus !== 'active') {
        return { ok: false, reason: 'already_used' };
      }

      if (nowMs >= this.otpExpiresAtMs) {
        this.rotatePairingInternal('expired', nowMs);
        return { ok: false, reason: 'expired' };
      }

      const challengeToken = crypto.randomBytes(32).toString('hex');
      this.challengeTokenHash = sha256Hex(challengeToken);
      this.pairingStatus = 'qr_claimed';
      this.qrUsedAtMs = nowMs;
      this.trackBoundedHash(this.consumedQrTokenHashes, tokenHash);
      this.qrAttemptsByIp.delete(ip);

      const snap = this.buildSnapshot(nowMs);
      this.onPairingUpdated?.(snap, 'qr_claimed');
      return {
        ok: true,
        authDisabled: false,
        challengeToken,
      };
    }

    if (this.consumedQrTokenHashes.has(tokenHash)) {
      return { ok: false, reason: 'already_used' };
    }

    if (this.revokedQrTokenHashes.has(tokenHash)) {
      return { ok: false, reason: 'invalid' };
    }

    const ipStatus = this.recordFailureForIp(
      this.qrAttemptsByIp,
      ip,
      this.maxOtpAttemptsPerIp * 2,
      nowMs
    );
    if (ipStatus.locked) {
      return {
        ok: false,
        reason: 'locked',
        retryAfterSeconds: ipStatus.retryAfterSeconds,
      };
    }

    return { ok: false, reason: 'invalid' };
  }

  /**
   * Bước 2 của xác thực 2 lớp: Xác thực OTP phải khớp cả OTP lẫn challenge cookie của QR vừa quét.
   * Thành công sẽ cấp session và khóa vĩnh viễn cả cặp (QR + OTP).
   */
  public verifyOtp(
    submittedOtp: string,
    rawChallengeToken: string | undefined,
    remoteAddress?: string
  ): VerifyOtpResult {
    const nowMs = this.now();
    const ip = normalizeClientIp(remoteAddress);

    if (!this.enabled) {
      const { sessionToken, sessionId } = this.createSession('open', ip, nowMs);
      return { ok: true, sessionToken, sessionId };
    }

    const lockedSec = this.getLockedSeconds(this.otpAttemptsByIp, ip, nowMs);
    if (lockedSec > 0) {
      return { ok: false, reason: 'locked', retryAfterSeconds: lockedSec };
    }

    if (this.pairingStatus === 'locked') {
      return { ok: false, reason: 'pair_locked' };
    }

    if (nowMs >= this.otpExpiresAtMs) {
      this.rotatePairingInternal('expired', nowMs);
      return { ok: false, reason: 'expired' };
    }

    if (
      this.pairingStatus !== 'qr_claimed' ||
      !this.challengeTokenHash ||
      !rawChallengeToken ||
      !constantTimeEqual(sha256Hex(rawChallengeToken), this.challengeTokenHash)
    ) {
      return { ok: false, reason: 'qr_required' };
    }

    const normalizedInput = submittedOtp.trim();
    const matches =
      this.currentOtp !== null &&
      normalizedInput.length > 0 &&
      constantTimeEqual(normalizedInput, this.currentOtp);

    if (!matches) {
      this.currentOtpFailures += 1;
      const ipStatus = this.recordFailureForIp(
        this.otpAttemptsByIp,
        ip,
        this.maxOtpAttemptsPerIp,
        nowMs
      );

      if (this.currentOtpFailures >= this.maxTotalOtpFailures) {
        this.rotatePairingInternal('too_many_failures', nowMs);
        if (ipStatus.locked) {
          return {
            ok: false,
            reason: 'locked',
            retryAfterSeconds: ipStatus.retryAfterSeconds,
          };
        }
        return { ok: false, reason: 'rotated_after_failures' };
      }

      if (ipStatus.locked) {
        return {
          ok: false,
          reason: 'locked',
          retryAfterSeconds: ipStatus.retryAfterSeconds,
        };
      }

      return {
        ok: false,
        reason: 'invalid',
        remainingAttempts: ipStatus.remainingAttempts,
      };
    }

    // Xác thực 2 lớp thành công: tắt hẳn toàn bộ phiên cũ, cấp phiên mới và khóa cặp (QR + OTP)
    this.otpAttemptsByIp.delete(ip);
    this.sessionsByTokenHash.clear();
    this.onSessionsInvalidated?.();

    this.pairingStatus = 'locked';
    this.currentOtp = null;
    this.challengeTokenHash = null;
    this.currentOtpFailures = 0;

    const { sessionToken, sessionId } = this.createSession('qr_otp', ip, nowMs);
    const snap = this.buildSnapshot(nowMs);
    this.onPairingUpdated?.(snap, 'connected');

    return {
      ok: true,
      sessionToken,
      sessionId,
    };
  }

  private trackBoundedHash(set: Set<string>, hash: string): void {
    if (set.size >= MAX_TRACKED_CONSUMED_QR && !set.has(hash)) {
      const oldest = set.values().next().value;
      if (oldest !== undefined) set.delete(oldest);
    }
    set.add(hash);
  }

  public verifySessionToken(rawToken: string | undefined): SessionRecord | null {
    if (!this.enabled) {
      return {
        id: 'open',
        method: 'open',
        clientIp: 'any',
        createdAtMs: 0,
        expiresAtMs: Number.MAX_SAFE_INTEGER,
      };
    }
    if (!rawToken) return null;
    const nowMs = this.now();
    const tokenHash = sha256Hex(rawToken);
    const record = this.sessionsByTokenHash.get(tokenHash);
    if (!record) return null;
    if (record.expiresAtMs <= nowMs) {
      this.sessionsByTokenHash.delete(tokenHash);
      return null;
    }
    return record;
  }

  public revokeAllSessions(): number {
    const count = this.sessionsByTokenHash.size;
    this.sessionsByTokenHash.clear();
    return count;
  }

  private pruneExpiredSessions(nowMs: number): void {
    for (const [hash, rec] of this.sessionsByTokenHash) {
      if (rec.expiresAtMs <= nowMs) {
        this.sessionsByTokenHash.delete(hash);
      }
    }
  }

  public getSnapshot(): AuthSnapshot {
    const nowMs = this.now();
    if (
      this.enabled &&
      this.pairingStatus !== 'locked' &&
      nowMs >= this.otpExpiresAtMs
    ) {
      return this.rotatePairingInternal('expired', nowMs);
    }
    return this.buildSnapshot(nowMs);
  }
}
