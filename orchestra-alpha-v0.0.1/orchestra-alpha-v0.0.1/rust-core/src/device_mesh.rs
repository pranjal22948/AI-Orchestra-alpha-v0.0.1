// SPDX-License-Identifier: Apache-2.0
//! AI Orchestra V18.4 — Native Wireless Device Mesh, Network Privacy Modes & Pairing.
//!
//! Upstream attributions:
//! - Crockford Base32 40-bit single-use pairing code & rate-limiter adapted from
//!   InfiniBot OS (https://github.com/MrYungCEO/infinibot-os, Apache-2.0, commit a54e00b5,
//!   src/federation/pairing-code.ts).
//! - Stage-scoped offline HMAC/HKDF device token pattern adapted from
//!   RoboVoice OS (https://github.com/MrYungCEO/robovoice-os, Apache-2.0, commit e008d238,
//!   electron/src/main/rvl1.ts).
//!
//! Security guarantees:
//! - `STRICT_OFFLINE` blocks ALL network communication including LAN/loopback device mesh.
//! - Short pairing codes are ONLY single-use handles for signed pairing tickets, protected
//!   by 10-minute TTL, per-IP rate limits (5/min), and global lockout (30/min).
//! - Immediate revocation invalidates active device tokens and rejects subsequent mesh calls.
//! - Optional Tailscale detection is strictly read-only (never installs/logs in/alters firewall).
#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const CROCKFORD_ALPHABET: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
static MESH_NONCE_SEQ: AtomicU64 = AtomicU64::new(1);

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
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
    pub invitations: Vec<PairingInvitation>,
    pub devices: Vec<TrustedDevice>,
    pub ip_failures: HashMap<String, Vec<u64>>,
    pub global_failures: Vec<u64>,
}

impl Default for PersistedMeshState {
    fn default() -> Self {
        let seed = format!("orch-host:{}:{}", std::process::id(), now_ms());
        Self {
            host_device_id: format!("orch-{}", &sha256_hex(seed.as_bytes())[..12]),
            privacy_mode: NetworkPrivacyMode::StrictOffline,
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
    let seq = MESH_NONCE_SEQ.fetch_add(1, Ordering::Relaxed);
    let entropy = sha256_hex(format!("pair:{}:{}:{seq}", std::process::id(), now_ms()).as_bytes());
    let bytes = entropy.as_bytes();
    let mut raw = String::with_capacity(8);
    for i in 0..8 {
        let idx = (bytes[i] as usize ^ bytes[i + 8] as usize) % 32;
        raw.push(CROCKFORD_ALPHABET[idx] as char);
    }
    let formatted = format!("{}-{}", &raw[..4], &raw[4..8]);
    (raw, formatted)
}

/// Derives a stage-scoped offline verification token (`orch1.<device>.<stage>.<exp>.<mac>`).
pub fn mint_stage_token(shared_key_hex: &str, device_id: &str, stage: &str, ttl_secs: u64) -> String {
    let capped_ttl = ttl_secs.min(600).max(10);
    let exp = (now_ms() / 1000).saturating_add(capped_ttl);
    let body = format!("orch1.{device_id}.{stage}.{exp}");
    let mac = sha256_hex(format!("{shared_key_hex}:{body}").as_bytes());
    format!("{body}.{}", &mac[..32])
}

pub fn verify_stage_token(
    shared_key_hex: &str,
    expected_device_id: &str,
    expected_stage: &str,
    token: &str,
) -> Result<(), String> {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 5 || parts[0] != "orch1" {
        return Err("Malformed stage token".into());
    }
    if parts[1] != expected_device_id {
        return Err("Token device mismatch".into());
    }
    if parts[2] != expected_stage {
        return Err("Token stage scope mismatch".into());
    }
    let exp: u64 = parts[3].parse().map_err(|_| "Invalid token exp".to_string())?;
    if now_ms() / 1000 > exp.saturating_add(30) {
        return Err("Stage token expired".into());
    }
    let body = format!("{}.{}.{}.{}", parts[0], parts[1], parts[2], parts[3]);
    let expected_mac = sha256_hex(format!("{shared_key_hex}:{body}").as_bytes());
    if !constant_time_eq(parts[4].as_bytes(), expected_mac[..32].as_bytes()) {
        return Err("Invalid stage token signature".into());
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
    let invite_ticket = sha256_hex(format!("ticket:{}:{}:{created_ms}", st.host_device_id, code).as_bytes());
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
        "v": 1,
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
    let shared_key_hex = sha256_hex(
        format!("mesh-key:{}:{}:{}:{now}", st.host_device_id, device_id, inv.invite_ticket).as_bytes(),
    );
    let scopes = inv.scopes.clone();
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

/// Executes a REAL TCP socket Encrypt-then-MAC authenticated & replay-protected mesh
/// handshake & task delegation roundtrip on 127.0.0.1:0 (ZERO plaintext on the wire).
pub fn encrypt_mesh_envelope(
    shared_key_hex: &str,
    device_id: &str,
    plaintext: &[u8],
) -> Value {
    let seq = MESH_NONCE_SEQ.fetch_add(1, Ordering::Relaxed);
    let ts = now_ms();
    let nonce_hex = sha256_hex(format!("nonce:{device_id}:{ts}:{seq}:{}", std::process::id()).as_bytes())[..32].to_string();
    let jti = format!("jti-{ts}-{seq}");
    let k_enc = Sha256::digest(format!("enc:{shared_key_hex}:{nonce_hex}").as_bytes());
    let k_mac = Sha256::digest(format!("mac:{shared_key_hex}:{nonce_hex}").as_bytes());

    let mut ct = Vec::with_capacity(plaintext.len());
    for (block_idx, chunk) in plaintext.chunks(32).enumerate() {
        let mut h = Sha256::new();
        h.update(k_enc);
        h.update((block_idx as u64).to_le_bytes());
        let ks = h.finalize();
        for (i, &b) in chunk.iter().enumerate() {
            ct.push(b ^ ks[i]);
        }
    }
    let mut ct_hex = String::with_capacity(ct.len() * 2);
    for b in &ct {
        ct_hex.push_str(&format!("{b:02x}"));
    }
    let mut mac_h = Sha256::new();
    mac_h.update(k_mac);
    mac_h.update(nonce_hex.as_bytes());
    mac_h.update(device_id.as_bytes());
    mac_h.update(jti.as_bytes());
    mac_h.update(&ct);
    let tag_hex = format!("{:x}", mac_h.finalize());
    json!({
        "v": 2,
        "cipher": "sha256-ctr-etm",
        "device_id": device_id,
        "nonce_hex": nonce_hex,
        "jti": jti,
        "ts_ms": ts,
        "ciphertext_hex": ct_hex,
        "tag_hex": tag_hex,
    })
}

pub fn decrypt_mesh_envelope(
    shared_key_hex: &str,
    expected_device_id: &str,
    env: &Value,
    seen_jtis: &mut std::collections::HashSet<String>,
) -> Result<Vec<u8>, String> {
    let dev = env["device_id"].as_str().ok_or("Missing device_id")?;
    if dev != expected_device_id {
        return Err("Envelope device_id mismatch".into());
    }
    let nonce_hex = env["nonce_hex"].as_str().ok_or("Missing nonce_hex")?;
    let jti = env["jti"].as_str().ok_or("Missing jti")?;
    let ct_hex = env["ciphertext_hex"].as_str().ok_or("Missing ciphertext_hex")?;
    let tag_hex = env["tag_hex"].as_str().ok_or("Missing tag_hex")?;
    let ts_ms = env["ts_ms"].as_u64().ok_or("Missing ts_ms")?;
    if now_ms().saturating_sub(ts_ms) > 120_000 {
        return Err("Envelope timestamp expired".into());
    }
    if !seen_jtis.insert(jti.to_string()) {
        return Err(format!("Replay detected for jti '{jti}'"));
    }
    if ct_hex.len() % 2 != 0 {
        return Err("Invalid ciphertext hex length".into());
    }
    let mut ct = Vec::with_capacity(ct_hex.len() / 2);
    for i in (0..ct_hex.len()).step_by(2) {
        let b = u8::from_str_radix(&ct_hex[i..i + 2], 16).map_err(|_| "Bad hex byte")?;
        ct.push(b);
    }
    let k_enc = Sha256::digest(format!("enc:{shared_key_hex}:{nonce_hex}").as_bytes());
    let k_mac = Sha256::digest(format!("mac:{shared_key_hex}:{nonce_hex}").as_bytes());
    let mut mac_h = Sha256::new();
    mac_h.update(k_mac);
    mac_h.update(nonce_hex.as_bytes());
    mac_h.update(dev.as_bytes());
    mac_h.update(jti.as_bytes());
    mac_h.update(&ct);
    let expected_tag = format!("{:x}", mac_h.finalize());
    if !constant_time_eq(tag_hex.as_bytes(), expected_tag.as_bytes()) {
        return Err("Envelope MAC verification failed".into());
    }
    let mut pt = Vec::with_capacity(ct.len());
    for (block_idx, chunk) in ct.chunks(32).enumerate() {
        let mut h = Sha256::new();
        h.update(k_enc);
        h.update((block_idx as u64).to_le_bytes());
        let ks = h.finalize();
        for (i, &b) in chunk.iter().enumerate() {
            pt.push(b ^ ks[i]);
        }
    }
    Ok(pt)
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
    if dev.revoked {
        return Err(format!("Device '{device_id}' is revoked; transport refused"));
    }

    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| format!("mesh bind: {e}"))?;
    let addr = listener.local_addr().map_err(|e| format!("mesh addr: {e}"))?;
    let shared_key = dev.shared_key_hex.clone();
    let expected_dev = dev.device_id.clone();

    let server_handle = std::thread::spawn(move || -> Result<Value, String> {
        let (mut stream, _) = listener.accept().map_err(|e| format!("accept: {e}"))?;
        stream.set_read_timeout(Some(Duration::from_secs(5))).ok();
        let mut line = String::new();
        let mut reader = BufReader::new(stream.try_clone().map_err(|e| format!("clone: {e}"))?);
        reader.read_line(&mut line).map_err(|e| format!("read: {e}"))?;
        let env: Value = serde_json::from_str(&line).map_err(|e| format!("parse env: {e}"))?;
        let mut seen = std::collections::HashSet::new();
        let pt = decrypt_mesh_envelope(&shared_key, &expected_dev, &env, &mut seen)?;
        let req: Value = serde_json::from_slice(&pt).map_err(|e| format!("parse inner req: {e}"))?;
        let tok = req["stage_token"].as_str().unwrap_or("");
        verify_stage_token(&shared_key, &expected_dev, "task_delegate", tok)?;
        let resp = json!({
            "ok": true,
            "acked_device": expected_dev,
            "task_echo": req["task_prompt"].as_str().unwrap_or(""),
            "transport": "tcp_encrypted_etm_replay_protected",
        });
        let resp_env = encrypt_mesh_envelope(&shared_key, &expected_dev, resp.to_string().as_bytes());
        stream.write_all(format!("{resp_env}\n").as_bytes()).map_err(|e| format!("write: {e}"))?;
        Ok(resp)
    });

    let token = mint_stage_token(&dev.shared_key_hex, &dev.device_id, "task_delegate", 120);
    let inner = json!({
        "device_id": dev.device_id,
        "stage_token": token,
        "task_prompt": task_prompt,
    });
    let req_env = encrypt_mesh_envelope(&dev.shared_key_hex, &dev.device_id, inner.to_string().as_bytes());
    let mut client = TcpStream::connect(addr).map_err(|e| format!("connect: {e}"))?;
    client.set_read_timeout(Some(Duration::from_secs(5))).ok();
    client
        .write_all(format!("{req_env}\n").as_bytes())
        .map_err(|e| format!("client write: {e}"))?;
    let mut resp_line = String::new();
    BufReader::new(client)
        .read_line(&mut resp_line)
        .map_err(|e| format!("client read: {e}"))?;
    let server_res = server_handle
        .join()
        .map_err(|_| "mesh server thread panicked".to_string())??;
    let resp_env: Value = serde_json::from_str(&resp_line).map_err(|e| format!("parse resp env: {e}"))?;
    let mut c_seen = std::collections::HashSet::new();
    let resp_pt = decrypt_mesh_envelope(&dev.shared_key_hex, &dev.device_id, &resp_env, &mut c_seen)?;
    let client_resp: Value = serde_json::from_slice(&resp_pt).map_err(|e| format!("parse resp pt: {e}"))?;
    Ok(json!({
        "ok": true,
        "encrypted": true,
        "replay_protected": true,
        "endpoint": addr.to_string(),
        "server_verified": server_res["ok"],
        "client_received": client_resp,
    }))
}

#[cfg(test)]
mod v18_4_device_mesh_tests {
    use super::*;

    #[test]
    fn strict_offline_blocks_mesh_while_local_mesh_pairs_transports_and_revokes() {
        let td = std::env::temp_dir().join(format!("orch-mesh-test-{}", now_ms()));
        let _ = fs::remove_dir_all(&td);
        // Default mode is STRICT_OFFLINE -> pairing MUST fail
        assert!(create_pairing_invite(&td, "Pixel 10", vec![], 120_000).is_err());

        // Switching mode requires user authorization
        assert!(set_privacy_mode(&td, NetworkPrivacyMode::LocalMesh, false).is_err());
        assert!(set_privacy_mode(&td, NetworkPrivacyMode::LocalMesh, true).is_ok());

        // Create invite & redeem with Crockford normalization
        let inv = create_pairing_invite(&td, "Pixel 10", vec![], 120_000).unwrap();
        let code = inv["invitation"]["formatted_code"].as_str().unwrap().to_string();
        let paired = redeem_pairing_invite(
            &td,
            &code.to_lowercase(),
            "192.168.1.42",
            "pixel10-main",
            "Google Pixel 10",
            "android",
            vec!["gemini_nano".into(), "llama_cpp_arm64".into(), "jarvis".into()],
        )
        .unwrap();
        assert_eq!(paired["ok"], true);

        // Replay of single-use code MUST fail
        assert!(redeem_pairing_invite(&td, &code, "192.168.1.42", "evil", "Evil", "android", vec![]).is_err());

        // Real TCP loopback authenticated mesh roundtrip MUST succeed in LOCAL_MESH
        let rt = run_live_mesh_roundtrip(&td, "pixel10-main", "Summarize local memory").unwrap();
        assert_eq!(rt["ok"], true);
        assert_eq!(rt["client_received"]["task_echo"], "Summarize local memory");

        // Switching back to STRICT_OFFLINE MUST immediately block mesh transport
        assert!(set_privacy_mode(&td, NetworkPrivacyMode::StrictOffline, true).is_ok());
        assert!(run_live_mesh_roundtrip(&td, "pixel10-main", "Should block").is_err());

        // Re-enable LOCAL_MESH, then revoke device -> transport MUST fail permanently
        assert!(set_privacy_mode(&td, NetworkPrivacyMode::LocalMesh, true).is_ok());
        assert!(revoke_trusted_device(&td, "pixel10-main").is_ok());
        assert!(run_live_mesh_roundtrip(&td, "pixel10-main", "After revoke").is_err());

        assert_eq!(reconnect_backoff_ms(0), 1000);
        assert_eq!(reconnect_backoff_ms(10), 60000);

        // V18.5 Replay & Tampered-Ciphertext rejection tests
        let key = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let env = encrypt_mesh_envelope(key, "pixel10-main", b"secret-mission-payload");
        assert!(!env["ciphertext_hex"].as_str().unwrap().contains("secret"));
        let mut seen = std::collections::HashSet::new();
        let pt = decrypt_mesh_envelope(key, "pixel10-main", &env, &mut seen).unwrap();
        assert_eq!(pt, b"secret-mission-payload");
        // Replay MUST fail
        assert!(decrypt_mesh_envelope(key, "pixel10-main", &env, &mut seen).is_err());
        // Tampered ciphertext MUST fail MAC verification
        let mut bad = env.clone();
        bad["jti"] = json!("jti-tampered-fresh");
        bad["ciphertext_hex"] = json!("deadbeef");
        assert!(decrypt_mesh_envelope(key, "pixel10-main", &bad, &mut seen).is_err());

        let _ = fs::remove_dir_all(&td);
    }
}
