use crate::settings::{read_json, write_json};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand::{rngs::OsRng, Rng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use subtle::ConstantTimeEq;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PairingStatus {
    Active,
    QrClaimed,
    Locked,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthSnapshot {
    pub enabled: bool,
    pub pairing_status: PairingStatus,
    pub otp: Option<String>,
    pub otp_created_at_ms: u64,
    pub otp_expires_at_ms: u64,
    pub otp_remaining_seconds: u64,
    pub qr_token: String,
    pub qr_used: bool,
    pub qr_connected: bool,
    pub qr_used_at_ms: Option<u64>,
    pub active_sessions: usize,
}

#[derive(Debug, Clone)]
pub struct SessionRecord {
    pub id: String,
    pub client_ip: String,
    pub created_at_ms: u64,
    pub expires_at_ms: u64,
}

#[derive(Debug, Clone)]
pub enum VerifyOtpOutcome {
    Success {
        session_token: String,
        session_id: String,
    },
    Locked {
        retry_after_seconds: u64,
    },
    QrRequired,
    /// OTP gửi từ IP mạng khác với thiết bị đã quét QR.
    NetworkMismatch,
    PairLocked,
    Expired,
    RotatedAfterFailures,
    Invalid {
        remaining_attempts: u32,
    },
}

#[derive(Debug, Clone)]
pub enum ConsumeQrOutcome {
    Success {
        auth_disabled: bool,
        challenge_token: Option<String>,
    },
    AlreadyUsed,
    Expired,
    Invalid,
    Locked {
        retry_after_seconds: u64,
    },
}

#[derive(Debug, Clone)]
pub struct AuthConfig {
    pub initial_otp: Option<String>,
    pub otp_ttl_ms: u64,
    pub max_otp_attempts_per_ip: u32,
    pub ip_lockout_ms: u64,
    pub max_total_otp_failures: u32,
    pub session_ttl_ms: u64,
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            initial_otp: Some(generate_otp_code(6)),
            otp_ttl_ms: 5 * 60 * 1000,
            max_otp_attempts_per_ip: 5,
            ip_lockout_ms: 60 * 1000,
            max_total_otp_failures: 10,
            session_ttl_ms: 12 * 60 * 60 * 1000,
        }
    }
}

#[derive(Debug, Clone, Default)]
struct IpAttemptState {
    failures: u32,
    lockout_count: u32,
    locked_until_ms: u64,
    last_attempt_ms: u64,
}

const MAX_LOCKOUT_MS: u64 = 15 * 60 * 1000;
/// Cửa sổ thời gian tối đa từ lúc quét QR đến lúc nhập OTP (giới hạn thêm bởi TTL của OTP).
const MAX_CHALLENGE_WINDOW_MS: u64 = 3 * 60 * 1000;
/// Thiết bị đã quét QR mà im lặng quá mức này thì coi như rớt kết nối, máy tính tự tạo mã QR mới.
/// Trang nhập OTP gọi `/api/session` mỗi 2 giây nên vẫn chịu được vài lần gọi lỗi.
const CHALLENGE_SILENCE_LIMIT_MS: u64 = 10 * 1000;
const MAX_TRACKED_CONSUMED_QR: usize = 500;
const MAX_TRACKED_IPS: usize = 2000;

pub fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn generate_otp_code(digits: u32) -> String {
    let max = 10u32.pow(digits);
    let val = OsRng.gen_range(0..max);
    format!("{:0width$}", val, width = digits as usize)
}

pub fn generate_qr_token() -> String {
    let mut bytes = [0u8; 24];
    OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn random_hex(byte_len: usize) -> String {
    let mut buf = vec![0u8; byte_len];
    OsRng.fill_bytes(&mut buf);
    buf.iter().map(|b| format!("{:02x}", b)).collect()
}

fn sha256_bytes(value: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(value.as_bytes());
    hasher.finalize().into()
}

fn sha256_hex(value: &str) -> String {
    sha256_bytes(value)
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect()
}

fn constant_time_equal(a: &str, b: &str) -> bool {
    let da = sha256_bytes(a);
    let db = sha256_bytes(b);
    da.ct_eq(&db).into()
}

/// Thời gian một thiết bị được nhớ, tính từ lúc nhập OTP. Cookie `pb_trusted` dùng cùng thời hạn.
pub const TRUSTED_DEVICE_TTL_MS: u64 = 90 * 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrustedDevice {
    pub device_id: String,
    pub token_hash: String,
    pub label: String,
    pub created_at_ms: u64,
    pub last_seen_ms: u64,
}

/// Danh sách thiết bị được nhớ, chỉ lưu mã băm của token chứ không lưu token.
#[derive(Default)]
pub struct TrustedDeviceStore {
    path: Option<PathBuf>,
    devices: Vec<TrustedDevice>,
    /// Thiết bị vừa bị ngắt kết nối: phải quét lại QR (không cần OTP) mới được vào tiếp.
    suspended: HashSet<String>,
}

impl TrustedDeviceStore {
    /// `config_dir` là `None` thì chỉ giữ trong bộ nhớ.
    pub fn load(config_dir: Option<&Path>) -> Self {
        let path = config_dir.map(|d| d.join("trusted_devices.json"));
        let devices = path.as_deref().and_then(read_json).unwrap_or_default();
        Self {
            path,
            devices,
            suspended: HashSet::new(),
        }
    }

    fn save(&self) {
        if let Some(path) = &self.path {
            write_json(path, &self.devices);
        }
    }

    fn find(&self, raw_token: Option<&str>, now_ms: u64) -> Option<&TrustedDevice> {
        let hash = sha256_hex(raw_token?);
        self.devices
            .iter()
            .find(|d| constant_time_equal(&d.token_hash, &hash) && is_trust_current(d, now_ms))
    }

    /// Nhớ thiết bị vừa nhập đúng OTP và trả token để đặt vào cookie. Thiết bị đã có trong danh sách
    /// thì chỉ đổi token, không tạo thêm dòng mới.
    pub fn remember(&mut self, previous_token: Option<&str>, label: &str, now_ms: u64) -> String {
        let device_id = self
            .find(previous_token, now_ms)
            .map_or_else(|| random_hex(8), |d| d.device_id.clone());
        self.devices
            .retain(|d| d.device_id != device_id && is_trust_current(d, now_ms));
        self.suspended.remove(&device_id);
        let token = random_hex(32);
        self.devices.push(TrustedDevice {
            device_id,
            token_hash: sha256_hex(&token),
            label: label.to_string(),
            created_at_ms: now_ms,
            last_seen_ms: now_ms,
        });
        self.save();
        token
    }

    /// Mã thiết bị nếu token còn hiệu lực và thiết bị không bị ngắt kết nối.
    pub fn verify(&self, raw_token: Option<&str>, now_ms: u64) -> Option<String> {
        self.find(raw_token, now_ms)
            .filter(|d| !self.suspended.contains(&d.device_id))
            .map(|d| d.device_id.clone())
    }

    /// Thiết bị đã nhớ vừa quét một mã QR hợp lệ: cho vào lại dù trước đó bị ngắt kết nối.
    pub fn resume_after_scan(&mut self, raw_token: Option<&str>, now_ms: u64) -> bool {
        let Some(id) = self.find(raw_token, now_ms).map(|d| d.device_id.clone()) else {
            return false;
        };
        self.suspended.remove(&id);
        true
    }

    fn is_active(&self, device_id: &str, now_ms: u64) -> bool {
        !self.suspended.contains(device_id)
            && self
                .devices
                .iter()
                .any(|d| d.device_id == device_id && is_trust_current(d, now_ms))
    }

    pub fn touch(&mut self, device_id: &str, now_ms: u64) {
        if let Some(d) = self.devices.iter_mut().find(|d| d.device_id == device_id) {
            d.last_seen_ms = now_ms;
            self.save();
        }
    }

    pub fn suspend_all(&mut self) {
        self.suspended = self.devices.iter().map(|d| d.device_id.clone()).collect();
    }

    pub fn forget(&mut self, device_id: &str) -> bool {
        let before = self.devices.len();
        self.devices.retain(|d| d.device_id != device_id);
        let removed = self.devices.len() != before;
        if removed {
            self.save();
        }
        removed
    }

    pub fn forget_all(&mut self) {
        self.devices.clear();
        self.suspended.clear();
        self.save();
    }

    pub fn list(&self, now_ms: u64) -> Vec<TrustedDevice> {
        self.devices
            .iter()
            .filter(|d| is_trust_current(d, now_ms))
            .cloned()
            .collect()
    }
}

fn is_trust_current(device: &TrustedDevice, now_ms: u64) -> bool {
    now_ms < device.created_at_ms.saturating_add(TRUSTED_DEVICE_TTL_MS)
}

/// Nhãn dễ nhận ra của thiết bị, ví dụ `iPhone · Safari`. Safari trên iPad tự nhận là máy Mac nên
/// thiết bị phải báo thêm `is_tablet`.
pub fn device_label(user_agent: &str, is_tablet: bool) -> String {
    let has = |needle: &str| user_agent.contains(needle);
    let device = if has("iPhone") {
        "iPhone"
    } else if has("iPad") || (is_tablet && has("Macintosh")) {
        "iPad"
    } else if has("Android") {
        "Android"
    } else if has("Windows") {
        "Windows"
    } else if has("Macintosh") {
        "Mac"
    } else {
        "Web"
    };
    // Mọi trình duyệt đều nhận mình là Safari hoặc Chrome, nên phải xét tên riêng trước
    let browser = if has("EdgA/") || has("EdgiOS/") || has("Edg/") {
        "Edge"
    } else if has("SamsungBrowser/") {
        "Samsung Internet"
    } else if has("FxiOS/") || has("Firefox/") {
        "Firefox"
    } else if has("CriOS/") || has("Chrome/") {
        "Chrome"
    } else if has("Safari/") {
        "Safari"
    } else {
        return device.to_string();
    };
    format!("{device} · {browser}")
}

/// Cách một thiết bị đã được cho vào. Giữ kèm kết nối WebSocket để biết khi nào phải ngắt nó.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceCredential {
    /// Mã băm của phiên tạm sau khi nhập OTP.
    Session(String),
    /// Mã thiết bị trong danh sách được nhớ.
    Trusted(String),
}

pub struct BoundedHashSet {
    order: VecDeque<String>,
}

impl BoundedHashSet {
    fn new() -> Self {
        Self {
            order: VecDeque::new(),
        }
    }

    fn contains(&self, val: &str) -> bool {
        self.order.iter().any(|item| item == val)
    }

    fn insert(&mut self, val: String) {
        if self.contains(&val) {
            return;
        }
        if self.order.len() >= MAX_TRACKED_CONSUMED_QR {
            self.order.pop_front();
        }
        self.order.push_back(val);
    }
}

pub struct AuthManager {
    enabled: bool,
    otp_ttl_ms: u64,
    max_otp_attempts_per_ip: u32,
    ip_lockout_ms: u64,
    max_total_otp_failures: u32,
    session_ttl_ms: u64,

    pairing_status: PairingStatus,
    current_otp: Option<String>,
    otp_created_at_ms: u64,
    otp_expires_at_ms: u64,
    current_otp_failures: u32,

    current_qr_token: String,
    challenge_token_hash: Option<String>,
    /// IP mạng của thiết bị đã quét QR — OTP chỉ hợp lệ khi gửi từ đúng IP này.
    challenge_client_ip: Option<String>,
    /// Mốc thời gian cấp challenge — OTP chỉ hợp lệ trong cửa sổ thời gian ngắn sau khi quét.
    challenge_issued_at_ms: u64,
    /// Lần cuối thiết bị đã quét QR còn liên lạc với máy tính trong lúc chờ nhập OTP.
    challenge_last_seen_ms: u64,
    qr_used_at_ms: Option<u64>,
    consumed_qr_hashes: BoundedHashSet,
    revoked_qr_hashes: BoundedHashSet,

    sessions_by_hash: HashMap<String, SessionRecord>,
    otp_attempts_by_ip: HashMap<String, IpAttemptState>,
    qr_attempts_by_ip: HashMap<String, IpAttemptState>,

    pub trusted: TrustedDeviceStore,
}

impl AuthManager {
    pub fn new(config: AuthConfig, now_ms: u64) -> Self {
        let enabled = config.initial_otp.is_some();
        let otp_ttl_ms = config.otp_ttl_ms.max(1000);
        Self {
            enabled,
            otp_ttl_ms,
            max_otp_attempts_per_ip: config.max_otp_attempts_per_ip.max(1),
            ip_lockout_ms: config.ip_lockout_ms.max(1000),
            max_total_otp_failures: config.max_total_otp_failures.max(1),
            session_ttl_ms: config.session_ttl_ms.max(1000),
            pairing_status: if enabled {
                PairingStatus::Active
            } else {
                PairingStatus::Locked
            },
            current_otp: config.initial_otp,
            otp_created_at_ms: now_ms,
            otp_expires_at_ms: now_ms + otp_ttl_ms,
            current_otp_failures: 0,
            current_qr_token: generate_qr_token(),
            challenge_token_hash: None,
            challenge_client_ip: None,
            challenge_issued_at_ms: 0,
            challenge_last_seen_ms: 0,
            qr_used_at_ms: None,
            consumed_qr_hashes: BoundedHashSet::new(),
            revoked_qr_hashes: BoundedHashSet::new(),
            sessions_by_hash: HashMap::new(),
            otp_attempts_by_ip: HashMap::new(),
            qr_attempts_by_ip: HashMap::new(),
            trusted: TrustedDeviceStore::default(),
        }
    }

    pub fn with_trusted_devices(mut self, store: TrustedDeviceStore) -> Self {
        self.trusted = store;
        self
    }

    /// Kiểm tra cookie của thiết bị. Thiết bị được nhớ không bị ràng buộc theo IP vì phải dùng lại
    /// được sau nhiều ngày, khi router đã cấp cho nó địa chỉ khác.
    pub fn authorize(
        &mut self,
        session_token: Option<&str>,
        trusted_token: Option<&str>,
        client_ip: &str,
        now_ms: u64,
    ) -> Option<DeviceCredential> {
        if let Some(device_id) = self.trusted.verify(trusted_token, now_ms) {
            return Some(DeviceCredential::Trusted(device_id));
        }
        self.verify_session_token(session_token, client_ip, now_ms)
            .then(|| DeviceCredential::Session(sha256_hex(session_token.unwrap_or_default())))
    }

    pub fn is_credential_active(&self, credential: &DeviceCredential, now_ms: u64) -> bool {
        match credential {
            DeviceCredential::Session(hash) => self.sessions_by_hash.contains_key(hash),
            DeviceCredential::Trusted(id) => self.trusted.is_active(id, now_ms),
        }
    }

    /// Thiết bị đã nhớ quét mã QR đang hiện: cho vào ngay, bỏ qua OTP, và đổi sang mã QR mới vì mỗi
    /// mã chỉ dùng một lần.
    pub fn accept_trusted_scan(
        &mut self,
        qr_token: &str,
        trusted_token: Option<&str>,
        now_ms: u64,
    ) -> bool {
        let qr_ok = self.enabled
            && self.pairing_status == PairingStatus::Active
            && now_ms < self.otp_expires_at_ms
            && constant_time_equal(qr_token, &self.current_qr_token);
        if !qr_ok || !self.trusted.resume_after_scan(trusted_token, now_ms) {
            return false;
        }
        self.rotate_pairing_pair(now_ms);
        self.consumed_qr_hashes.insert(sha256_hex(qr_token));
        true
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn prune_expired_sessions(&mut self, now_ms: u64) {
        self.sessions_by_hash
            .retain(|_, rec| rec.expires_at_ms > now_ms);
    }

    fn build_snapshot(&mut self, now_ms: u64) -> AuthSnapshot {
        self.prune_expired_sessions(now_ms);
        let effective_expires_at_ms = self.effective_otp_expires_at_ms();
        let remaining_ms = if self.enabled && self.pairing_status != PairingStatus::Locked {
            effective_expires_at_ms.saturating_sub(now_ms)
        } else {
            0
        };
        let otp_remaining_seconds = remaining_ms.div_ceil(1000);

        AuthSnapshot {
            enabled: self.enabled,
            pairing_status: self.pairing_status,
            otp: if self.enabled && self.pairing_status != PairingStatus::Locked {
                self.current_otp.clone()
            } else {
                None
            },
            otp_created_at_ms: self.otp_created_at_ms,
            otp_expires_at_ms: effective_expires_at_ms,
            otp_remaining_seconds,
            qr_token: self.current_qr_token.clone(),
            qr_used: self.pairing_status != PairingStatus::Active,
            qr_connected: self.pairing_status == PairingStatus::Locked,
            qr_used_at_ms: self.qr_used_at_ms,
            active_sessions: self.sessions_by_hash.len(),
        }
    }

    /// Xoay sang cặp (QR + OTP) mới và tắt hẳn toàn bộ phiên cũ.
    pub fn rotate_pairing_pair(&mut self, now_ms: u64) -> AuthSnapshot {
        if !self.enabled {
            return self.build_snapshot(now_ms);
        }

        self.sessions_by_hash.clear();

        let prev_hash = sha256_hex(&self.current_qr_token);
        if self.pairing_status != PairingStatus::Active {
            self.consumed_qr_hashes.insert(prev_hash);
        } else {
            self.revoked_qr_hashes.insert(prev_hash);
        }

        self.current_qr_token = generate_qr_token();
        self.current_otp = Some(generate_otp_code(6));
        self.pairing_status = PairingStatus::Active;
        self.challenge_token_hash = None;
        self.challenge_client_ip = None;
        self.challenge_issued_at_ms = 0;
        self.qr_used_at_ms = None;
        self.otp_created_at_ms = now_ms;
        self.otp_expires_at_ms = now_ms + self.otp_ttl_ms;
        self.current_otp_failures = 0;

        self.build_snapshot(now_ms)
    }

    pub fn get_snapshot(&mut self, now_ms: u64) -> (AuthSnapshot, bool) {
        let challenge_expired = self.pairing_status == PairingStatus::QrClaimed
            && (self.is_challenge_window_expired(now_ms)
                || now_ms.saturating_sub(self.challenge_last_seen_ms)
                    >= CHALLENGE_SILENCE_LIMIT_MS);
        if self.enabled
            && self.pairing_status != PairingStatus::Locked
            && (now_ms >= self.otp_expires_at_ms || challenge_expired)
        {
            return (self.rotate_pairing_pair(now_ms), true);
        }
        (self.build_snapshot(now_ms), false)
    }

    fn get_locked_seconds(
        map: &HashMap<String, IpAttemptState>,
        ip: &str,
        now_ms: u64,
    ) -> u64 {
        let Some(entry) = map.get(ip) else {
            return 0;
        };
        if entry.locked_until_ms <= now_ms {
            return 0;
        }
        (entry.locked_until_ms - now_ms).div_ceil(1000).max(1)
    }

    fn record_failure_for_ip(
        map: &mut HashMap<String, IpAttemptState>,
        ip: &str,
        max_attempts: u32,
        base_lockout_ms: u64,
        now_ms: u64,
    ) -> (bool, u64, u32) {
        if map.len() >= MAX_TRACKED_IPS && !map.contains_key(ip) {
            if let Some(first_key) = map.keys().next().cloned() {
                map.remove(&first_key);
            }
        }

        let mut entry = map.get(ip).cloned().unwrap_or_default();
        if now_ms.saturating_sub(entry.last_attempt_ms) > MAX_LOCKOUT_MS
            && entry.locked_until_ms <= now_ms
        {
            entry.failures = 0;
            entry.lockout_count = 0;
        }

        entry.failures += 1;
        entry.last_attempt_ms = now_ms;

        if entry.failures >= max_attempts {
            entry.lockout_count += 1;
            let shift = entry.lockout_count.saturating_sub(1).min(3);
            let multiplier = 1u64 << shift;
            let duration = (base_lockout_ms.saturating_mul(multiplier)).min(MAX_LOCKOUT_MS);
            entry.locked_until_ms = now_ms + duration;
            entry.failures = 0;
            map.insert(ip.to_string(), entry);
            return (true, duration.div_ceil(1000).max(1), 0);
        }

        let remaining = max_attempts.saturating_sub(entry.failures);
        map.insert(ip.to_string(), entry);
        (false, 0, remaining)
    }

    fn create_session(&mut self, client_ip: &str, now_ms: u64) -> (String, String) {
        let session_token = random_hex(32);
        let session_id = random_hex(8);
        let token_hash = sha256_hex(&session_token);

        self.prune_expired_sessions(now_ms);
        self.sessions_by_hash.insert(
            token_hash,
            SessionRecord {
                id: session_id.clone(),
                client_ip: client_ip.to_string(),
                created_at_ms: now_ms,
                expires_at_ms: now_ms + self.session_ttl_ms,
            },
        );
        (session_token, session_id)
    }

    pub fn is_qr_token_already_used(&self, token: &str) -> bool {
        if !self.enabled {
            return false;
        }
        if constant_time_equal(token, &self.current_qr_token) {
            return self.pairing_status != PairingStatus::Active;
        }
        self.consumed_qr_hashes.contains(&sha256_hex(token))
    }

    fn challenge_window_ms(&self) -> u64 {
        self.otp_ttl_ms.min(MAX_CHALLENGE_WINDOW_MS)
    }

    fn effective_otp_expires_at_ms(&self) -> u64 {
        if self.pairing_status == PairingStatus::QrClaimed && self.challenge_issued_at_ms > 0 {
            self.otp_expires_at_ms.min(
                self.challenge_issued_at_ms
                    .saturating_add(self.challenge_window_ms()),
            )
        } else {
            self.otp_expires_at_ms
        }
    }

    fn is_challenge_window_expired(&self, now_ms: u64) -> bool {
        now_ms >= self.otp_expires_at_ms
            || now_ms.saturating_sub(self.challenge_issued_at_ms) >= self.challenge_window_ms()
    }

    fn challenge_ip_matches(&self, client_ip: &str) -> bool {
        self.challenge_client_ip
            .as_deref()
            .map(|ip| constant_time_equal(ip, client_ip))
            .unwrap_or(false)
    }

    pub fn has_active_qr_challenge(
        &mut self,
        raw_challenge: Option<&str>,
        client_ip: &str,
        now_ms: u64,
    ) -> (bool, bool) {
        let (valid, invalidated, _) =
            self.check_qr_challenge_status(raw_challenge, client_ip, now_ms);
        (valid, invalidated)
    }

    pub fn check_qr_challenge_status(
        &mut self,
        raw_challenge: Option<&str>,
        client_ip: &str,
        now_ms: u64,
    ) -> (bool, bool, bool) {
        if !self.enabled {
            return (false, false, false);
        }
        if self.pairing_status != PairingStatus::QrClaimed {
            return (false, false, false);
        }
        let Some(ref expected_hash) = self.challenge_token_hash else {
            return (false, false, false);
        };
        let Some(raw) = raw_challenge else {
            return (false, false, false);
        };
        let token_ok = constant_time_equal(&sha256_hex(raw), expected_hash);
        if token_ok && self.is_challenge_window_expired(now_ms) {
            self.rotate_pairing_pair(now_ms);
            return (false, true, false);
        }
        if !token_ok {
            return (false, false, false);
        }
        let ip_ok = self.challenge_ip_matches(client_ip);
        if ip_ok {
            self.challenge_last_seen_ms = now_ms;
        }
        (ip_ok, false, !ip_ok)
    }

    /// Bước 1: Quét QR cấp challenge cookie tạm và khóa ngay QR không cho quét lại.
    pub fn consume_qr_token(
        &mut self,
        token: &str,
        client_ip: &str,
        now_ms: u64,
    ) -> (ConsumeQrOutcome, bool) {
        if !self.enabled {
            return (
                ConsumeQrOutcome::Success {
                    auth_disabled: true,
                    challenge_token: None,
                },
                false,
            );
        }

        let locked_sec = Self::get_locked_seconds(&self.qr_attempts_by_ip, client_ip, now_ms);
        if locked_sec > 0 {
            return (
                ConsumeQrOutcome::Locked {
                    retry_after_seconds: locked_sec,
                },
                false,
            );
        }

        let token_hash = sha256_hex(token);
        if constant_time_equal(token, &self.current_qr_token) {
            if self.pairing_status != PairingStatus::Active {
                return (ConsumeQrOutcome::AlreadyUsed, false);
            }
            if now_ms >= self.otp_expires_at_ms {
                self.rotate_pairing_pair(now_ms);
                return (ConsumeQrOutcome::Expired, true);
            }

            let challenge_token = random_hex(32);
            self.challenge_token_hash = Some(sha256_hex(&challenge_token));
            self.challenge_client_ip = Some(client_ip.to_string());
            self.challenge_issued_at_ms = now_ms;
            self.challenge_last_seen_ms = now_ms;
            // Đảm bảo người dùng luôn có đủ cửa sổ nhập OTP kể cả khi quét QR sát lúc sắp hết hạn
            self.otp_expires_at_ms = self
                .otp_expires_at_ms
                .max(now_ms.saturating_add(self.challenge_window_ms()));
            self.pairing_status = PairingStatus::QrClaimed;
            self.qr_used_at_ms = Some(now_ms);
            self.consumed_qr_hashes.insert(token_hash);
            self.qr_attempts_by_ip.remove(client_ip);

            return (
                ConsumeQrOutcome::Success {
                    auth_disabled: false,
                    challenge_token: Some(challenge_token),
                },
                false,
            );
        }

        if self.consumed_qr_hashes.contains(&token_hash) {
            return (ConsumeQrOutcome::AlreadyUsed, false);
        }

        if self.revoked_qr_hashes.contains(&token_hash) {
            return (ConsumeQrOutcome::Invalid, false);
        }

        let (locked, retry_sec, _) = Self::record_failure_for_ip(
            &mut self.qr_attempts_by_ip,
            client_ip,
            self.max_otp_attempts_per_ip * 2,
            self.ip_lockout_ms,
            now_ms,
        );
        if locked {
            return (
                ConsumeQrOutcome::Locked {
                    retry_after_seconds: retry_sec,
                },
                false,
            );
        }

        (ConsumeQrOutcome::Invalid, false)
    }

    /// Ghép nối trực tiếp không qua link `?auth=` (dùng cho Standalone PWA ngoài Màn hình chính
    /// trên iOS/iPadOS vì WebKit tách cookie khỏi Safari). Chỉ mở khi máy tính đang ở trạng thái
    /// `Active` chờ ghép, vẫn khóa chặt bằng OTP 6 số hiển thị trên màn hình máy tính và giới hạn IP.
    pub fn claim_direct_pairing(
        &mut self,
        client_ip: &str,
        now_ms: u64,
    ) -> (ConsumeQrOutcome, bool) {
        if !self.enabled {
            return (
                ConsumeQrOutcome::Success {
                    auth_disabled: true,
                    challenge_token: None,
                },
                false,
            );
        }

        let locked_sec = Self::get_locked_seconds(&self.qr_attempts_by_ip, client_ip, now_ms)
            .max(Self::get_locked_seconds(
                &self.otp_attempts_by_ip,
                client_ip,
                now_ms,
            ));
        if locked_sec > 0 {
            return (
                ConsumeQrOutcome::Locked {
                    retry_after_seconds: locked_sec,
                },
                false,
            );
        }

        if self.pairing_status != PairingStatus::Active {
            return (ConsumeQrOutcome::AlreadyUsed, false);
        }

        let mut rotated = false;
        if now_ms >= self.otp_expires_at_ms {
            self.rotate_pairing_pair(now_ms);
            rotated = true;
        }

        let challenge_token = random_hex(32);
        let token_hash = sha256_hex(&self.current_qr_token);
        self.challenge_token_hash = Some(sha256_hex(&challenge_token));
        self.challenge_client_ip = Some(client_ip.to_string());
        self.challenge_issued_at_ms = now_ms;
        self.challenge_last_seen_ms = now_ms;
        self.otp_expires_at_ms = self
            .otp_expires_at_ms
            .max(now_ms.saturating_add(self.challenge_window_ms()));
        self.pairing_status = PairingStatus::QrClaimed;
        self.qr_used_at_ms = Some(now_ms);
        self.consumed_qr_hashes.insert(token_hash);

        (
            ConsumeQrOutcome::Success {
                auth_disabled: false,
                challenge_token: Some(challenge_token),
            },
            rotated,
        )
    }

    /// Bước 2: Xác thực OTP gắn với QR vừa quét. Trả kèm cờ `sessions_invalidated` để đóng các WS cũ.
    pub fn verify_otp(
        &mut self,
        submitted_otp: &str,
        raw_challenge: Option<&str>,
        client_ip: &str,
        now_ms: u64,
    ) -> (VerifyOtpOutcome, bool) {
        if !self.enabled {
            let (session_token, session_id) = self.create_session(client_ip, now_ms);
            return (
                VerifyOtpOutcome::Success {
                    session_token,
                    session_id,
                },
                false,
            );
        }

        let locked_sec = Self::get_locked_seconds(&self.otp_attempts_by_ip, client_ip, now_ms);
        if locked_sec > 0 {
            return (
                VerifyOtpOutcome::Locked {
                    retry_after_seconds: locked_sec,
                },
                false,
            );
        }

        if self.pairing_status == PairingStatus::Locked {
            return (VerifyOtpOutcome::PairLocked, false);
        }

        if now_ms >= self.otp_expires_at_ms {
            self.rotate_pairing_pair(now_ms);
            return (VerifyOtpOutcome::Expired, true);
        }

        let challenge_ok = match (&self.challenge_token_hash, raw_challenge) {
            (Some(expected), Some(provided)) if self.pairing_status == PairingStatus::QrClaimed => {
                constant_time_equal(&sha256_hex(provided), expected)
            }
            _ => false,
        };
        if !challenge_ok {
            return (VerifyOtpOutcome::QrRequired, false);
        }

        // Ràng buộc timestamp: OTP chỉ hợp lệ trong cửa sổ ngắn kể từ lúc quét QR
        if self.is_challenge_window_expired(now_ms) {
            self.rotate_pairing_pair(now_ms);
            return (VerifyOtpOutcome::Expired, true);
        }

        // Ràng buộc IP mạng: challenge cookie bị đánh cắp sang thiết bị/IP khác sẽ bị từ chối
        if !self.challenge_ip_matches(client_ip) {
            let (ip_locked, retry_sec, _) = Self::record_failure_for_ip(
                &mut self.otp_attempts_by_ip,
                client_ip,
                self.max_otp_attempts_per_ip,
                self.ip_lockout_ms,
                now_ms,
            );
            if ip_locked {
                return (
                    VerifyOtpOutcome::Locked {
                        retry_after_seconds: retry_sec,
                    },
                    false,
                );
            }
            return (VerifyOtpOutcome::NetworkMismatch, false);
        }

        let trimmed = submitted_otp.trim();
        let matches = self
            .current_otp
            .as_deref()
            .map(|otp| !trimmed.is_empty() && constant_time_equal(trimmed, otp))
            .unwrap_or(false);

        if !matches {
            self.current_otp_failures += 1;
            let (ip_locked, retry_sec, remaining) = Self::record_failure_for_ip(
                &mut self.otp_attempts_by_ip,
                client_ip,
                self.max_otp_attempts_per_ip,
                self.ip_lockout_ms,
                now_ms,
            );

            if self.current_otp_failures >= self.max_total_otp_failures {
                self.rotate_pairing_pair(now_ms);
                if ip_locked {
                    return (
                        VerifyOtpOutcome::Locked {
                            retry_after_seconds: retry_sec,
                        },
                        true,
                    );
                }
                return (VerifyOtpOutcome::RotatedAfterFailures, true);
            }

            if ip_locked {
                return (
                    VerifyOtpOutcome::Locked {
                        retry_after_seconds: retry_sec,
                    },
                    false,
                );
            }

            return (
                VerifyOtpOutcome::Invalid {
                    remaining_attempts: remaining,
                },
                false,
            );
        }

        // Xác thực thành công: xóa toàn bộ phiên cũ, tạo phiên mới và khóa cặp QR + OTP
        self.otp_attempts_by_ip.remove(client_ip);
        self.sessions_by_hash.clear();
        self.pairing_status = PairingStatus::Locked;
        self.current_otp = None;
        self.challenge_token_hash = None;
        self.challenge_client_ip = None;
        self.challenge_issued_at_ms = 0;
        self.current_otp_failures = 0;

        let (session_token, session_id) = self.create_session(client_ip, now_ms);
        (
            VerifyOtpOutcome::Success {
                session_token,
                session_id,
            },
            true,
        )
    }

    /// Phiên chỉ hợp lệ khi request đến từ đúng IP mạng đã xác thực OTP.
    pub fn verify_session_token(
        &mut self,
        raw_token: Option<&str>,
        client_ip: &str,
        now_ms: u64,
    ) -> bool {
        if !self.enabled {
            return true;
        }
        let Some(token) = raw_token else {
            return false;
        };
        let hash = sha256_hex(token);
        let Some(record) = self.sessions_by_hash.get(&hash) else {
            return false;
        };
        if record.expires_at_ms <= now_ms {
            self.sessions_by_hash.remove(&hash);
            return false;
        }
        constant_time_equal(&record.client_ip, client_ip)
    }

    pub fn revoke_all_sessions_and_rotate(&mut self, now_ms: u64) -> (usize, AuthSnapshot) {
        let revoked = self.sessions_by_hash.len();
        self.sessions_by_hash.clear();
        let snap = self.rotate_pairing_pair(now_ms);
        (revoked, snap)
    }
}
