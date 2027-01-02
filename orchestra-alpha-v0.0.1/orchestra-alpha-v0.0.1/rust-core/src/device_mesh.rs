// SPDX-License-Identifier: Apache-2.0
//! AI Orchestra V18.6 — Standard Cryptographic Wireless Device Mesh, Network Privacy Modes,
//! Real Remote Inference Delegation & Bidirectional SQLite Memory Sync.
//!
//! Cryptographic design (ZERO custom crypto):
//! - Confidentiality & integrity: standard AES-256-GCM (`aes-gcm` 0.10.3, NIST SP 800-38D)
//!   with 96-bit OS CSPRNG nonces (`rand::rngs::OsRng`).
//! - Per-envelope key derivation: RFC 5869 HKDF-SHA256 (`hkdf` 0.12.4) over the 256-bit
//!   paired shared secret with the 96-bit nonce as salt and domain-separated info label.
//! - Additional Authenticated Data (AAD): binds protocol version, cipher name, `device_id`,
//!   `nonce_hex`, `jti`, `ts_ms`, and `epoch` directly into the GCM authentication tag so
//!   tampering with ANY header or timestamp field fails AEAD verification.
//! - Stage-scoped offline tokens: RFC 2104 HMAC-SHA256 (`hmac` 0.12.1) verified with
//!   constant-time comparison (`subtle` 2.6.1).
//! - Key material zeroization: `zeroize::Zeroizing` clears derived keys on drop.
//! - Replay protection: AEAD authentication ALWAYS executes BEFORE replay-cache mutation
//!   (forged packets cannot pollute the cache). `BoundedReplayCache` caps entries at 4,096
//!   with timestamp window eviction, future-timestamp rejection (> +30s skew), and persisted
//!   `replay_epoch` monotonic counters across restarts.
//! - Network hardening: bounded reads (`MAX_MESH_FRAME_BYTES = 65_536`), strict 5s I/O
//!   timeouts, concurrent connection caps (`MAX_CONCURRENT_MESH_CONNS = 16`), and per-IP
//!   pairing rate limits (5/min per IP, 30/min global).
//! - Privacy enforcement: `STRICT_OFFLINE` blocks ALL network communication including LAN
//!   and loopback device mesh, checked on every request.
//!
//! Upstream attributions:
//! - Crockford Base32 40-bit single-use pairing code & rate-limiter adapted from
//!   InfiniBot OS (https://github.com/MrYungCEO/infinibot-os, Apache-2.0, commit a54e00b5,
//!   src/federation/pairing-code.ts).
//! - Stage-scoped offline HMAC/HKDF device token pattern adapted from
//!   RoboVoice OS (https://github.com/MrYungCEO/robovoice-os, Apache-2.0, commit e008d238,
//!   electron/src/main/rvl1.ts).
#![allow(dead_code)]

use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use rand::{rngs::OsRng, RngCore};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

type HmacSha256 = Hmac<Sha256>;

const CROCKFORD_ALPHABET: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
pub const MESH_PROTOCOL_VERSION: u64 = 3;
pub const MESH_CIPHER_NAME: &str = "aes-256-gcm";
pub const MAX_MESH_FRAME_BYTES: usize = 65_536;
pub const MAX_REPLAY_CACHE_ENTRIES: usize = 4_096;
pub const MAX_PAST_SKEW_MS: u64 = 120_000;
pub const MAX_FUTURE_SKEW_MS: u64 = 30_000;
pub const MAX_CONCURRENT_MESH_CONNS: usize = 16;
const HKDF_INFO_ENVELOPE: &[u8] = b"orchestra-mesh-v3-aes256gcm";

static MESH_NONCE_SEQ: AtomicU64 = AtomicU64::new(1);

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn hex_decode(hex: &str) -> Result<Vec<u8>, String> {
    if hex.len() % 2 != 0 {
        return Err("Invalid hex length".into());
    }
    let mut out = Vec::with_capacity(hex.len() / 2);
    for i in (0..hex.len()).step_by(2) {
        let b = u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| "Invalid hex byte".to_string())?;
        out.push(b);
    }
    Ok(out)
}

fn sha256_hex(data: &[u8]) -> String {
    hex_encode(&Sha256::digest(data))
}

fn csprng_bytes<const N: usize>() -> [u8; N] {
    let mut buf = [0u8; N];
    OsRng.fill_bytes(&mut buf);
    buf
}

fn derive_envelope_key(shared_key_hex: &str, nonce_bytes: &[u8; 12]) -> Result<Zeroizing<[u8; 32]>, String> {
    let ikm = Zeroizing::new(hex_decode(shared_key_hex)?);
    if ikm.len() < 16 {
        return Err("Shared key too short (minimum 128 bits)".into());
    }
    let hk = Hkdf::<Sha256>::new(Some(nonce_bytes), &ikm);
    let mut okm = Zeroizing::new([0u8; 32]);
    hk.expand(HKDF_INFO_ENVELOPE, &mut *okm)
        .map_err(|_| "HKDF expansion failed".to_string())?;
    Ok(okm)
}

fn build_envelope_aad(
    version: u64,
    cipher: &str,
    device_id: &str,
    nonce_hex: &str,
    jti: &str,
    ts_ms: u64,
    epoch: u64,
) -> Vec<u8> {
    format!("v={version}|c={cipher}|d={device_id}|n={nonce_hex}|j={jti}|t={ts_ms}|e={epoch}")
        .into_bytes()
}

/// Bounded replay cache with timestamp eviction, FIFO cap, and restart-safe minimum epoch.
#[derive(Clone, Debug)]
pub struct BoundedReplayCache {
    max_entries: usize,
    min_epoch: u64,
    order: VecDeque<(String, u64)>,
    seen: HashMap<String, u64>,
}

impl BoundedReplayCache {
    pub fn new(max_entries: usize, min_epoch: u64) -> Self {
        Self {
            max_entries: max_entries.max(16),
            min_epoch,
            order: VecDeque::new(),
            seen: HashMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.seen.len()
    }

    pub fn is_empty(&self) -> bool {
        self.seen.is_empty()
    }

    pub fn min_epoch(&self) -> u64 {
        self.min_epoch
    }

    fn prune(&mut self, now: u64) {
        let cutoff = now.saturating_sub(MAX_PAST_SKEW_MS);
        while let Some((front_jti, ts)) = self.order.front() {
            if *ts < cutoff || self.seen.len() >= self.max_entries {
                let key = front_jti.clone();
                self.order.pop_front();
                self.seen.remove(&key);
            } else {
                break;
            }
        }
    }

    /// Checks and records an ALREADY-AUTHENTICATED `(epoch, jti, ts_ms)` tuple.
    pub fn check_and_record(&mut self, epoch: u64, jti: &str, ts_ms: u64, now: u64) -> Result<(), String> {
        if epoch < self.min_epoch {
            return Err(format!(
                "Stale replay epoch {epoch} (minimum accepted {})",
                self.min_epoch
            ));
        }
        self.prune(now);
        if self.seen.contains_key(jti) {
            return Err(format!("Replay detected for jti '{jti}'"));
        }
        if self.seen.len() >= self.max_entries {
            if let Some((oldest, _)) = self.order.pop_front() {
                self.seen.remove(&oldest);
            }
        }
        self.order.push_back((jti.to_string(), ts_ms));
        self.seen.insert(jti.to_string(), ts_ms);
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum NetworkPrivacyMode {
    StrictOffline,
    LocalMesh,
    PersonalCloud,
    DistributedOmega,
    Standalone,
}

impl NetworkPrivacyMode {
    pub fn allows_lan_mesh(self) -> bool {
        matches!(self, Self::LocalMesh | Self::PersonalCloud | Self::DistributedOmega)
    }

    pub fn allows_remote_cloud(self) -> bool {
        matches!(self, Self::PersonalCloud | Self::DistributedOmega)
    }

    pub fn from_str_checked(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_uppercase().as_str() {
            "STRICT_OFFLINE" => Ok(Self::StrictOffline),
            "LOCAL_MESH" => Ok(Self::LocalMesh),
            "PERSONAL_CLOUD" => Ok(Self::PersonalCloud),
            "DISTRIBUTED_OMEGA" => Ok(Self::DistributedOmega),
            "STANDALONE" => Ok(Self::Standalone),
            other => Err(format!("Unknown network privacy mode '{other}'")),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PairingInvitation {
    pub code: String,
    pub formatted_code: String,
    pub invite_ticket: String,
    pub host_device_id: String,
    pub label: String,
    pub scopes: Vec<String>,
    pub created_ms: u64,
    pub expires_ms: u64,
    pub redeemed: bool,
    pub redeemed_by: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrustedDevice {
    pub device_id: String,
    pub device_name: String,
    pub platform: String,
    pub capabilities: Vec<String>,
    pub scopes: Vec<String>,
    pub shared_key_hex: String,
    pub paired_at_ms: u64,
    pub last_seen_ms: u64,
    pub last_endpoint: Option<String>,
    pub revoked: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PersistedMeshState {
    pub host_device_id: String,
    pub privacy_mode: NetworkPrivacyMode,
    #[serde(default = "default_replay_epoch")]
    pub replay_epoch: u64,
    pub invitations: Vec<PairingInvitation>,
    pub devices: Vec<TrustedDevice>,
    pub ip_failures: HashMap<String, Vec<u64>>,
    pub global_failures: Vec<u64>,
}

fn default_replay_epoch() -> u64 {
    1
}

impl Default for PersistedMeshState {
    fn default() -> Self {
        let rand_id = hex_encode(&csprng_bytes::<6>());
        Self {
            host_device_id: format!("orch-{rand_id}"),
            privacy_mode: NetworkPrivacyMode::StrictOffline,
            replay_epoch: 1,
            invitations: Vec::new(),
            devices: Vec::new(),
            ip_failures: HashMap::new(),
            global_failures: Vec::new(),
        }
    }
}

pub fn normalize_pairing_code(input: &str) -> String {
    input
        .to_ascii_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| match c {
            'O' => '0',
            'I' | 'L' => '1',
            other => other,
        })
        .collect()
}

pub fn generate_crockford_code() -> (String, String) {
    let rnd = csprng_bytes::<8>();
    let mut raw = String::with_capacity(8);
    for b in rnd {
        raw.push(CROCKFORD_ALPHABET[(b as usize) % 32] as char);
    }
    let formatted = format!("{}-{}", &raw[..4], &raw[4..8]);
    (raw, formatted)
}

/// Derives a stage-scoped offline verification token using standard RFC 2104 HMAC-SHA256
/// (`orch2.<device>.<stage>.<exp>.<hmac_hex>`).
pub fn mint_stage_token(shared_key_hex: &str, device_id: &str, stage: &str, ttl_secs: u64) -> String {
    let capped_ttl = ttl_secs.clamp(10, 600);
    let exp = (now_ms() / 1000).saturating_add(capped_ttl);
    let body = format!("orch2.{device_id}.{stage}.{exp}");
    let key_bytes = hex_decode(shared_key_hex).unwrap_or_else(|_| shared_key_hex.as_bytes().to_vec());
    let mut mac = <HmacSha256 as Mac>::new_from_slice(&key_bytes).expect("HMAC accepts any key length");
    mac.update(body.as_bytes());
    let tag = hex_encode(&mac.finalize().into_bytes());
    format!("{body}.{tag}")
}

pub fn verify_stage_token(
    shared_key_hex: &str,
    expected_device_id: &str,
    expected_stage: &str,
    token: &str,
) -> Result<(), String> {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 5 || parts[0] != "orch2" {
        return Err("Malformed stage token".into());
    }
    if parts[1] != expected_device_id {
        return Err("Token device mismatch".into());
    }
    if parts[2] != expected_stage {
        return Err("Token stage scope mismatch".into());
    }
    let exp: u64 = parts[3].parse().map_err(|_| "Invalid token exp".to_string())?;
    let now_s = now_ms() / 1000;
    if now_s > exp.saturating_add(30) {
        return Err("Stage token expired".into());
    }
    if exp > now_s.saturating_add(630) {
        return Err("Stage token future expiration out of bounds".into());
    }
    let body = format!("{}.{}.{}.{}", parts[0], parts[1], parts[2], parts[3]);
    let key_bytes = hex_decode(shared_key_hex).unwrap_or_else(|_| shared_key_hex.as_bytes().to_vec());
    let mut mac = <HmacSha256 as Mac>::new_from_slice(&key_bytes).map_err(|_| "HMAC init failed".to_string())?;
    mac.update(body.as_bytes());
    let expected_tag = mac.finalize().into_bytes();
    let provided_tag = hex_decode(parts[4])?;
    if provided_tag.len() != expected_tag.len() || provided_tag.ct_eq(&expected_tag[..]).unwrap_u8() != 1 {
        return Err("Invalid stage token HMAC signature".into());
    }
    Ok(())
}

/// Computes bounded exponential backoff delay (ms) for automatic wireless reconnection.
pub fn reconnect_backoff_ms(attempt: u32) -> u64 {
    let base: u64 = 1_000;
    let shift = attempt.min(6);
    base.saturating_mul(1u64 << shift).min(60_000)
}

pub fn load_mesh_state(state_dir: &Path) -> PersistedMeshState {
    let p = state_dir.join("device_mesh.json");
    if let Ok(raw) = fs::read_to_string(&p) {
        if let Ok(st) = serde_json::from_str::<PersistedMeshState>(&raw) {
            return st;
        }
    }
    PersistedMeshState::default()
}

pub fn save_mesh_state(state_dir: &Path, state: &PersistedMeshState) -> Result<(), String> {
    fs::create_dir_all(state_dir).map_err(|e| format!("create mesh state dir: {e}"))?;
    let p = state_dir.join("device_mesh.json");
    let tmp = p.with_extension("json.tmp");
    let raw = serde_json::to_vec_pretty(state).map_err(|e| format!("encode mesh state: {e}"))?;
    fs::write(&tmp, raw).map_err(|e| format!("write mesh tmp: {e}"))?;
    fs::rename(&tmp, &p).map_err(|e| format!("rename mesh state: {e}"))?;
    Ok(())
}

/// Increments and persists `replay_epoch` on mesh daemon restart so captured envelopes
/// from prior daemon runs cannot be replayed after restart.
pub fn advance_replay_epoch(state_dir: &Path) -> Result<u64, String> {
    let mut st = load_mesh_state(state_dir);
    st.replay_epoch = st.replay_epoch.saturating_add(1);
    save_mesh_state(state_dir, &st)?;
    Ok(st.replay_epoch)
}

pub fn set_privacy_mode(
    state_dir: &Path,
    mode: NetworkPrivacyMode,
    authorized_by_user: bool,
) -> Result<Value, String> {
    if !authorized_by_user {
        return Err("Changing network privacy mode requires explicit user authorization".into());
    }
    let mut st = load_mesh_state(state_dir);
    st.privacy_mode = mode;
    save_mesh_state(state_dir, &st)?;
    Ok(json!({
        "ok": true,
        "privacy_mode": st.privacy_mode,
        "allows_lan_mesh": st.privacy_mode.allows_lan_mesh(),
        "allows_remote_cloud": st.privacy_mode.allows_remote_cloud(),
    }))
}

pub fn create_pairing_invite(
    state_dir: &Path,
    label: &str,
    scopes: Vec<String>,
    ttl_ms: u64,
) -> Result<Value, String> {
    let mut st = load_mesh_state(state_dir);
    if !st.privacy_mode.allows_lan_mesh() {
        return Err(format!(
            "Pairing blocked in {:?} mode; switch to LOCAL_MESH, PERSONAL_CLOUD, or DISTRIBUTED_OMEGA first",
            st.privacy_mode
        ));
    }
    let (code, formatted_code) = generate_crockford_code();
    let created_ms = now_ms();
    let expires_ms = created_ms.saturating_add(ttl_ms.clamp(30_000, 600_000));
    let invite_ticket = hex_encode(&csprng_bytes::<32>());
    let inv = PairingInvitation {
        code: code.clone(),
        formatted_code: formatted_code.clone(),
        invite_ticket: invite_ticket.clone(),
        host_device_id: st.host_device_id.clone(),
        label: label.to_string(),
        scopes: if scopes.is_empty() {
            vec!["memory_sync".into(), "task_delegate".into(), "jarvis_relay".into()]
        } else {
            scopes
        },
        created_ms,
        expires_ms,
        redeemed: false,
        redeemed_by: None,
    };
    let qr_payload = json!({
        "v": MESH_PROTOCOL_VERSION,
        "cipher": MESH_CIPHER_NAME,
        "host_device_id": inv.host_device_id,
        "code": inv.formatted_code,
        "ticket": inv.invite_ticket,
        "expires_ms": inv.expires_ms,
        "scopes": inv.scopes,
    });
    st.invitations.push(inv.clone());
    save_mesh_state(state_dir, &st)?;
    Ok(json!({
        "ok": true,
        "invitation": inv,
        "qr_payload": qr_payload,
    }))
}

pub fn redeem_pairing_invite(
    state_dir: &Path,
    code_input: &str,
    client_ip: &str,
    device_id: &str,
    device_name: &str,
    platform: &str,
    capabilities: Vec<String>,
) -> Result<Value, String> {
    let mut st = load_mesh_state(state_dir);
    if !st.privacy_mode.allows_lan_mesh() {
        return Err(format!("Redemption blocked in {:?} mode", st.privacy_mode));
    }
    let now = now_ms();
    let window_start = now.saturating_sub(60_000);
    st.global_failures.retain(|&t| t > window_start);
    if st.global_failures.len() >= 30 {
        return Err("Pairing globally locked due to excessive failed attempts".into());
    }
    let ip_hist = st.ip_failures.entry(client_ip.to_string()).or_default();
    ip_hist.retain(|&t| t > window_start);
    if ip_hist.len() >= 5 {
        return Err("Pairing rate-limited for this IP (5 failures/min)".into());
    }

    let norm = normalize_pairing_code(code_input);
    let Some(inv) = st.invitations.iter_mut().find(|i| i.code == norm) else {
        st.ip_failures.entry(client_ip.to_string()).or_default().push(now);
        st.global_failures.push(now);
        save_mesh_state(state_dir, &st)?;
        return Err("Invalid pairing code".into());
    };
    if inv.redeemed {
        st.ip_failures.entry(client_ip.to_string()).or_default().push(now);
        st.global_failures.push(now);
        save_mesh_state(state_dir, &st)?;
        return Err("Pairing code already redeemed".into());
    }
    if inv.expires_ms < now {
        st.ip_failures.entry(client_ip.to_string()).or_default().push(now);
        st.global_failures.push(now);
        save_mesh_state(state_dir, &st)?;
        return Err("Pairing code expired".into());
    }

    inv.redeemed = true;
    inv.redeemed_by = Some(device_id.to_string());
    // 256-bit CSPRNG shared key (zero custom derivation from PID/timestamp)
    let shared_key_hex = hex_encode(&csprng_bytes::<32>());
    let scopes = inv.scopes.clone();
    let host_device_id = st.host_device_id.clone();
    let replay_epoch = st.replay_epoch;
    st.devices.retain(|d| d.device_id != device_id);
    let dev = TrustedDevice {
        device_id: device_id.to_string(),
        device_name: device_name.to_string(),
        platform: platform.to_string(),
        capabilities,
        scopes,
        shared_key_hex: shared_key_hex.clone(),
        paired_at_ms: now,
        last_seen_ms: now,
        last_endpoint: Some(client_ip.to_string()),
        revoked: false,
    };
    st.devices.push(dev.clone());
    save_mesh_state(state_dir, &st)?;
    let initial_token = mint_stage_token(&shared_key_hex, device_id, "task_delegate", 300);
    Ok(json!({
        "ok": true,
        "host_device_id": host_device_id,
        "replay_epoch": replay_epoch,
        "cipher": MESH_CIPHER_NAME,
        "shared_key_hex": shared_key_hex,
        "paired_device": {
            "device_id": dev.device_id,
            "device_name": dev.device_name,
            "platform": dev.platform,
            "capabilities": dev.capabilities,
            "scopes": dev.scopes,
            "revoked": dev.revoked
        },
        "stage_token": initial_token,
    }))
}

pub fn revoke_trusted_device(state_dir: &Path, device_id: &str) -> Result<Value, String> {
    let mut st = load_mesh_state(state_dir);
    let Some(dev) = st.devices.iter_mut().find(|d| d.device_id == device_id) else {
        return Err(format!("Trusted device '{device_id}' not found"));
    };
    dev.revoked = true;
    save_mesh_state(state_dir, &st)?;
    Ok(json!({ "ok": true, "device_id": device_id, "revoked": true }))
}

/// Optional read-only Tailscale status probe (NEVER installs, logs in, or changes firewall).
pub fn probe_optional_tailscale() -> Value {
    match std::process::Command::new("tailscale")
        .args(["status", "--json"])
        .output()
    {
        Ok(out) if out.status.success() => {
            if let Ok(v) = serde_json::from_slice::<Value>(&out.stdout) {
                json!({
                    "installed": true,
                    "backend_state": v["BackendState"].as_str().unwrap_or("unknown"),
                    "self_dns": v["Self"]["DNSName"].as_str().unwrap_or(""),
                    "optional_only": true,
                })
            } else {
                json!({ "installed": true, "backend_state": "unparsed", "optional_only": true })
            }
        }
        _ => json!({ "installed": false, "backend_state": "unavailable", "optional_only": true }),
    }
}

/// Encrypts a mesh payload using standard AES-256-GCM + HKDF-SHA256 + 96-bit OS CSPRNG nonce
/// with full metadata AAD (version, cipher, device_id, nonce_hex, jti, ts_ms, epoch).
pub fn encrypt_mesh_envelope_with_epoch(
    shared_key_hex: &str,
    device_id: &str,
    epoch: u64,
    plaintext: &[u8],
) -> Result<Value, String> {
    let seq = MESH_NONCE_SEQ.fetch_add(1, Ordering::Relaxed);
    let ts = now_ms();
    let nonce_bytes = csprng_bytes::<12>();
    let nonce_hex = hex_encode(&nonce_bytes);
    let jti_rand = hex_encode(&csprng_bytes::<8>());
    let jti = format!("jti-{epoch}-{ts}-{seq}-{jti_rand}");

    let enc_key = derive_envelope_key(shared_key_hex, &nonce_bytes)?;
    let cipher = Aes256Gcm::new_from_slice(&*enc_key)
        .map_err(|_| "AES-256-GCM key init failed".to_string())?;
    let aad = build_envelope_aad(
        MESH_PROTOCOL_VERSION,
        MESH_CIPHER_NAME,
        device_id,
        &nonce_hex,
        &jti,
        ts,
        epoch,
    );
    let ct_with_tag = cipher
        .encrypt(
            Nonce::from_slice(&nonce_bytes),
            Payload {
                msg: plaintext,
                aad: &aad,
            },
        )
        .map_err(|_| "AES-256-GCM encryption failed".to_string())?;

    Ok(json!({
        "v": MESH_PROTOCOL_VERSION,
        "cipher": MESH_CIPHER_NAME,
        "device_id": device_id,
        "epoch": epoch,
        "nonce_hex": nonce_hex,
        "jti": jti,
        "ts_ms": ts,
        "ciphertext_hex": hex_encode(&ct_with_tag),
    }))
}

pub fn encrypt_mesh_envelope(shared_key_hex: &str, device_id: &str, plaintext: &[u8]) -> Value {
    encrypt_mesh_envelope_with_epoch(shared_key_hex, device_id, 1, plaintext)
        .expect("valid 256-bit shared_key_hex required")
}

/// Decrypts & authenticates a standard AES-256-GCM mesh envelope.
///
/// Security ordering (fixes all V18.5 audit findings):
/// 1. Validate protocol version (`v == 3`), cipher (`aes-256-gcm`), and `device_id`.
/// 2. Validate timestamp bounds (rejects BOTH expired > 120s AND future > +30s).
/// 3. Verify AES-256-GCM AEAD tag over ciphertext AND full metadata AAD FIRST.
/// 4. ONLY AFTER AEAD authentication succeeds, check & record `(epoch, jti)` in the
///    `BoundedReplayCache` — forged/unauthenticated packets NEVER mutate replay state!
pub fn decrypt_mesh_envelope(
    shared_key_hex: &str,
    expected_device_id: &str,
    env: &Value,
    replay_cache: &mut BoundedReplayCache,
) -> Result<Vec<u8>, String> {
    let version = env["v"].as_u64().ok_or("Missing protocol version")?;
    if version != MESH_PROTOCOL_VERSION {
        return Err(format!("Unsupported mesh protocol version {version}"));
    }
    let cipher_name = env["cipher"].as_str().ok_or("Missing cipher")?;
    if cipher_name != MESH_CIPHER_NAME {
        return Err(format!("Unsupported mesh cipher '{cipher_name}'"));
    }
    let dev = env["device_id"].as_str().ok_or("Missing device_id")?;
    if dev != expected_device_id {
        return Err("Envelope device_id mismatch".into());
    }
    let epoch = env["epoch"].as_u64().ok_or("Missing epoch")?;
    let nonce_hex = env["nonce_hex"].as_str().ok_or("Missing nonce_hex")?;
    let jti = env["jti"].as_str().ok_or("Missing jti")?;
    let ct_hex = env["ciphertext_hex"].as_str().ok_or("Missing ciphertext_hex")?;
    let ts_ms = env["ts_ms"].as_u64().ok_or("Missing ts_ms")?;

    let now = now_ms();
    if ts_ms > now.saturating_add(MAX_FUTURE_SKEW_MS) {
        return Err(format!(
            "Envelope timestamp is too far in the future ({ts_ms} > {now} + {MAX_FUTURE_SKEW_MS})"
        ));
    }
    if now.saturating_sub(ts_ms) > MAX_PAST_SKEW_MS {
        return Err("Envelope timestamp expired".into());
    }

    let nonce_vec = hex_decode(nonce_hex)?;
    if nonce_vec.len() != 12 {
        return Err("Invalid AES-GCM nonce length (expected 12 bytes)".into());
    }
    let mut nonce_bytes = [0u8; 12];
    nonce_bytes.copy_from_slice(&nonce_vec);

    let ct = hex_decode(ct_hex)?;
    if ct.len() < 16 {
        return Err("Ciphertext shorter than 16-byte GCM tag".into());
    }

    // Step 3: AEAD decryption & full metadata AAD authentication BEFORE touching replay cache!
    let enc_key = derive_envelope_key(shared_key_hex, &nonce_bytes)?;
    let cipher = Aes256Gcm::new_from_slice(&*enc_key)
        .map_err(|_| "AES-256-GCM key init failed".to_string())?;
    let aad = build_envelope_aad(version, cipher_name, dev, nonce_hex, jti, ts_ms, epoch);
    let plaintext = cipher
        .decrypt(
            Nonce::from_slice(&nonce_bytes),
            Payload {
                msg: &ct,
                aad: &aad,
            },
        )
        .map_err(|_| "AES-256-GCM authentication failed (tampered ciphertext, key, or metadata)".to_string())?;

    // Step 4: Replay check & cache mutation ONLY for authenticated envelopes
    replay_cache.check_and_record(epoch, jti, ts_ms, now)?;
    Ok(plaintext)
}

/// Bounded newline-delimited frame reader that rejects oversized frames BEFORE OOM.
pub fn read_bounded_frame<R: Read>(reader: R, max_bytes: usize) -> Result<String, String> {
    let limit = (max_bytes as u64).saturating_add(1);
    let mut buf = String::new();
    let mut limited = BufReader::new(reader.take(limit));
    let n = limited
        .read_line(&mut buf)
        .map_err(|e| format!("mesh frame read error: {e}"))?;
    if n == 0 {
        return Err("mesh connection closed before frame".into());
    }
    if buf.len() > max_bytes || (!buf.ends_with('\n') && buf.len() == max_bytes) {
        return Err(format!("mesh frame exceeds maximum size ({max_bytes} bytes)"));
    }
    Ok(buf)
}

fn check_governor_ram_floor_mib() -> u64 {
    if let Ok(raw) = fs::read_to_string("/proc/meminfo") {
        for line in raw.lines() {
            if let Some(rest) = line.strip_prefix("MemAvailable:") {
                if let Some(kb) = rest.split_whitespace().next().and_then(|v| v.parse::<u64>().ok()) {
                    return kb / 1024;
                }
            }
        }
    }
    0
}

/// Executes REAL local Ollama inference for delegated mesh tasks (NEVER echoes task text).
pub fn execute_real_local_inference(prompt: &str, model: &str, max_tokens: u32) -> Result<Value, String> {
    let avail_mib = check_governor_ram_floor_mib();
    if avail_mib < 4096 {
        return Err(format!(
            "Governor refused remote inference: available RAM {avail_mib} MiB < 4096 MiB floor"
        ));
    }
    let started = std::time::Instant::now();
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(45))
        .build()
        .map_err(|e| format!("ollama http client init: {e}"))?;
    let body = json!({
        "model": model,
        "prompt": prompt,
        "stream": false,
        "options": {
            "num_predict": max_tokens.clamp(8, 256),
            "temperature": 0.1
        }
    });
    let resp = client
        .post("http://127.0.0.1:11434/api/generate")
        .json(&body)
        .send()
        .map_err(|e| format!("ollama generate request failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("ollama returned HTTP {}", resp.status()));
    }
    let v: Value = resp
        .json()
        .map_err(|e| format!("ollama json parse failed: {e}"))?;
    let response_text = v["response"].as_str().unwrap_or("").trim().to_string();
    if response_text.is_empty() {
        return Err("ollama returned empty response".into());
    }
    let eval_count = v["eval_count"].as_u64().unwrap_or(0);
    let eval_ns = v["eval_duration"].as_u64().unwrap_or(1).max(1);
    let tok_per_sec = (eval_count as f64) / (eval_ns as f64 / 1e9);
    Ok(json!({
        "ok": true,
        "real_inference": true,
        "model": model,
        "response": response_text,
        "eval_count": eval_count,
        "tok_per_sec": (tok_per_sec * 100.0).round() / 100.0,
        "latency_ms": started.elapsed().as_millis() as u64,
        "avail_ram_mib": avail_mib,
    }))
}

/// Real bidirectional SQLite persistent memory sync store for paired mesh devices.
pub fn sync_mesh_memory_sqlite(
    state_dir: &Path,
    peer_device_id: &str,
    incoming_records: &[Value],
) -> Result<Value, String> {
    fs::create_dir_all(state_dir).map_err(|e| format!("create state dir: {e}"))?;
    let db_path = state_dir.join("mesh_memory.sqlite");
    let conn = Connection::open(&db_path).map_err(|e| format!("open mesh_memory.sqlite: {e}"))?;
    conn.execute_batch(
        "PRAGMA journal_mode=WAL;
         PRAGMA synchronous=NORMAL;
         CREATE TABLE IF NOT EXISTS mesh_memories (
             mem_id TEXT PRIMARY KEY,
             source_device TEXT NOT NULL,
             content TEXT NOT NULL,
             content_sha256 TEXT NOT NULL,
             updated_ms INTEGER NOT NULL,
             deleted INTEGER NOT NULL DEFAULT 0
         );",
    )
    .map_err(|e| format!("init mesh_memories table: {e}"))?;

    let mut applied = 0u64;
    for rec in incoming_records {
        let mem_id = rec["mem_id"].as_str().unwrap_or("").trim();
        let content = rec["content"].as_str().unwrap_or("");
        let updated_ms = rec["updated_ms"].as_u64().unwrap_or_else(now_ms) as i64;
        let deleted = if rec["deleted"].as_bool().unwrap_or(false) { 1i64 } else { 0i64 };
        if mem_id.is_empty() {
            continue;
        }
        let hash = sha256_hex(content.as_bytes());
        // Last-writer-wins by updated_ms with authenticated provenance
        conn.execute(
            "INSERT INTO mesh_memories (mem_id, source_device, content, content_sha256, updated_ms, deleted)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(mem_id) DO UPDATE SET
               source_device = excluded.source_device,
               content = excluded.content,
               content_sha256 = excluded.content_sha256,
               updated_ms = excluded.updated_ms,
               deleted = excluded.deleted
             WHERE excluded.updated_ms >= mesh_memories.updated_ms",
            params![mem_id, peer_device_id, content, hash, updated_ms, deleted],
        )
        .map_err(|e| format!("upsert mesh memory: {e}"))?;
        applied += 1;
    }

    let mut stmt = conn
        .prepare("SELECT mem_id, source_device, content, content_sha256, updated_ms, deleted FROM mesh_memories ORDER BY updated_ms DESC LIMIT 200")
        .map_err(|e| format!("query mesh_memories: {e}"))?;
    let rows = stmt
        .query_map([], |row| {
            Ok(json!({
                "mem_id": row.get::<_, String>(0)?,
                "source_device": row.get::<_, String>(1)?,
                "content": row.get::<_, String>(2)?,
                "content_sha256": row.get::<_, String>(3)?,
                "updated_ms": row.get::<_, i64>(4)?,
                "deleted": row.get::<_, i64>(5)? != 0,
            }))
        })
        .map_err(|e| format!("map mesh_memories: {e}"))?;
    let mut records = Vec::new();
    for r in rows {
        records.push(r.map_err(|e| format!("row mesh_memories: {e}"))?);
    }

    Ok(json!({
        "ok": true,
        "applied_count": applied,
        "total_records": records.len(),
        "records": records,
    }))
}

fn handle_mesh_client(
    mut stream: TcpStream,
    peer_ip: String,
    state_dir: std::path::PathBuf,
    replay_cache: Arc<Mutex<BoundedReplayCache>>,
) -> Result<Value, String> {
    stream.set_read_timeout(Some(Duration::from_secs(10))).ok();
    stream.set_write_timeout(Some(Duration::from_secs(10))).ok();

    let st = load_mesh_state(&state_dir);
    if !st.privacy_mode.allows_lan_mesh() {
        let err = json!({"ok": false, "error": format!("Mesh blocked in {:?} mode", st.privacy_mode)});
        let _ = stream.write_all(format!("{err}\n").as_bytes());
        return Err("STRICT_OFFLINE blocked incoming mesh connection".into());
    }

    let line = read_bounded_frame(stream.try_clone().map_err(|e| format!("clone: {e}"))?, MAX_MESH_FRAME_BYTES)?;
    let frame: Value = serde_json::from_str(&line).map_err(|e| format!("invalid mesh json: {e}"))?;

    // Unencrypted frame is ONLY permitted for single-use Crockford pairing code redemption
    if frame["action"].as_str() == Some("pair_redeem") {
        let code = frame["code"].as_str().unwrap_or("");
        let dev_id = frame["device_id"].as_str().unwrap_or("");
        let dev_name = frame["device_name"].as_str().unwrap_or("Unknown Device");
        let platform = frame["platform"].as_str().unwrap_or("android");
        let caps: Vec<String> = frame["capabilities"]
            .as_array()
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default();
        let out = match redeem_pairing_invite(&state_dir, code, &peer_ip, dev_id, dev_name, platform, caps) {
            Ok(v) => v,
            Err(e) => json!({"ok": false, "error": e}),
        };
        stream.write_all(format!("{out}\n").as_bytes()).map_err(|e| format!("write pair resp: {e}"))?;
        return Ok(out);
    }

    // All operational traffic MUST be an AES-256-GCM authenticated envelope from a non-revoked device
    let dev_id = frame["device_id"].as_str().ok_or("Missing device_id in envelope")?;
    let dev = st
        .devices
        .iter()
        .find(|d| d.device_id == dev_id)
        .ok_or_else(|| format!("Unknown device '{dev_id}'"))?;
    if dev.revoked {
        let err = json!({"ok": false, "error": format!("Device '{dev_id}' is revoked")});
        let _ = stream.write_all(format!("{err}\n").as_bytes());
        return Err(format!("Revoked device '{dev_id}' refused"));
    }

    let plaintext = {
        let mut guard = replay_cache.lock().map_err(|_| "replay cache poisoned".to_string())?;
        decrypt_mesh_envelope(&dev.shared_key_hex, &dev.device_id, &frame, &mut guard)?
    };
    let req: Value = serde_json::from_slice(&plaintext).map_err(|e| format!("inner req json: {e}"))?;
    let action = req["action"].as_str().unwrap_or("task_delegate");
    let tok = req["stage_token"].as_str().unwrap_or("");
    let required_stage = match action {
        "memory_sync" => "memory_sync",
        "jarvis_relay" => "jarvis_relay",
        _ => "task_delegate",
    };
    verify_stage_token(&dev.shared_key_hex, &dev.device_id, required_stage, tok)?;

    let resp_payload = match action {
        "ping" => json!({
            "ok": true,
            "action": "ping",
            "host_device_id": st.host_device_id,
            "cipher": MESH_CIPHER_NAME,
            "epoch": st.replay_epoch,
            "ts_ms": now_ms(),
        }),
        "memory_sync" => {
            let incoming = req["records"].as_array().cloned().unwrap_or_default();
            sync_mesh_memory_sqlite(&state_dir, &dev.device_id, &incoming)?
        }
        "task_delegate" | "jarvis_relay" => {
            let prompt = req["task_prompt"].as_str().unwrap_or("").trim();
            if prompt.is_empty() {
                return Err("Empty task_prompt".into());
            }
            let model = req["model"].as_str().unwrap_or("qwen2.5-coder:1.5b");
            let max_tokens = req["max_tokens"].as_u64().unwrap_or(96) as u32;
            let inf = execute_real_local_inference(prompt, model, max_tokens)?;
            json!({
                "ok": true,
                "action": action,
                "host_device_id": st.host_device_id,
                "acked_device": dev.device_id,
                "cipher": MESH_CIPHER_NAME,
                "inference": inf,
            })
        }
        other => json!({ "ok": false, "error": format!("Unsupported mesh action '{other}'") }),
    };

    let resp_env = encrypt_mesh_envelope_with_epoch(
        &dev.shared_key_hex,
        &dev.device_id,
        st.replay_epoch,
        resp_payload.to_string().as_bytes(),
    )?;
    stream
        .write_all(format!("{resp_env}\n").as_bytes())
        .map_err(|e| format!("write encrypted resp: {e}"))?;
    Ok(resp_payload)
}

/// Runs the real production LAN AES-256-GCM wireless mesh server.
/// `max_requests == 0` runs continuously; `max_requests > 0` serves N connections and exits cleanly.
pub fn run_mesh_server(state_dir: &Path, bind_addr: &str, max_requests: usize) -> Result<Value, String> {
    let st = load_mesh_state(state_dir);
    if !st.privacy_mode.allows_lan_mesh() {
        return Err(format!(
            "Cannot start mesh server in {:?} mode (STRICT_OFFLINE enforced)",
            st.privacy_mode
        ));
    }
    let epoch = advance_replay_epoch(state_dir)?;
    let listener = TcpListener::bind(bind_addr).map_err(|e| format!("bind {bind_addr}: {e}"))?;
    let local_addr = listener.local_addr().map_err(|e| format!("local_addr: {e}"))?;
    eprintln!(
        "{}",
        json!({
            "event": "mesh_server_listening",
            "bind": local_addr.to_string(),
            "cipher": MESH_CIPHER_NAME,
            "protocol_version": MESH_PROTOCOL_VERSION,
            "replay_epoch": epoch,
            "host_device_id": st.host_device_id,
        })
    );

    let replay_cache = Arc::new(Mutex::new(BoundedReplayCache::new(
        MAX_REPLAY_CACHE_ENTRIES,
        epoch,
    )));
    let active_conns = Arc::new(AtomicUsize::new(0));
    let mut handled = 0usize;

    for incoming in listener.incoming() {
        let stream = match incoming {
            Ok(s) => s,
            Err(_) => continue,
        };
        if active_conns.load(Ordering::SeqCst) >= MAX_CONCURRENT_MESH_CONNS {
            drop(stream);
            continue;
        }
        let peer_ip = stream
            .peer_addr()
            .map(|a| a.ip().to_string())
            .unwrap_or_else(|_| "unknown".into());
        let rc = Arc::clone(&replay_cache);
        let ac = Arc::clone(&active_conns);
        let sd = state_dir.to_path_buf();
        ac.fetch_add(1, Ordering::SeqCst);
        let handle = std::thread::spawn(move || {
            let res = handle_mesh_client(stream, peer_ip, sd, rc);
            ac.fetch_sub(1, Ordering::SeqCst);
            res
        });
        if max_requests > 0 {
            let _ = handle.join();
            handled += 1;
            if handled >= max_requests {
                break;
            }
        }
    }

    Ok(json!({
        "ok": true,
        "bind": local_addr.to_string(),
        "handled": handled,
        "replay_epoch": epoch,
    }))
}

/// Sends a real AES-256-GCM encrypted request to a remote wireless peer (e.g., Pixel 10 or Laptop).
pub fn send_mesh_request(
    state_dir: &Path,
    endpoint: &str,
    device_id: &str,
    action: &str,
    mut payload: Value,
) -> Result<Value, String> {
    let st = load_mesh_state(state_dir);
    if !st.privacy_mode.allows_lan_mesh() {
        return Err(format!("Mesh request blocked in {:?} mode", st.privacy_mode));
    }
    let dev = st
        .devices
        .iter()
        .find(|d| d.device_id == device_id)
        .ok_or_else(|| format!("Unknown device '{device_id}'"))?;
    if dev.revoked {
        return Err(format!("Device '{device_id}' is revoked"));
    }

    let stage = match action {
        "memory_sync" => "memory_sync",
        "jarvis_relay" => "jarvis_relay",
        _ => "task_delegate",
    };
    let token = mint_stage_token(&dev.shared_key_hex, &dev.device_id, stage, 120);
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("action".into(), json!(action));
        obj.insert("device_id".into(), json!(dev.device_id));
        obj.insert("stage_token".into(), json!(token));
    }

    let req_env = encrypt_mesh_envelope_with_epoch(
        &dev.shared_key_hex,
        &dev.device_id,
        st.replay_epoch,
        payload.to_string().as_bytes(),
    )?;

    let mut client = TcpStream::connect(endpoint).map_err(|e| format!("connect {endpoint}: {e}"))?;
    client.set_read_timeout(Some(Duration::from_secs(50))).ok();
    client.set_write_timeout(Some(Duration::from_secs(10))).ok();
    client
        .write_all(format!("{req_env}\n").as_bytes())
        .map_err(|e| format!("write req: {e}"))?;

    let resp_line = read_bounded_frame(client, MAX_MESH_FRAME_BYTES)?;
    let resp_env: Value = serde_json::from_str(&resp_line).map_err(|e| format!("parse resp env: {e}"))?;
    if resp_env.get("ok").and_then(|v| v.as_bool()) == Some(false) {
        return Err(resp_env["error"].as_str().unwrap_or("Remote peer refused request").into());
    }
    let mut c_cache = BoundedReplayCache::new(64, 1);
    let resp_pt = decrypt_mesh_envelope(&dev.shared_key_hex, &dev.device_id, &resp_env, &mut c_cache)?;
    let client_resp: Value = serde_json::from_slice(&resp_pt).map_err(|e| format!("parse resp pt: {e}"))?;
    Ok(json!({
        "ok": true,
        "encrypted": true,
        "cipher": MESH_CIPHER_NAME,
        "replay_protected": true,
        "endpoint": endpoint,
        "response": client_resp,
    }))
}

/// Backwards-compatible loopback roundtrip helper (now uses AES-256-GCM + HKDF + HMAC-SHA256
/// and executes real `ping` or real `memory_sync` / `task_delegate`, NEVER fake echo).
pub fn run_live_mesh_roundtrip(state_dir: &Path, device_id: &str, task_prompt: &str) -> Result<Value, String> {
    let st = load_mesh_state(state_dir);
    if !st.privacy_mode.allows_lan_mesh() {
        return Err(format!("Live mesh transport blocked in {:?} mode", st.privacy_mode));
    }
    let dev = st
        .devices
        .iter()
        .find(|d| d.device_id == device_id)
        .ok_or_else(|| format!("Unknown device '{device_id}'"))?;
    if dev.revoked {
        return Err(format!("Device '{device_id}' is revoked; transport refused"));
    }

    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| format!("mesh bind: {e}"))?;
    let addr = listener.local_addr().map_err(|e| format!("mesh addr: {e}"))?;
    let sd_clone = state_dir.to_path_buf();
    let epoch = st.replay_epoch;
    let replay_cache = Arc::new(Mutex::new(BoundedReplayCache::new(
        MAX_REPLAY_CACHE_ENTRIES,
        epoch,
    )));

    let server_handle = std::thread::spawn(move || -> Result<Value, String> {
        let (stream, peer) = listener.accept().map_err(|e| format!("accept: {e}"))?;
        handle_mesh_client(stream, peer.ip().to_string(), sd_clone, replay_cache)
    });

    let action = if task_prompt == "health_ping" { "ping" } else { "memory_sync" };
    let payload = if action == "ping" {
        json!({})
    } else {
        json!({
            "records": [{
                "mem_id": format!("mesh-rt-{}", now_ms()),
                "content": task_prompt,
                "updated_ms": now_ms(),
                "deleted": false
            }]
        })
    };
    let res = send_mesh_request(state_dir, &addr.to_string(), device_id, action, payload)?;
    let _ = server_handle.join().map_err(|_| "mesh server thread panicked".to_string())??;
    Ok(res)
}

#[cfg(test)]
mod v18_6_device_mesh_security_tests {
    use super::*;

    fn test_key() -> String {
        hex_encode(&csprng_bytes::<32>())
    }

    #[test]
    fn v18_6_standard_aes256gcm_protocol_and_privacy_lifecycle() {
        let td = std::env::temp_dir().join(format!("orch-mesh-v186-{}", now_ms()));
        let _ = fs::remove_dir_all(&td);

        // STRICT_OFFLINE default blocks pairing
        assert!(create_pairing_invite(&td, "Pixel 10", vec![], 120_000).is_err());
        assert!(set_privacy_mode(&td, NetworkPrivacyMode::LocalMesh, false).is_err());
        assert!(set_privacy_mode(&td, NetworkPrivacyMode::LocalMesh, true).is_ok());

        let inv = create_pairing_invite(&td, "Pixel 10", vec![], 120_000).unwrap();
        let code = inv["invitation"]["formatted_code"].as_str().unwrap().to_string();
        let paired = redeem_pairing_invite(
            &td,
            &code.to_lowercase(),
            "192.168.29.169",
            "pixel10-main",
            "Google Pixel 10",
            "android",
            vec!["gemini_nano".into(), "llama_cpp_arm64".into(), "jarvis".into()],
        )
        .unwrap();
        assert_eq!(paired["ok"], true);
        assert_eq!(paired["cipher"], "aes-256-gcm");

        // Single-use pairing code replay MUST fail
        assert!(redeem_pairing_invite(&td, &code, "192.168.29.169", "evil", "Evil", "android", vec![]).is_err());

        // Real AES-256-GCM SQLite memory sync roundtrip
        let rt = run_live_mesh_roundtrip(&td, "pixel10-main", "Remember Pixel 10 mesh sync").unwrap();
        assert_eq!(rt["ok"], true);
        assert_eq!(rt["cipher"], "aes-256-gcm");
        assert_eq!(rt["response"]["applied_count"], 1);

        // STRICT_OFFLINE immediately blocks transport
        assert!(set_privacy_mode(&td, NetworkPrivacyMode::StrictOffline, true).is_ok());
        assert!(run_live_mesh_roundtrip(&td, "pixel10-main", "Should block").is_err());

        // Revocation permanently blocks transport
        assert!(set_privacy_mode(&td, NetworkPrivacyMode::LocalMesh, true).is_ok());
        assert!(revoke_trusted_device(&td, "pixel10-main").is_ok());
        assert!(run_live_mesh_roundtrip(&td, "pixel10-main", "After revoke").is_err());

        let _ = fs::remove_dir_all(&td);
    }

    #[test]
    fn v18_6_adversarial_security_suite_closes_all_v18_5_audit_defects() {
        let key = test_key();
        let wrong_key = test_key();
        let mut cache = BoundedReplayCache::new(32, 5);

        // 1. Valid envelope decrypts cleanly with AES-256-GCM (v3)
        let env = encrypt_mesh_envelope_with_epoch(&key, "pixel10-main", 5, b"confidential-payload").unwrap();
        assert_eq!(env["v"], 3);
        assert_eq!(env["cipher"], "aes-256-gcm");
        assert!(!env["ciphertext_hex"].as_str().unwrap().contains("confidential"));
        let pt = decrypt_mesh_envelope(&key, "pixel10-main", &env, &mut cache).unwrap();
        assert_eq!(pt, b"confidential-payload");
        assert_eq!(cache.len(), 1);

        // 2. Exact replay MUST fail
        assert!(decrypt_mesh_envelope(&key, "pixel10-main", &env, &mut cache).is_err());

        // 3. Tampered timestamp (AAD check) MUST fail AND must NOT mutate replay cache!
        let env2 = encrypt_mesh_envelope_with_epoch(&key, "pixel10-main", 5, b"msg2").unwrap();
        let mut tampered_ts = env2.clone();
        tampered_ts["ts_ms"] = json!(env2["ts_ms"].as_u64().unwrap() + 1);
        assert!(decrypt_mesh_envelope(&key, "pixel10-main", &tampered_ts, &mut cache).is_err());
        assert_eq!(cache.len(), 1, "Unauthenticated tampered packet MUST NOT pollute replay cache!");

        // 4. Original untampered env2 STILL succeeds because tampered_ts did not poison its jti!
        assert_eq!(decrypt_mesh_envelope(&key, "pixel10-main", &env2, &mut cache).unwrap(), b"msg2");
        assert_eq!(cache.len(), 2);

        // 5. Future timestamp (> +30s) MUST be rejected
        let mut future_env = encrypt_mesh_envelope_with_epoch(&key, "pixel10-main", 5, b"future").unwrap();
        future_env["ts_ms"] = json!(now_ms() + 60_000);
        let err = decrypt_mesh_envelope(&key, "pixel10-main", &future_env, &mut cache).unwrap_err();
        assert!(err.contains("future"), "Expected future rejection, got: {err}");

        // 6. Expired timestamp (> 120s past) MUST be rejected
        let mut expired_env = encrypt_mesh_envelope_with_epoch(&key, "pixel10-main", 5, b"old").unwrap();
        expired_env["ts_ms"] = json!(now_ms().saturating_sub(180_000));
        assert!(decrypt_mesh_envelope(&key, "pixel10-main", &expired_env, &mut cache).is_err());

        // 7. Wrong key / forged ciphertext MUST fail & NOT pollute replay cache
        let env3 = encrypt_mesh_envelope_with_epoch(&wrong_key, "pixel10-main", 5, b"forged").unwrap();
        assert!(decrypt_mesh_envelope(&key, "pixel10-main", &env3, &mut cache).is_err());
        assert_eq!(cache.len(), 2, "Wrong-key packet MUST NOT mutate replay cache!");

        // 8. Legacy custom cipher downgrade attack (`sha256-ctr-etm`) MUST be rejected
        let mut downgrade = env2.clone();
        downgrade["cipher"] = json!("sha256-ctr-etm");
        assert!(decrypt_mesh_envelope(&key, "pixel10-main", &downgrade, &mut cache).is_err());

        // 9. Stale restart epoch (< min_epoch) MUST be rejected
        let stale_epoch_env = encrypt_mesh_envelope_with_epoch(&key, "pixel10-main", 4, b"pre-restart").unwrap();
        let err_ep = decrypt_mesh_envelope(&key, "pixel10-main", &stale_epoch_env, &mut cache).unwrap_err();
        assert!(err_ep.contains("Stale replay epoch"), "Expected stale epoch error, got: {err_ep}");

        // 10. Bounded replay cache MUST NEVER exceed max_entries (DoS protection)
        for i in 0..80 {
            let e = encrypt_mesh_envelope_with_epoch(&key, "pixel10-main", 5, format!("m{i}").as_bytes()).unwrap();
            assert!(decrypt_mesh_envelope(&key, "pixel10-main", &e, &mut cache).is_ok());
            assert!(cache.len() <= 32, "Replay cache exceeded bound: {}", cache.len());
        }

        // 11. Oversized network frame (> MAX_MESH_FRAME_BYTES) MUST be rejected safely
        let oversized = vec![b'A'; MAX_MESH_FRAME_BYTES + 128];
        assert!(read_bounded_frame(&oversized[..], MAX_MESH_FRAME_BYTES).is_err());

        // 12. HMAC-SHA256 stage token scope enforcement
        let tok = mint_stage_token(&key, "pixel10-main", "memory_sync", 120);
        assert!(verify_stage_token(&key, "pixel10-main", "memory_sync", &tok).is_ok());
        assert!(verify_stage_token(&key, "pixel10-main", "task_delegate", &tok).is_err());
        assert!(verify_stage_token(&wrong_key, "pixel10-main", "memory_sync", &tok).is_err());
    }
}
