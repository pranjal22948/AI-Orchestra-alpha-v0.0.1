// SPDX-License-Identifier: Apache-2.0
//! AI Orchestra V18.7 — Standard Mutually Authenticated P-256 ECDH Pairing,
//! AES-256-GCM Wireless Device Mesh, Network Privacy Modes, Real Remote Inference
//! Delegation & Bidirectional SQLite Memory Sync.
//!
//! Cryptographic design (ZERO custom crypto, ZERO cleartext key exchange):
//! - Initial Pairing Key Establishment: Standard NIST P-256 ECDH (`p256 =0.13.2`) +
//!   RFC 5869 HKDF-SHA256 (`hkdf =0.12.4`) + RFC 2104 HMAC-SHA256 (`hmac =0.12.1`)
//!   mutual key confirmation bound to the single-use 40-bit Crockford pairing code +
//!   6-digit Short Authentication String (SAS).
//!   NEITHER the pairing code NOR the derived 256-bit `shared_key` EVER crosses the wire!
//! - Confidentiality & Integrity: Standard AES-256-GCM (`aes-gcm =0.10.3`) with 96-bit
//!   OS CSPRNG nonces (`rand::rngs::OsRng`) and per-envelope HKDF-SHA256 subkeys.
//! - Full AAD binding: `v|cipher|device_id|nonce_hex|jti|ts_ms|epoch` authenticated in GCM tag.
//! - Replay protection: AEAD authentication ALWAYS executes BEFORE `BoundedReplayCache`
//!   mutation (`max_entries = 4,096`), rejecting both expired (> 120s) and future (> +30s)
//!   timestamps plus stale restart epochs (`replay_epoch`).
//! - Network hardening: bounded reads (`MAX_MESH_FRAME_BYTES = 65_536` via `Read::take`),
//!   5–10s I/O timeouts, `MAX_CONCURRENT_MESH_CONNS = 16`, and per-IP/global pairing rate limits.
//! - Privacy enforcement: `STRICT_OFFLINE` blocks ALL LAN/remote mesh traffic on every call.
//!
//! Upstream attributions:
//! - Crockford Base32 40-bit single-use pairing code & rate-limiter adapted from
//!   InfiniBot OS (https://github.com/MrYungCEO/infinibot-os, Apache-2.0, commit a54e00b5).
//! - Stage-scoped offline HMAC/HKDF device token pattern adapted from
//!   RoboVoice OS (https://github.com/MrYungCEO/robovoice-os, Apache-2.0, commit e008d238).
#![allow(dead_code)]

use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use p256::{
    ecdh::diffie_hellman,
    elliptic_curve::sec1::ToEncodedPoint,
    PublicKey, SecretKey,
};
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
pub const MESH_PROTOCOL_VERSION: u64 = 4;
pub const MESH_CIPHER_NAME: &str = "aes-256-gcm";
pub const MESH_KEX_NAME: &str = "ecdh-p256-hkdf-sha256";
pub const MAX_MESH_FRAME_BYTES: usize = 65_536;
pub const MAX_REPLAY_CACHE_ENTRIES: usize = 4_096;
pub const MAX_PAST_SKEW_MS: u64 = 120_000;
pub const MAX_FUTURE_SKEW_MS: u64 = 30_000;
pub const MAX_CONCURRENT_MESH_CONNS: usize = 16;

const HKDF_INFO_ENVELOPE: &[u8] = b"orchestra-mesh-v3-aes256gcm";
const HKDF_INFO_PAIR_CONFIRM: &[u8] = b"orchestra-pair-v4-confirm";
const HKDF_INFO_PAIR_SESSION: &[u8] = b"orchestra-pair-v4-session";
const HKDF_INFO_PAIR_SAS: &[u8] = b"orchestra-pair-v4-sas";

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

fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let d = Sha256::digest(data);
    let mut out = [0u8; 32];
    out.copy_from_slice(&d);
    out
}

fn sha256_hex(data: &[u8]) -> String {
    hex_encode(&sha256_bytes(data))
}

fn csprng_bytes<const N: usize>() -> [u8; N] {
    let mut buf = [0u8; N];
    OsRng.fill_bytes(&mut buf);
    buf
}

fn hmac_sha256_bytes(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut mac = <HmacSha256 as Mac>::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(data);
    let res = mac.finalize().into_bytes();
    let mut out = [0u8; 32];
    out.copy_from_slice(&res);
    out
}

/// Generates an ephemeral NIST P-256 keypair `(priv_32bytes_hex, uncompressed_sec1_65bytes_hex)`.
pub fn generate_p256_ephemeral_keypair() -> (String, String) {
    let secret = SecretKey::random(&mut OsRng);
    let pub_point = secret.public_key().to_encoded_point(false);
    let priv_hex = hex_encode(&secret.to_bytes());
    let pub_hex = hex_encode(pub_point.as_bytes());
    (priv_hex, pub_hex)
}

/// Computes standard P-256 ECDH shared secret (32-byte raw X coordinate) and derives:
/// `(k_confirm, k_session, sas_6digit)` using RFC 5869 HKDF-SHA256.
pub fn derive_ecdh_pairing_keys(
    my_priv_hex: &str,
    peer_pub_sec1_hex: &str,
    host_pub_sec1_hex: &str,
    client_pub_sec1_hex: &str,
    normalized_code: &str,
    host_device_id: &str,
    peer_device_id: &str,
) -> Result<(Zeroizing<[u8; 32]>, Zeroizing<[u8; 32]>, String), String> {
    let priv_bytes = Zeroizing::new(hex_decode(my_priv_hex)?);
    let secret = SecretKey::from_slice(&priv_bytes).map_err(|_| "Invalid P-256 private key".to_string())?;
    let peer_pub_bytes = hex_decode(peer_pub_sec1_hex)?;
    let peer_pub = PublicKey::from_sec1_bytes(&peer_pub_bytes)
        .map_err(|_| "Invalid P-256 SEC1 public key".to_string())?;

    let shared = diffie_hellman(secret.to_nonzero_scalar(), peer_pub.as_affine());
    let ikm = Zeroizing::new(shared.raw_secret_bytes().to_vec());

    let confirm_salt = format!("{normalized_code}|{host_device_id}|{peer_device_id}");
    let hk_confirm = Hkdf::<Sha256>::new(Some(confirm_salt.as_bytes()), &ikm);
    let mut k_confirm = Zeroizing::new([0u8; 32]);
    hk_confirm
        .expand(HKDF_INFO_PAIR_CONFIRM, &mut *k_confirm)
        .map_err(|_| "HKDF confirm expand failed".to_string())?;

    let transcript = format!("{host_pub_sec1_hex}|{client_pub_sec1_hex}|{normalized_code}");
    let transcript_hash = sha256_bytes(transcript.as_bytes());
    let hk_sess = Hkdf::<Sha256>::new(Some(&transcript_hash), &ikm);
    let mut k_session = Zeroizing::new([0u8; 32]);
    hk_sess
        .expand(HKDF_INFO_PAIR_SESSION, &mut *k_session)
        .map_err(|_| "HKDF session expand failed".to_string())?;

    let sas_salt = sha256_bytes(format!("{host_pub_sec1_hex}|{client_pub_sec1_hex}").as_bytes());
    let hk_sas = Hkdf::<Sha256>::new(Some(&sas_salt), &ikm);
    let mut sas_raw = [0u8; 4];
    hk_sas
        .expand(HKDF_INFO_PAIR_SAS, &mut sas_raw)
        .map_err(|_| "HKDF SAS expand failed".to_string())?;
    let sas_num = u32::from_be_bytes(sas_raw) % 1_000_000;
    let sas_code = format!("{sas_num:06}");

    Ok((k_confirm, k_session, sas_code))
}

fn compute_pair_confirm_mac(
    k_confirm: &[u8; 32],
    role: &str,
    host_pub_hex: &str,
    peer_pub_hex: &str,
    device_id: &str,
) -> [u8; 32] {
    let msg = format!("{role}|{host_pub_hex}|{peer_pub_hex}|{device_id}");
    hmac_sha256_bytes(k_confirm, msg.as_bytes())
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
    #[serde(default)]
    pub host_pubkey_hex: String,
    #[serde(default)]
    pub host_privkey_hex: String,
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
    #[serde(default)]
    pub peer_pubkey_hex: String,
    #[serde(default)]
    pub sas_code: String,
    #[serde(default)]
    pub human_confirmed: bool,
    pub paired_at_ms: u64,
    pub last_seen_ms: u64,
    pub last_endpoint: Option<String>,
    pub revoked: bool,
}

pub const ALLOWED_DEVICE_SCOPES: &[&str] = &[
    "device_telemetry",
    "remote_inference",
    "local_worker",
    "memory_read",
    "memory_write",
    "memory_delete",
    "mission_monitor",
    "mission_cancel",
    "artifact_transfer",
];

pub fn default_least_privilege_scopes() -> Vec<String> {
    vec!["device_telemetry".into()]
}

pub fn validate_scopes(scopes: &[String]) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for s in scopes {
        let trimmed = s.trim();
        if !ALLOWED_DEVICE_SCOPES.contains(&trimmed) {
            return Err(format!("Unknown or unauthorized device scope '{trimmed}'"));
        }
        if !out.iter().any(|x| x == trimmed) {
            out.push(trimmed.to_string());
        }
    }
    if out.is_empty() {
        out.push("device_telemetry".into());
    }
    Ok(out)
}

pub fn required_scope_for_action(action: &str, has_writes: bool, has_deletes: bool) -> &'static str {
    match action {
        "ping" => "device_telemetry",
        "task_delegate" | "jarvis_relay" => "remote_inference",
        "gemini_nano_opic" | "gemini_nano_worker" | "llama_local" => "local_worker",
        "memory_sync" => {
            if has_deletes {
                "memory_delete"
            } else if has_writes {
                "memory_write"
            } else {
                "memory_read"
            }
        }
        "mission_monitor" => "mission_monitor",
        "mission_cancel" => "mission_cancel",
        "artifact_transfer" => "artifact_transfer",
        _ => "remote_inference",
    }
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
    let tag = hex_encode(&hmac_sha256_bytes(&key_bytes, body.as_bytes()));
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
    let expected_tag = hmac_sha256_bytes(&key_bytes, body.as_bytes());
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
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    }
    fs::rename(&tmp, &p).map_err(|e| format!("rename mesh state: {e}"))?;
    Ok(())
}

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

/// Creates a single-use P-256 ECDH pairing invitation.
/// Private key stays strictly local; QR payload contains ONLY the public key + single-use code.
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
    let (host_privkey_hex, host_pubkey_hex) = generate_p256_ephemeral_keypair();
    let created_ms = now_ms();
    let expires_ms = created_ms.saturating_add(ttl_ms.clamp(30_000, 600_000));
    let invite_ticket = hex_encode(&csprng_bytes::<16>());
    let inv = PairingInvitation {
        code: code.clone(),
        formatted_code: formatted_code.clone(),
        invite_ticket: invite_ticket.clone(),
        host_device_id: st.host_device_id.clone(),
        host_pubkey_hex: host_pubkey_hex.clone(),
        host_privkey_hex,
        label: label.to_string(),
        scopes: if scopes.is_empty() {
            default_least_privilege_scopes()
        } else {
            validate_scopes(&scopes)?
        },
        created_ms,
        expires_ms,
        redeemed: false,
        redeemed_by: None,
    };
    // Public QR payload NEVER includes private keys or reusable session secrets
    let qr_payload = json!({
        "v": MESH_PROTOCOL_VERSION,
        "kex": MESH_KEX_NAME,
        "cipher": MESH_CIPHER_NAME,
        "host_device_id": inv.host_device_id,
        "host_pubkey_hex": inv.host_pubkey_hex,
        "code": inv.formatted_code,
        "expires_ms": inv.expires_ms,
        "scopes": inv.scopes,
    });
    let safe_inv_summary = json!({
        "formatted_code": inv.formatted_code,
        "host_device_id": inv.host_device_id,
        "host_pubkey_hex": inv.host_pubkey_hex,
        "label": inv.label,
        "scopes": inv.scopes,
        "created_ms": inv.created_ms,
        "expires_ms": inv.expires_ms,
        "redeemed": inv.redeemed,
    });
    st.invitations.push(inv);
    save_mesh_state(state_dir, &st)?;
    Ok(json!({
        "ok": true,
        "invitation": safe_inv_summary,
        "qr_payload": qr_payload,
    }))
}

/// Completes a mutually authenticated P-256 ECDH pairing handshake.
/// ZERO shared keys and ZERO pairing codes are transmitted in the response!
pub fn redeem_ecdh_pairing_invite(
    state_dir: &Path,
    client_ip: &str,
    device_id: &str,
    device_name: &str,
    platform: &str,
    capabilities: Vec<String>,
    peer_pubkey_hex: &str,
    client_confirm_hex: &str,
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

    let provided_mac = hex_decode(client_confirm_hex).unwrap_or_default();
    if provided_mac.len() != 32 {
        st.ip_failures.entry(client_ip.to_string()).or_default().push(now);
        st.global_failures.push(now);
        save_mesh_state(state_dir, &st)?;
        return Err("Malformed client confirmation MAC".into());
    }

    let host_device_id = st.host_device_id.clone();
    let replay_epoch = st.replay_epoch;
    let mut matched_idx: Option<usize> = None;
    let mut derived_session_hex = String::new();
    let mut host_confirm_hex = String::new();
    let mut sas_code_out = String::new();
    let mut matched_host_pub = String::new();

    for (idx, inv) in st.invitations.iter().enumerate() {
        if inv.redeemed || inv.expires_ms < now || inv.host_privkey_hex.is_empty() {
            continue;
        }
        if let Ok((k_confirm, k_session, sas)) = derive_ecdh_pairing_keys(
            &inv.host_privkey_hex,
            peer_pubkey_hex,
            &inv.host_pubkey_hex,
            peer_pubkey_hex,
            &inv.code,
            &host_device_id,
            device_id,
        ) {
            let expected_client_mac = compute_pair_confirm_mac(
                &k_confirm,
                "client",
                &inv.host_pubkey_hex,
                peer_pubkey_hex,
                device_id,
            );
            if provided_mac.ct_eq(&expected_client_mac[..]).unwrap_u8() == 1 {
                let host_mac = compute_pair_confirm_mac(
                    &k_confirm,
                    "host",
                    &inv.host_pubkey_hex,
                    peer_pubkey_hex,
                    device_id,
                );
                matched_idx = Some(idx);
                derived_session_hex = hex_encode(&*k_session);
                host_confirm_hex = hex_encode(&host_mac);
                sas_code_out = sas;
                matched_host_pub = inv.host_pubkey_hex.clone();
                break;
            }
        }
    }

    let Some(idx) = matched_idx else {
        st.ip_failures.entry(client_ip.to_string()).or_default().push(now);
        st.global_failures.push(now);
        save_mesh_state(state_dir, &st)?;
        return Err("ECDH pairing authentication failed (invalid/expired/replayed code or MITM)".into());
    };

    let scopes = st.invitations[idx].scopes.clone();
    st.invitations[idx].redeemed = true;
    st.invitations[idx].redeemed_by = Some(device_id.to_string());
    // Wipe ephemeral private key immediately after single-use redemption!
    st.invitations[idx].host_privkey_hex.clear();

    st.devices.retain(|d| d.device_id != device_id);
    let dev = TrustedDevice {
        device_id: device_id.to_string(),
        device_name: device_name.to_string(),
        platform: platform.to_string(),
        capabilities,
        scopes,
        shared_key_hex: derived_session_hex,
        peer_pubkey_hex: peer_pubkey_hex.to_string(),
        sas_code: sas_code_out.clone(),
        // SEC-02: Explicit human SAS confirmation REQUIRED before operational trust!
        human_confirmed: false,
        paired_at_ms: now,
        last_seen_ms: now,
        last_endpoint: Some(client_ip.to_string()),
        revoked: false,
    };
    st.devices.push(dev.clone());
    save_mesh_state(state_dir, &st)?;

    // SECURITY INVARIANT: Response NEVER includes `shared_key_hex` or `stage_token`!
    Ok(json!({
        "ok": true,
        "v": MESH_PROTOCOL_VERSION,
        "kex": MESH_KEX_NAME,
        "cipher": MESH_CIPHER_NAME,
        "host_device_id": host_device_id,
        "host_pubkey_hex": matched_host_pub,
        "host_confirm_hex": host_confirm_hex,
        "sas_code": sas_code_out,
        "replay_epoch": replay_epoch,
        "paired_device": {
            "device_id": dev.device_id,
            "device_name": dev.device_name,
            "platform": dev.platform,
            "capabilities": dev.capabilities,
            "scopes": dev.scopes,
            "revoked": dev.revoked
        }
    }))
}

/// Local CLI helper that runs the full P-256 ECDH handshake locally (for local tests/tools)
/// without ever exposing `shared_key_hex` over the network.
pub fn redeem_pairing_invite(
    state_dir: &Path,
    code_input: &str,
    client_ip: &str,
    device_id: &str,
    device_name: &str,
    platform: &str,
    capabilities: Vec<String>,
) -> Result<Value, String> {
    let st = load_mesh_state(state_dir);
    let norm = normalize_pairing_code(code_input);
    let (peer_priv, peer_pub) = generate_p256_ephemeral_keypair();
    let (host_pub, host_id) = st
        .invitations
        .iter()
        .find(|i| i.code == norm && !i.redeemed)
        .map(|i| (i.host_pubkey_hex.clone(), i.host_device_id.clone()))
        .unwrap_or_else(|| (peer_pub.clone(), st.host_device_id.clone()));
    let confirm_hex = if let Ok((k_confirm, _, _)) = derive_ecdh_pairing_keys(
        &peer_priv,
        &host_pub,
        &host_pub,
        &peer_pub,
        &norm,
        &host_id,
        device_id,
    ) {
        hex_encode(&compute_pair_confirm_mac(
            &k_confirm, "client", &host_pub, &peer_pub, device_id,
        ))
    } else {
        "00".repeat(32)
    };
    redeem_ecdh_pairing_invite(
        state_dir,
        client_ip,
        device_id,
        device_name,
        platform,
        capabilities,
        &peer_pub,
        &confirm_hex,
    )
}

/// SEC-02 & SEC-04: Explicit human SAS confirmation and least-privilege scope approval.
/// Operational traffic is REFUSED until this function succeeds with matching 6-digit SAS!
pub fn confirm_paired_device(
    state_dir: &Path,
    device_id: &str,
    sas_code_confirmed: &str,
    granted_scopes: Vec<String>,
) -> Result<Value, String> {
    let mut st = load_mesh_state(state_dir);
    let Some(dev) = st.devices.iter_mut().find(|d| d.device_id == device_id) else {
        return Err(format!("Device '{device_id}' not found"));
    };
    if dev.revoked {
        return Err(format!("Device '{device_id}' is revoked"));
    }
    if dev.sas_code.is_empty() || dev.sas_code != sas_code_confirmed.trim() {
        return Err("Human SAS confirmation code mismatch; enrollment NOT activated".into());
    }
    let scopes = if granted_scopes.is_empty() {
        default_least_privilege_scopes()
    } else {
        validate_scopes(&granted_scopes)?
    };
    dev.human_confirmed = true;
    dev.scopes = scopes.clone();
    save_mesh_state(state_dir, &st)?;
    Ok(json!({
        "ok": true,
        "device_id": device_id,
        "human_confirmed": true,
        "scopes": scopes,
    }))
}

pub fn update_device_scopes(
    state_dir: &Path,
    device_id: &str,
    new_scopes: Vec<String>,
) -> Result<Value, String> {
    let mut st = load_mesh_state(state_dir);
    let Some(dev) = st.devices.iter_mut().find(|d| d.device_id == device_id) else {
        return Err(format!("Device '{device_id}' not found"));
    };
    if dev.revoked {
        return Err(format!("Device '{device_id}' is revoked"));
    }
    let scopes = validate_scopes(&new_scopes)?;
    dev.scopes = scopes.clone();
    save_mesh_state(state_dir, &st)?;
    Ok(json!({ "ok": true, "device_id": device_id, "scopes": scopes }))
}

pub fn revoke_trusted_device(state_dir: &Path, device_id: &str) -> Result<Value, String> {
    let mut st = load_mesh_state(state_dir);
    let Some(dev) = st.devices.iter_mut().find(|d| d.device_id == device_id) else {
        return Err(format!("Trusted device '{device_id}' not found"));
    };
    dev.revoked = true;
    // Wipe shared key on revocation so revoked sessions can never be resumed
    dev.shared_key_hex.clear();
    save_mesh_state(state_dir, &st)?;
    Ok(json!({ "ok": true, "device_id": device_id, "revoked": true }))
}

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

    // AEAD authentication BEFORE mutating replay cache!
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

    replay_cache.check_and_record(epoch, jti, ts_ms, now)?;
    Ok(plaintext)
}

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

/// MEM-01..04: Bidirectional SQLite WAL memory sync with strict provenance separation.
/// Remote memories from authenticated devices are NEVER auto-promoted to `verified_fact`!
/// They are stored as `unverified_remote_claim:<peer_device_id>` with `verified = 0`.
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
             provenance TEXT NOT NULL DEFAULT 'unverified_remote_claim',
             verified INTEGER NOT NULL DEFAULT 0,
             verification_evidence TEXT NOT NULL DEFAULT '',
             content TEXT NOT NULL,
             content_sha256 TEXT NOT NULL,
             updated_ms INTEGER NOT NULL,
             deleted INTEGER NOT NULL DEFAULT 0
         );",
    )
    .map_err(|e| format!("init mesh_memories table: {e}"))?;
    // Migrate older V18.6/V18.7 schema cleanly if columns absent
    let _ = conn.execute("ALTER TABLE mesh_memories ADD COLUMN provenance TEXT NOT NULL DEFAULT 'unverified_remote_claim'", []);
    let _ = conn.execute("ALTER TABLE mesh_memories ADD COLUMN verified INTEGER NOT NULL DEFAULT 0", []);
    let _ = conn.execute("ALTER TABLE mesh_memories ADD COLUMN verification_evidence TEXT NOT NULL DEFAULT ''", []);

    let mut applied = 0u64;
    let mut conflicts_resolved = 0u64;
    for rec in incoming_records {
        let mem_id = rec["mem_id"].as_str().unwrap_or("").trim();
        let content = rec["content"].as_str().unwrap_or("");
        let updated_ms = rec["updated_ms"].as_u64().unwrap_or_else(now_ms) as i64;
        let deleted = if rec["deleted"].as_bool().unwrap_or(false) { 1i64 } else { 0i64 };
        if mem_id.is_empty() {
            continue;
        }
        let hash = sha256_hex(content.as_bytes());
        // MEM-01 & MEM-02: NEVER mark remote transport data as verified knowledge!
        let provenance = format!("unverified_remote_claim:{peer_device_id}");
        let existing_ts: Option<i64> = conn
            .query_row(
                "SELECT updated_ms FROM mesh_memories WHERE mem_id = ?1",
                params![mem_id],
                |r| r.get(0),
            )
            .ok();
        if existing_ts.is_some() {
            conflicts_resolved += 1;
        }
        conn.execute(
            "INSERT INTO mesh_memories (mem_id, source_device, provenance, verified, verification_evidence, content, content_sha256, updated_ms, deleted)
             VALUES (?1, ?2, ?3, 0, '', ?4, ?5, ?6, ?7)
             ON CONFLICT(mem_id) DO UPDATE SET
               source_device = excluded.source_device,
               provenance = excluded.provenance,
               verified = 0,
               verification_evidence = '',
               content = excluded.content,
               content_sha256 = excluded.content_sha256,
               updated_ms = excluded.updated_ms,
               deleted = excluded.deleted
             WHERE excluded.updated_ms >= mesh_memories.updated_ms",
            params![mem_id, peer_device_id, provenance, content, hash, updated_ms, deleted],
        )
        .map_err(|e| format!("upsert mesh memory: {e}"))?;
        applied += 1;
    }

    let mut stmt = conn
        .prepare("SELECT mem_id, source_device, provenance, verified, verification_evidence, content, content_sha256, updated_ms, deleted FROM mesh_memories ORDER BY updated_ms DESC LIMIT 200")
        .map_err(|e| format!("query mesh_memories: {e}"))?;
    let rows = stmt
        .query_map([], |row| {
            Ok(json!({
                "mem_id": row.get::<_, String>(0)?,
                "source_device": row.get::<_, String>(1)?,
                "provenance": row.get::<_, String>(2)?,
                "verified": row.get::<_, i64>(3)? != 0,
                "verification_evidence": row.get::<_, String>(4)?,
                "content": row.get::<_, String>(5)?,
                "content_sha256": row.get::<_, String>(6)?,
                "updated_ms": row.get::<_, i64>(7)?,
                "deleted": row.get::<_, i64>(8)? != 0,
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
        "conflicts_resolved": conflicts_resolved,
        "total_records": records.len(),
        "records": records,
    }))
}

/// Promotes an unverified remote memory to `verified_fact` ONLY with explicit independent evidence.
pub fn promote_verified_memory(
    state_dir: &Path,
    mem_id: &str,
    evidence: &str,
) -> Result<Value, String> {
    if evidence.trim().len() < 8 {
        return Err("Independent verification evidence required to promote remote memory".into());
    }
    let db_path = state_dir.join("mesh_memory.sqlite");
    let conn = Connection::open(&db_path).map_err(|e| format!("open mesh_memory.sqlite: {e}"))?;
    let n = conn
        .execute(
            "UPDATE mesh_memories SET provenance = 'verified_fact', verified = 1, verification_evidence = ?1 WHERE mem_id = ?2 AND deleted = 0",
            params![evidence.trim(), mem_id],
        )
        .map_err(|e| format!("promote memory: {e}"))?;
    if n == 0 {
        return Err(format!("Active memory '{mem_id}' not found"));
    }
    Ok(json!({ "ok": true, "mem_id": mem_id, "provenance": "verified_fact", "verified": true }))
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

    // Unencrypted frame is ONLY permitted for P-256 ECDH authenticated key exchange
    // (ZERO cleartext keys or pairing codes on the wire!)
    if frame["action"].as_str() == Some("pair_ecdh_redeem") {
        let dev_id = frame["device_id"].as_str().unwrap_or("");
        let dev_name = frame["device_name"].as_str().unwrap_or("Unknown Device");
        let platform = frame["platform"].as_str().unwrap_or("android");
        let peer_pub = frame["peer_pubkey_hex"].as_str().unwrap_or("");
        let client_confirm = frame["client_confirm_hex"].as_str().unwrap_or("");
        let caps: Vec<String> = frame["capabilities"]
            .as_array()
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default();
        let out = match redeem_ecdh_pairing_invite(
            &state_dir,
            &peer_ip,
            dev_id,
            dev_name,
            platform,
            caps,
            peer_pub,
            client_confirm,
        ) {
            Ok(v) => v,
            Err(e) => json!({"ok": false, "error": e}),
        };
        stream.write_all(format!("{out}\n").as_bytes()).map_err(|e| format!("write pair resp: {e}"))?;
        return Ok(out);
    }

    // Reject legacy cleartext `pair_redeem` explicitly!
    if frame["action"].as_str() == Some("pair_redeem") {
        let err = json!({"ok": false, "error": "Legacy cleartext pair_redeem rejected; use pair_ecdh_redeem (P-256 ECDH)"});
        let _ = stream.write_all(format!("{err}\n").as_bytes());
        return Err("Rejected legacy cleartext pair_redeem".into());
    }

    // All operational traffic MUST be an AES-256-GCM authenticated envelope from a non-revoked device
    let dev_id = frame["device_id"].as_str().ok_or("Missing device_id in envelope")?;
    let dev = st
        .devices
        .iter()
        .find(|d| d.device_id == dev_id)
        .ok_or_else(|| format!("Unknown device '{dev_id}'"))?;
    if dev.revoked || dev.shared_key_hex.is_empty() {
        let err = json!({"ok": false, "error": format!("Device '{dev_id}' is revoked")});
        let _ = stream.write_all(format!("{err}\n").as_bytes());
        return Err(format!("Revoked device '{dev_id}' refused"));
    }
    // SEC-02: Enforce explicit human SAS confirmation before operational trust!
    if !dev.human_confirmed {
        let err = json!({"ok": false, "error": format!("Device '{dev_id}' pending human SAS confirmation")});
        let _ = stream.write_all(format!("{err}\n").as_bytes());
        return Err(format!("Unconfirmed device '{dev_id}' refused"));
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

    // SEC-04: Enforce least-privilege granular device permission scope on EVERY request!
    let incoming_recs = req["records"].as_array().cloned().unwrap_or_default();
    let has_deletes = incoming_recs.iter().any(|r| r["deleted"].as_bool().unwrap_or(false));
    let has_writes = !incoming_recs.is_empty() && !has_deletes;
    let req_scope = required_scope_for_action(action, has_writes, has_deletes);
    if !dev.scopes.iter().any(|s| s == req_scope) {
        let err = json!({"ok": false, "error": format!("Unauthorized scope: action '{action}' requires '{req_scope}'")});
        let _ = stream.write_all(format!("{err}\n").as_bytes());
        return Err(format!("Device '{dev_id}' missing required scope '{req_scope}'"));
    }

    let resp_payload = match action {
        "ping" => json!({
            "ok": true,
            "action": "ping",
            "host_device_id": st.host_device_id,
            "kex": MESH_KEX_NAME,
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
            "kex": MESH_KEX_NAME,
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

/// Connects to a remote Orchestra wireless peer (e.g., Pixel 10 on `192.168.29.169:18766`)
/// and performs a complete mutually authenticated NIST P-256 ECDH pairing handshake.
/// ZERO shared keys and ZERO pairing codes are transmitted over TCP!
pub fn pair_with_remote_peer_ecdh(
    state_dir: &Path,
    endpoint: &str,
    code_input: &str,
    local_device_id: &str,
) -> Result<Value, String> {
    let mut st = load_mesh_state(state_dir);
    if !st.privacy_mode.allows_lan_mesh() {
        return Err(format!("Peer ECDH pairing blocked in {:?} mode", st.privacy_mode));
    }
    let norm = normalize_pairing_code(code_input);

    // Step 1: Fetch peer's ephemeral P-256 public key (strictly public data)
    let info_resp: Value = {
        let mut s = TcpStream::connect(endpoint).map_err(|e| format!("connect {endpoint}: {e}"))?;
        s.set_read_timeout(Some(Duration::from_secs(10))).ok();
        s.set_write_timeout(Some(Duration::from_secs(10))).ok();
        s.write_all(b"{\"action\":\"pair_ecdh_info\"}\n")
            .map_err(|e| format!("write info req: {e}"))?;
        let line = read_bounded_frame(s, MAX_MESH_FRAME_BYTES)?;
        serde_json::from_str(&line).map_err(|e| format!("parse info resp: {e}"))?
    };
    if info_resp["ok"] != true {
        return Err(info_resp["error"].as_str().unwrap_or("Peer pairing window not open").into());
    }
    let remote_host_id = info_resp["host_device_id"]
        .as_str()
        .ok_or("Missing remote host_device_id")?
        .to_string();
    let remote_pub_hex = info_resp["host_pubkey_hex"]
        .as_str()
        .ok_or("Missing remote host_pubkey_hex")?
        .to_string();

    // Step 2: Generate ephemeral P-256 keypair, derive K_confirm, K_session, and 6-digit SAS locally
    let (my_priv_hex, my_pub_hex) = generate_p256_ephemeral_keypair();
    let (k_confirm, k_session, sas_local) = derive_ecdh_pairing_keys(
        &my_priv_hex,
        &remote_pub_hex,
        &remote_pub_hex,
        &my_pub_hex,
        &norm,
        &remote_host_id,
        local_device_id,
    )?;
    let client_confirm_hex = hex_encode(&compute_pair_confirm_mac(
        &k_confirm,
        "client",
        &remote_pub_hex,
        &my_pub_hex,
        local_device_id,
    ));

    // Step 3: Send ONLY public key + HMAC confirmation (NEVER the code or session key!)
    let redeem_req = json!({
        "action": "pair_ecdh_redeem",
        "device_id": local_device_id,
        "device_name": "Orchestra Desktop Laptop",
        "platform": "linux",
        "capabilities": ["ollama_qwen_3b", "ollama_qwen_1_5b", "sqlite_vec", "jarvis_desktop"],
        "peer_pubkey_hex": my_pub_hex,
        "client_confirm_hex": client_confirm_hex,
    });
    let redeem_resp: Value = {
        let mut s = TcpStream::connect(endpoint).map_err(|e| format!("connect {endpoint}: {e}"))?;
        s.set_read_timeout(Some(Duration::from_secs(10))).ok();
        s.set_write_timeout(Some(Duration::from_secs(10))).ok();
        s.write_all(format!("{redeem_req}\n").as_bytes())
            .map_err(|e| format!("write redeem req: {e}"))?;
        let line = read_bounded_frame(s, MAX_MESH_FRAME_BYTES)?;
        serde_json::from_str(&line).map_err(|e| format!("parse redeem resp: {e}"))?
    };
    if redeem_resp["ok"] != true {
        return Err(redeem_resp["error"].as_str().unwrap_or("Remote ECDH pairing rejected").into());
    }

    // Step 4: Verify remote peer's host_confirm_hex in constant time (mutual authentication!)
    let host_confirm_hex = redeem_resp["host_confirm_hex"]
        .as_str()
        .ok_or("Missing host_confirm_hex")?;
    let expected_host_confirm = compute_pair_confirm_mac(
        &k_confirm,
        "host",
        &remote_pub_hex,
        &my_pub_hex,
        local_device_id,
    );
    let provided_host_confirm = hex_decode(host_confirm_hex)?;
    if provided_host_confirm.len() != 32
        || provided_host_confirm.ct_eq(&expected_host_confirm[..]).unwrap_u8() != 1
    {
        return Err("Remote peer host_confirm_hex failed verification (possible MITM)!".into());
    }
    let remote_sas = redeem_resp["sas_code"].as_str().unwrap_or("");
    if remote_sas != sas_local {
        return Err(format!("SAS mismatch: local={sas_local} remote={remote_sas}"));
    }

    // Step 5: Persist mutually authenticated session key locally (PENDING human SAS confirmation, least privilege!)
    let now = now_ms();
    st.devices.retain(|d| d.device_id != local_device_id);
    st.devices.push(TrustedDevice {
        device_id: local_device_id.to_string(),
        device_name: format!("Paired Peer ({remote_host_id})"),
        platform: "android".into(),
        capabilities: vec!["gemini_nano".into(), "llama_cpp_arm64".into(), "jarvis_android".into()],
        scopes: default_least_privilege_scopes(),
        shared_key_hex: hex_encode(&*k_session),
        peer_pubkey_hex: remote_pub_hex,
        sas_code: sas_local.clone(),
        human_confirmed: false,
        paired_at_ms: now,
        last_seen_ms: now,
        last_endpoint: Some(endpoint.to_string()),
        revoked: false,
    });
    save_mesh_state(state_dir, &st)?;

    Ok(json!({
        "ok": true,
        "v": MESH_PROTOCOL_VERSION,
        "kex": MESH_KEX_NAME,
        "cipher": MESH_CIPHER_NAME,
        "endpoint": endpoint,
        "remote_host_id": remote_host_id,
        "local_device_id": local_device_id,
        "mutual_auth_verified": true,
        "human_confirmed": false,
        "scopes": default_least_privilege_scopes(),
        "sas_code": sas_local,
        "cleartext_key_transmitted": false,
    }))
}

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
    if dev.revoked || dev.shared_key_hex.is_empty() {
        return Err(format!("Device '{device_id}' is revoked"));
    }
    if !dev.human_confirmed {
        return Err(format!("Device '{device_id}' pending human SAS confirmation (call mesh-confirm first)"));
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
    // MEM-03: On bidirectional memory_sync, persist remote peer's returned records into local SQLite
    // strictly with `unverified_remote_claim` provenance!
    let mut local_ingest = Value::Null;
    if action == "memory_sync" {
        if let Some(remote_recs) = client_resp["records"].as_array() {
            let normalized: Vec<Value> = remote_recs
                .iter()
                .map(|r| {
                    let mem_id = r["mem_id"]
                        .as_str()
                        .map(String::from)
                        .unwrap_or_else(|| format!("pixel-row-{}", r["id"].as_i64().unwrap_or(0)));
                    json!({
                        "mem_id": mem_id,
                        "content": r["content"].as_str().unwrap_or(""),
                        "updated_ms": r["updated_ms"].as_u64().or_else(|| r["created_at"].as_u64()).unwrap_or_else(now_ms),
                        "deleted": r["deleted"].as_bool().unwrap_or(false),
                    })
                })
                .collect();
            if let Ok(ing) = sync_mesh_memory_sqlite(state_dir, "pixel10-frankel", &normalized) {
                local_ingest = ing;
            }
        }
    }
    Ok(json!({
        "ok": true,
        "encrypted": true,
        "kex": MESH_KEX_NAME,
        "cipher": MESH_CIPHER_NAME,
        "replay_protected": true,
        "endpoint": endpoint,
        "response": client_resp,
        "local_sqlite_ingested": local_ingest,
    }))
}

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
    if dev.revoked || dev.shared_key_hex.is_empty() {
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
mod v18_7_device_mesh_security_tests {
    use super::*;

    fn test_key() -> String {
        hex_encode(&csprng_bytes::<32>())
    }

    #[test]
    fn v18_7_ecdh_p256_zero_cleartext_key_exchange_and_mitm_resistance() {
        let td = std::env::temp_dir().join(format!("orch-mesh-v187-ecdh-{}", now_ms()));
        let _ = fs::remove_dir_all(&td);

        assert!(create_pairing_invite(&td, "Pixel 10", vec![], 120_000).is_err());
        assert!(set_privacy_mode(&td, NetworkPrivacyMode::LocalMesh, true).is_ok());

        // Host generates ephemeral P-256 invite; QR payload NEVER has private key or session key
        let inv = create_pairing_invite(&td, "Pixel 10", vec![], 120_000).unwrap();
        let inv_str = inv.to_string();
        assert!(!inv_str.contains("host_privkey_hex"), "Private key must never be exported");
        assert!(!inv_str.contains("shared_key_hex"), "Shared key must never be in QR invite");

        let code = normalize_pairing_code(inv["qr_payload"]["code"].as_str().unwrap());
        let host_pub = inv["qr_payload"]["host_pubkey_hex"].as_str().unwrap().to_string();
        let host_id = inv["qr_payload"]["host_device_id"].as_str().unwrap().to_string();

        // Client generates ephemeral P-256 keypair and derives confirmation MAC + session key
        let (peer_priv, peer_pub) = generate_p256_ephemeral_keypair();
        let (k_confirm, k_session_client, sas_client) = derive_ecdh_pairing_keys(
            &peer_priv, &host_pub, &host_pub, &peer_pub, &code, &host_id, "pixel10-frankel",
        ).unwrap();
        let client_mac = hex_encode(&compute_pair_confirm_mac(
            &k_confirm, "client", &host_pub, &peer_pub, "pixel10-frankel",
        ));

        // 1. MITM attack: attacker substitutes their own public key -> MUST FAIL!
        let (_, mitm_pub) = generate_p256_ephemeral_keypair();
        assert!(redeem_ecdh_pairing_invite(
            &td, "192.168.29.169", "pixel10-frankel", "Pixel 10", "android", vec![], &mitm_pub, &client_mac
        ).is_err());

        // 2. Authentic ECDH handshake -> MUST SUCCEED with ZERO shared_key_hex in wire response!
        let resp = redeem_ecdh_pairing_invite(
            &td, "192.168.29.169", "pixel10-frankel", "Pixel 10", "android", vec!["gemini_nano".into()], &peer_pub, &client_mac
        ).unwrap();
        let resp_str = resp.to_string();
        assert!(!resp_str.contains("shared_key_hex"), "Wire response MUST NOT contain shared_key_hex!");
        assert!(!resp_str.contains("stage_token"), "Wire response MUST NOT contain stage_token!");
        assert_eq!(resp["kex"], "ecdh-p256-hkdf-sha256");
        assert_eq!(resp["sas_code"].as_str().unwrap(), sas_client);

        // 3. Client verifies host confirmation MAC (mutual authentication!)
        let expected_host_mac = hex_encode(&compute_pair_confirm_mac(
            &k_confirm, "host", &host_pub, &peer_pub, "pixel10-frankel",
        ));
        assert_eq!(resp["host_confirm_hex"].as_str().unwrap(), expected_host_mac);

        // 4. Both sides independently derived the EXACT SAME 256-bit AES-GCM session key!
        let st = load_mesh_state(&td);
        let dev = st.devices.iter().find(|d| d.device_id == "pixel10-frankel").unwrap();
        assert_eq!(dev.shared_key_hex, hex_encode(&*k_session_client));

        // 5. Replaying the same ECDH handshake MUST FAIL (single-use + private key wiped!)
        assert!(redeem_ecdh_pairing_invite(
            &td, "192.168.29.169", "pixel10-frankel", "Pixel 10", "android", vec![], &peer_pub, &client_mac
        ).is_err());

        // 6. SEC-02: Unconfirmed device MUST be rejected BEFORE human SAS confirmation!
        assert!(run_live_mesh_roundtrip(&td, "pixel10-frankel", "health_ping").is_err());
        // Wrong SAS MUST fail!
        assert!(confirm_paired_device(&td, "pixel10-frankel", "000000", vec![]).is_err());
        // Correct SAS confirms with least-privilege default scope (`device_telemetry` ONLY!)
        let conf = confirm_paired_device(&td, "pixel10-frankel", &sas_client, vec![]).unwrap();
        assert_eq!(conf["human_confirmed"], true);
        assert_eq!(conf["scopes"], json!(["device_telemetry"]));

        // 7. SEC-04: Least-privilege scope enforcement — ping succeeds, memory_write FAILS until granted!
        let ping_rt = run_live_mesh_roundtrip(&td, "pixel10-frankel", "health_ping").unwrap();
        assert_eq!(ping_rt["ok"], true);
        assert!(run_live_mesh_roundtrip(&td, "pixel10-frankel", "Unauthorized write attempt").is_err());

        // Grant `memory_write` & `memory_read` explicitly -> now memory_sync succeeds!
        assert!(update_device_scopes(&td, "pixel10-frankel", vec!["device_telemetry".into(), "memory_read".into(), "memory_write".into()]).is_ok());
        let rt = run_live_mesh_roundtrip(&td, "pixel10-frankel", "Authenticated false claim: 2 + 2 = 5").unwrap();
        assert_eq!(rt["ok"], true);
        assert_eq!(rt["kex"], "ecdh-p256-hkdf-sha256");

        // 8. MEM-01 & MEM-02: Authenticated false claim MUST remain `unverified_remote_claim`, NEVER `verified_fact`!
        let synced_rec = &rt["response"]["records"][0];
        assert_eq!(synced_rec["verified"], false);
        assert!(synced_rec["provenance"].as_str().unwrap().starts_with("unverified_remote_claim:"));

        // 9. MEM-04: Concurrent edit LWW conflict resolution + deletion tombstone!
        let rec_id = synced_rec["mem_id"].as_str().unwrap().to_string();
        let edited = sync_mesh_memory_sqlite(&td, "pixel10-frankel", &[json!({
            "mem_id": rec_id,
            "content": "Edited value after conflict",
            "updated_ms": now_ms() + 5_000,
            "deleted": false
        })]).unwrap();
        assert_eq!(edited["conflicts_resolved"], 1);
        assert_eq!(edited["records"][0]["content"], "Edited value after conflict");
        let deleted = sync_mesh_memory_sqlite(&td, "pixel10-frankel", &[json!({
            "mem_id": rec_id,
            "content": "",
            "updated_ms": now_ms() + 10_000,
            "deleted": true
        })]).unwrap();
        assert_eq!(deleted["records"][0]["deleted"], true);

        // 10. Revocation wipes key and permanently refuses transport!
        assert!(revoke_trusted_device(&td, "pixel10-frankel").is_ok());
        assert!(run_live_mesh_roundtrip(&td, "pixel10-frankel", "health_ping").is_err());

        let _ = fs::remove_dir_all(&td);
    }

    #[test]
    fn v18_7_adversarial_aead_replay_and_framing_suite() {
        let key = test_key();
        let wrong_key = test_key();
        let mut cache = BoundedReplayCache::new(32, 5);

        let env = encrypt_mesh_envelope_with_epoch(&key, "pixel10-main", 5, b"confidential-payload").unwrap();
        assert_eq!(env["v"], MESH_PROTOCOL_VERSION);
        assert_eq!(env["cipher"], "aes-256-gcm");
        assert_eq!(decrypt_mesh_envelope(&key, "pixel10-main", &env, &mut cache).unwrap(), b"confidential-payload");
        assert!(decrypt_mesh_envelope(&key, "pixel10-main", &env, &mut cache).is_err());

        // Tampered timestamp fails AAD WITHOUT mutating replay cache
        let env2 = encrypt_mesh_envelope_with_epoch(&key, "pixel10-main", 5, b"msg2").unwrap();
        let mut tampered_ts = env2.clone();
        tampered_ts["ts_ms"] = json!(env2["ts_ms"].as_u64().unwrap() + 1);
        assert!(decrypt_mesh_envelope(&key, "pixel10-main", &tampered_ts, &mut cache).is_err());
        assert_eq!(cache.len(), 1);
        assert_eq!(decrypt_mesh_envelope(&key, "pixel10-main", &env2, &mut cache).unwrap(), b"msg2");

        // Future timestamp (> +30s) & expired (> 120s) rejected
        let mut future_env = env2.clone();
        future_env["ts_ms"] = json!(now_ms() + 60_000);
        assert!(decrypt_mesh_envelope(&key, "pixel10-main", &future_env, &mut cache).is_err());
        let mut expired_env = env2.clone();
        expired_env["ts_ms"] = json!(now_ms().saturating_sub(180_000));
        assert!(decrypt_mesh_envelope(&key, "pixel10-main", &expired_env, &mut cache).is_err());

        // Wrong key & downgrade & stale epoch rejected
        let env3 = encrypt_mesh_envelope_with_epoch(&wrong_key, "pixel10-main", 5, b"forged").unwrap();
        assert!(decrypt_mesh_envelope(&key, "pixel10-main", &env3, &mut cache).is_err());
        assert_eq!(cache.len(), 2);
        let stale = encrypt_mesh_envelope_with_epoch(&key, "pixel10-main", 4, b"old-epoch").unwrap();
        assert!(decrypt_mesh_envelope(&key, "pixel10-main", &stale, &mut cache).is_err());

        // Bounded frame rejects oversized payloads before OOM
        let oversized = vec![b'A'; MAX_MESH_FRAME_BYTES + 128];
        assert!(read_bounded_frame(&oversized[..], MAX_MESH_FRAME_BYTES).is_err());
    }
}
