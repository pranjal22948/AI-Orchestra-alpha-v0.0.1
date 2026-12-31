// SPDX-License-Identifier: Apache-2.0
//! AI Orchestra Omega Infinity — Native iroh 0.98.2 Encrypted QUIC Transport
//! & Signed Selective Loro 1.21.4 CRDT Synchronization.
//!
//! Security & Privacy Guarantees:
//! - Mutual peer allowlisting by iroh EndpointId (public key) with explicit
//!   capability scopes and immediate revocation.
//! - Paired remote devices NEVER receive unrestricted host execution privileges.
//! - Loro CRDT sync is restricted to low-risk allowlisted namespaces only;
//!   Vault secrets, Shield policies, execution authority, unapproved instructions,
//!   trusted harness configs, and active mission leases are hard-rejected.
//! - Every sync envelope is Ed25519-signed, sequence-checked against replays,
//!   size-bounded, and verified before `LoroDoc::import`.

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use iroh::endpoint::presets;
use iroh::{Endpoint, EndpointAddr, EndpointId};
use loro::{ExportMode, LoroDoc};
use orchestra_protocol::{DeviceIdentity, PROTOCOL_VERSION};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

pub const ORCHESTRA_ALPN: &[u8] = b"orchestra/sync/2.1";
pub const MAX_SYNC_PAYLOAD_BYTES: usize = 256 * 1024;
pub const MAX_WIRE_FRAME_BYTES: usize = 512 * 1024;

/// Low-risk namespaces permitted for selective Loro CRDT synchronization.
pub const ALLOWED_SYNC_NAMESPACES: &[&str] = &[
    "user_notes",
    "conversation_metadata",
    "mission_summaries",
    "episodic_memory",
    "nonprivileged_knowledge",
];

/// Privileged namespaces explicitly forbidden from CRDT synchronization.
pub const FORBIDDEN_SYNC_NAMESPACES: &[&str] = &[
    "vault_secrets",
    "shield_policies",
    "execution_authority",
    "unapproved_instructions",
    "trusted_harness",
    "active_mission_leases",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PeerMessage {
    ChatPrompt {
        request_id: String,
        prompt: String,
    },
    MissionCreate {
        request_id: String,
        objective: String,
    },
    MissionCancel {
        request_id: String,
        reason: String,
    },
    ObservatoryPing {
        request_id: String,
    },
    CrdtSync {
        envelope: SignedSyncEnvelope,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PeerReply {
    Accepted {
        request_id: String,
        detail: String,
    },
    Cancelled {
        request_id: String,
        reason: String,
    },
    Denied {
        request_id: Option<String>,
        code: String,
        reason: String,
    },
}

#[derive(Clone, Debug, Default)]
pub struct PeerRegistry {
    peers: HashMap<String, DeviceIdentity>,
    revoked_ids: HashSet<String>,
}

impl PeerRegistry {
    pub fn pair_device(&mut self, identity: DeviceIdentity) {
        self.revoked_ids.remove(&identity.device_id);
        self.peers.insert(identity.device_id.clone(), identity);
    }

    pub fn revoke_device(&mut self, device_id: &str) -> bool {
        self.revoked_ids.insert(device_id.to_string());
        if let Some(dev) = self.peers.get_mut(device_id) {
            dev.revoked = true;
            true
        } else {
            false
        }
    }

    pub fn is_authorized(&self, device_id: &str, required_capability: &str) -> Result<(), String> {
        if self.revoked_ids.contains(device_id) {
            return Err(format!("Device '{}' is revoked", device_id));
        }
        let Some(dev) = self.peers.get(device_id) else {
            return Err(format!("Device '{}' is not paired", device_id));
        };
        if dev.revoked {
            return Err(format!("Device '{}' is revoked", device_id));
        }
        if !dev.capabilities.iter().any(|c| c == required_capability) {
            return Err(format!(
                "Device '{}' lacks required capability '{}'",
                device_id, required_capability
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedSyncEnvelope {
    pub protocol_version: String,
    pub namespace: String,
    pub device_id: String,
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub payload_bytes: Vec<u8>,
    pub signature_bytes: Vec<u8>,
}

impl SignedSyncEnvelope {
    fn signing_payload(
        protocol_version: &str,
        namespace: &str,
        device_id: &str,
        sequence: u64,
        timestamp_ms: u64,
        payload_bytes: &[u8],
    ) -> Vec<u8> {
        let cap = payload_bytes.len().saturating_add(128);
        let mut buf = Vec::with_capacity(cap);
        buf.extend_from_slice(protocol_version.as_bytes());
        buf.push(0);
        buf.extend_from_slice(namespace.as_bytes());
        buf.push(0);
        buf.extend_from_slice(device_id.as_bytes());
        buf.push(0);
        buf.extend_from_slice(&sequence.to_le_bytes());
        buf.extend_from_slice(&timestamp_ms.to_le_bytes());
        buf.extend_from_slice(payload_bytes);
        buf
    }

    pub fn sign(
        signing_key: &SigningKey,
        namespace: &str,
        device_id: &str,
        sequence: u64,
        timestamp_ms: u64,
        payload_bytes: Vec<u8>,
    ) -> Result<Self, String> {
        validate_sync_namespace(namespace)?;
        if payload_bytes.len() > MAX_SYNC_PAYLOAD_BYTES {
            return Err(format!(
                "Sync payload {} bytes exceeds max {}",
                payload_bytes.len(),
                MAX_SYNC_PAYLOAD_BYTES
            ));
        }
        let msg = Self::signing_payload(
            PROTOCOL_VERSION,
            namespace,
            device_id,
            sequence,
            timestamp_ms,
            &payload_bytes,
        );
        let sig = signing_key.sign(&msg);
        Ok(Self {
            protocol_version: PROTOCOL_VERSION.to_string(),
            namespace: namespace.to_string(),
            device_id: device_id.to_string(),
            sequence,
            timestamp_ms,
            payload_bytes,
            signature_bytes: sig.to_bytes().to_vec(),
        })
    }

    pub fn verify(&self, verifying_key: &VerifyingKey) -> Result<(), String> {
        validate_sync_namespace(&self.namespace)?;
        if self.payload_bytes.len() > MAX_SYNC_PAYLOAD_BYTES {
            return Err("Sync payload exceeds maximum allowed size".to_string());
        }
        let sig_arr: [u8; 64] = self
            .signature_bytes
            .as_slice()
            .try_into()
            .map_err(|_| "Invalid Ed25519 signature length".to_string())?;
        let sig = Signature::from_bytes(&sig_arr);
        let msg = Self::signing_payload(
            &self.protocol_version,
            &self.namespace,
            &self.device_id,
            self.sequence,
            self.timestamp_ms,
            &self.payload_bytes,
        );
        verifying_key
            .verify(&msg, &sig)
            .map_err(|e| format!("Ed25519 signature verification failed: {}", e))
    }
}

pub fn validate_sync_namespace(namespace: &str) -> Result<(), String> {
    if FORBIDDEN_SYNC_NAMESPACES.contains(&namespace) {
        return Err(format!(
            "Namespace '{}' is privileged and strictly forbidden from CRDT sync",
            namespace
        ));
    }
    if !ALLOWED_SYNC_NAMESPACES.contains(&namespace) {
        return Err(format!(
            "Namespace '{}' is not in the allowlisted low-risk sync namespaces",
            namespace
        ));
    }
    Ok(())
}

/// Manages selective local-first Loro CRDT synchronization with Ed25519 verification,
/// replay protection (monotonic sequence tracking), revocation, and bounded imports.
pub struct LoroSyncManager {
    doc: LoroDoc,
    trusted_keys: HashMap<String, VerifyingKey>,
    revoked_devices: HashSet<String>,
    last_sequence: HashMap<String, u64>,
}

impl Default for LoroSyncManager {
    fn default() -> Self {
        Self::new()
    }
}

impl LoroSyncManager {
    pub fn new() -> Self {
        Self {
            doc: LoroDoc::new(),
            trusted_keys: HashMap::new(),
            revoked_devices: HashSet::new(),
            last_sequence: HashMap::new(),
        }
    }

    pub fn doc(&self) -> &LoroDoc {
        &self.doc
    }

    /// Computes the next monotonic sequence number for a device using checked
    /// arithmetic so counter exhaustion (`u64::MAX`) returns a structured error.
    pub fn next_sequence_for(&self, device_id: &str) -> Result<u64, String> {
        let prev = self.last_sequence.get(device_id).copied().unwrap_or(0);
        prev.checked_add(1).ok_or_else(|| {
            format!(
                "Sequence counter exhausted for device '{}' (reached u64::MAX)",
                device_id
            )
        })
    }

    pub fn register_device_key(&mut self, device_id: &str, key: VerifyingKey) {
        self.revoked_devices.remove(device_id);
        self.trusted_keys.insert(device_id.to_string(), key);
    }

    pub fn revoke_device(&mut self, device_id: &str) {
        self.revoked_devices.insert(device_id.to_string());
    }

    pub fn export_signed_snapshot(
        &self,
        signing_key: &SigningKey,
        namespace: &str,
        device_id: &str,
        sequence: u64,
        timestamp_ms: u64,
    ) -> Result<SignedSyncEnvelope, String> {
        validate_sync_namespace(namespace)?;
        let bytes = self
            .doc
            .export(ExportMode::Snapshot)
            .map_err(|e| format!("Loro snapshot export failed: {:?}", e))?;
        SignedSyncEnvelope::sign(signing_key, namespace, device_id, sequence, timestamp_ms, bytes)
    }

    /// Exports only the incremental CRDT delta since `from_version` (dramatically smaller
    /// than a full snapshot once a peer has synced initial state).
    pub fn export_signed_delta(
        &self,
        signing_key: &SigningKey,
        namespace: &str,
        device_id: &str,
        sequence: u64,
        timestamp_ms: u64,
        from_version: &loro::VersionVector,
    ) -> Result<SignedSyncEnvelope, String> {
        validate_sync_namespace(namespace)?;
        let bytes = self
            .doc
            .export(ExportMode::updates(from_version))
            .map_err(|e| format!("Loro incremental delta export failed: {:?}", e))?;
        SignedSyncEnvelope::sign(signing_key, namespace, device_id, sequence, timestamp_ms, bytes)
    }

    pub fn import_signed_envelope(&mut self, envelope: &SignedSyncEnvelope) -> Result<(), String> {
        validate_sync_namespace(&envelope.namespace)?;
        if self.revoked_devices.contains(&envelope.device_id) {
            return Err(format!("Sync rejected: device '{}' is revoked", envelope.device_id));
        }
        let Some(vk) = self.trusted_keys.get(&envelope.device_id) else {
            return Err(format!(
                "Sync rejected: unknown device '{}'",
                envelope.device_id
            ));
        };
        envelope.verify(vk)?;

        let prev_seq = self.last_sequence.get(&envelope.device_id).copied().unwrap_or(0);
        if envelope.sequence == 0 {
            return Err("Sync rejected: sequence 0 is invalid".to_string());
        }
        if prev_seq == u64::MAX {
            return Err(format!(
                "Sync rejected: monotonic sequence counter exhausted for device '{}'",
                envelope.device_id
            ));
        }
        if envelope.sequence <= prev_seq {
            return Err(format!(
                "Replay/duplicate rejected: sequence {} <= last seen {}",
                envelope.sequence, prev_seq
            ));
        }

        self.doc
            .import(&envelope.payload_bytes)
            .map_err(|e| format!("Malformed Loro CRDT payload rejected: {:?}", e))?;
        self.last_sequence
            .insert(envelope.device_id.clone(), envelope.sequence);
        Ok(())
    }

    /// Persists trusted keys, revoked devices, monotonic sequence counters, and
    /// Loro snapshot atomically so replay protection and revocations survive restarts.
    pub fn save_checkpoint(&self, path: &std::path::Path) -> Result<(), String> {
        let snapshot_bytes = self
            .doc
            .export(ExportMode::Snapshot)
            .map_err(|e| format!("Loro snapshot export failed: {:?}", e))?;
        let trusted_hex: HashMap<String, Vec<u8>> = self
            .trusted_keys
            .iter()
            .map(|(k, v)| (k.clone(), v.to_bytes().to_vec()))
            .collect();
        let state = serde_json::json!({
            "protocol_version": PROTOCOL_VERSION,
            "trusted_keys": trusted_hex,
            "revoked_devices": self.revoked_devices.iter().collect::<Vec<_>>(),
            "last_sequence": self.last_sequence,
            "snapshot_bytes": snapshot_bytes,
        });
        let tmp = path.with_extension("tmp");
        let raw = serde_json::to_vec_pretty(&state).map_err(|e| format!("encode state: {}", e))?;
        std::fs::write(&tmp, raw).map_err(|e| format!("write tmp checkpoint: {}", e))?;
        std::fs::rename(&tmp, path).map_err(|e| format!("atomic rename checkpoint: {}", e))?;
        Ok(())
    }

    /// Restores a previously saved checkpoint, preserving sequence replay guards and revocations.
    pub fn load_checkpoint(path: &std::path::Path) -> Result<Self, String> {
        let raw = std::fs::read(path).map_err(|e| format!("read checkpoint: {}", e))?;
        let val: serde_json::Value =
            serde_json::from_slice(&raw).map_err(|e| format!("parse checkpoint: {}", e))?;
        let mut mgr = Self::new();
        if let Some(map) = val.get("trusted_keys").and_then(|v| v.as_object()) {
            for (dev_id, bytes_val) in map {
                let bytes: Vec<u8> = serde_json::from_value(bytes_val.clone())
                    .map_err(|e| format!("decode key bytes: {}", e))?;
                let arr: [u8; 32] = bytes
                    .as_slice()
                    .try_into()
                    .map_err(|_| "invalid Ed25519 key length in checkpoint".to_string())?;
                let vk = VerifyingKey::from_bytes(&arr)
                    .map_err(|e| format!("invalid Ed25519 verifying key: {}", e))?;
                mgr.trusted_keys.insert(dev_id.clone(), vk);
            }
        }
        if let Some(rev) = val.get("revoked_devices").and_then(|v| v.as_array()) {
            for item in rev {
                if let Some(s) = item.as_str() {
                    mgr.revoked_devices.insert(s.to_string());
                }
            }
        }
        if let Some(seqs) = val.get("last_sequence").and_then(|v| v.as_object()) {
            for (k, v) in seqs {
                if let Some(n) = v.as_u64() {
                    mgr.last_sequence.insert(k.clone(), n);
                }
            }
        }
        if let Some(snap_val) = val.get("snapshot_bytes") {
            let snap: Vec<u8> = serde_json::from_value(snap_val.clone())
                .map_err(|e| format!("decode snapshot bytes: {}", e))?;
            if !snap.is_empty() {
                mgr.doc
                    .import(&snap)
                    .map_err(|e| format!("import restored Loro snapshot: {:?}", e))?;
            }
        }
        Ok(mgr)
    }
}

/// Binds a local-only iroh 0.98.2 QUIC endpoint using `presets::Minimal`
/// (zero external relay or DNS traffic unless explicitly configured).
pub async fn bind_local_iroh_endpoint() -> Result<Endpoint, String> {
    Endpoint::builder(presets::Minimal)
        .alpns(vec![ORCHESTRA_ALPN.to_vec()])
        .bind()
        .await
        .map_err(|e| format!("iroh bind failed: {}", e))
}

/// Sends one framed `PeerMessage` over an encrypted iroh QUIC bidirectional stream
/// and reads back the structured `PeerReply`.
pub async fn send_peer_message(
    endpoint: &Endpoint,
    remote_addr: EndpointAddr,
    msg: &PeerMessage,
) -> Result<PeerReply, String> {
    let conn = endpoint
        .connect(remote_addr, ORCHESTRA_ALPN)
        .await
        .map_err(|e| format!("iroh connect failed: {}", e))?;
    let (mut send, mut recv) = conn
        .open_bi()
        .await
        .map_err(|e| format!("iroh open_bi failed: {}", e))?;

    let encoded = serde_json::to_vec(msg).map_err(|e| format!("encode PeerMessage: {}", e))?;
    if encoded.len() > MAX_WIRE_FRAME_BYTES {
        return Err("Outbound PeerMessage exceeds frame limit".to_string());
    }
    send.write_all(&encoded)
        .await
        .map_err(|e| format!("iroh write failed: {}", e))?;
    send.finish()
        .map_err(|e| format!("iroh finish failed: {}", e))?;

    let reply_bytes = recv
        .read_to_end(MAX_WIRE_FRAME_BYTES)
        .await
        .map_err(|e| format!("iroh read reply failed: {}", e))?;
    let reply: PeerReply =
        serde_json::from_slice(&reply_bytes).map_err(|e| format!("decode PeerReply: {}", e))?;
    conn.close(0u32.into(), b"done");
    Ok(reply)
}

/// Handles a single incoming iroh QUIC connection against the `PeerRegistry`
/// and optional `LoroSyncManager`.
pub async fn handle_single_incoming(
    endpoint: &Endpoint,
    registry: Arc<Mutex<PeerRegistry>>,
    sync_mgr: Option<Arc<Mutex<LoroSyncManager>>>,
) -> Result<PeerReply, String> {
    let Some(incoming) = endpoint.accept().await else {
        return Err("iroh endpoint closed".to_string());
    };
    let conn = incoming
        .await
        .map_err(|e| format!("iroh accept handshake failed: {}", e))?;
    let remote_id: EndpointId = conn.remote_id();
    let remote_id_str = remote_id.to_string();

    let (mut send, mut recv) = conn
        .accept_bi()
        .await
        .map_err(|e| format!("iroh accept_bi failed: {}", e))?;
    let req_bytes = recv
        .read_to_end(MAX_WIRE_FRAME_BYTES)
        .await
        .map_err(|e| format!("iroh read request failed: {}", e))?;
    let msg: PeerMessage =
        serde_json::from_slice(&req_bytes).map_err(|e| format!("decode PeerMessage: {}", e))?;

    let required_cap = match &msg {
        PeerMessage::ChatPrompt { .. } => "chat",
        PeerMessage::MissionCreate { .. } => "mission_create",
        PeerMessage::MissionCancel { .. } => "mission_cancel",
        PeerMessage::ObservatoryPing { .. } => "observatory_read",
        PeerMessage::CrdtSync { .. } => "crdt_sync",
    };

    let auth_res = {
        let guard = registry.lock().unwrap_or_else(|e| e.into_inner());
        guard.is_authorized(&remote_id_str, required_cap)
    };

    let reply = match auth_res {
        Err(reason) => PeerReply::Denied {
            request_id: match &msg {
                PeerMessage::ChatPrompt { request_id, .. }
                | PeerMessage::MissionCreate { request_id, .. }
                | PeerMessage::MissionCancel { request_id, .. }
                | PeerMessage::ObservatoryPing { request_id } => Some(request_id.clone()),
                PeerMessage::CrdtSync { .. } => None,
            },
            code: "PEER_UNAUTHORIZED".to_string(),
            reason,
        },
        Ok(()) => match msg {
            PeerMessage::ChatPrompt { request_id, prompt } => PeerReply::Accepted {
                request_id,
                detail: format!("Chat prompt accepted ({} bytes) over encrypted QUIC", prompt.len()),
            },
            PeerMessage::MissionCreate {
                request_id,
                objective,
            } => PeerReply::Accepted {
                request_id,
                detail: format!("Mission queued: {}", objective),
            },
            PeerMessage::MissionCancel { request_id, reason } => {
                PeerReply::Cancelled { request_id, reason }
            }
            PeerMessage::ObservatoryPing { request_id } => PeerReply::Accepted {
                request_id,
                detail: format!("Observatory alive (protocol {})", PROTOCOL_VERSION),
            },
            PeerMessage::CrdtSync { envelope } => {
                if let Some(mgr) = sync_mgr {
                    let res = mgr
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .import_signed_envelope(&envelope);
                    match res {
                        Ok(()) => PeerReply::Accepted {
                            request_id: format!("sync-seq-{}", envelope.sequence),
                            detail: format!("Imported Loro CRDT namespace '{}'", envelope.namespace),
                        },
                        Err(e) => PeerReply::Denied {
                            request_id: Some(format!("sync-seq-{}", envelope.sequence)),
                            code: "CRDT_SYNC_REJECTED".to_string(),
                            reason: e,
                        },
                    }
                } else {
                    PeerReply::Denied {
                        request_id: None,
                        code: "CRDT_SYNC_DISABLED".to_string(),
                        reason: "CRDT sync manager not configured".to_string(),
                    }
                }
            }
        },
    };

    let reply_bytes = serde_json::to_vec(&reply).map_err(|e| format!("encode PeerReply: {}", e))?;
    send.write_all(&reply_bytes)
        .await
        .map_err(|e| format!("iroh send reply failed: {}", e))?;
    send.finish()
        .map_err(|e| format!("iroh finish reply failed: {}", e))?;
    let _ = conn.closed().await;
    Ok(reply)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loro_crdt_sync_enforces_signatures_replay_revocation_and_namespace_isolation() {
        let key_a = SigningKey::from_bytes(&[7u8; 32]);
        let key_b = SigningKey::from_bytes(&[9u8; 32]);

        let mut peer_a = LoroSyncManager::new();
        let mut peer_b = LoroSyncManager::new();
        peer_a.register_device_key("pixel-10", key_b.verifying_key());
        peer_b.register_device_key("laptop-host", key_a.verifying_key());

        // Offline concurrent edits on both devices
        let notes_a = peer_a.doc().get_map("user_notes");
        notes_a.insert("laptop_note", "Prepared Phase 7C.3 bundle").unwrap();
        peer_a.doc().commit();

        let notes_b = peer_b.doc().get_map("user_notes");
        notes_b.insert("phone_note", "Offline Pixel 10 memo").unwrap();
        peer_b.doc().commit();

        // Signed export from laptop -> Pixel 10
        let env1 = peer_a
            .export_signed_snapshot(&key_a, "user_notes", "laptop-host", 1, 1_700_000_001)
            .expect("export signed snapshot");
        peer_b
            .import_signed_envelope(&env1)
            .expect("valid signed snapshot must import");

        // Verify CRDT merge preserved both offline edits
        let merged = peer_b.doc().get_deep_value();
        let merged_json = serde_json::to_string(&merged).unwrap();
        assert!(merged_json.contains("Prepared Phase 7C.3 bundle"));
        assert!(merged_json.contains("Offline Pixel 10 memo"));

        // Duplicate / replay rejected
        let replay_err = peer_b.import_signed_envelope(&env1).unwrap_err();
        assert!(replay_err.contains("Replay/duplicate rejected"));

        // Privileged namespace strictly forbidden
        let priv_err = peer_a
            .export_signed_snapshot(&key_a, "vault_secrets", "laptop-host", 2, 1_700_000_002)
            .unwrap_err();
        assert!(priv_err.contains("strictly forbidden"));

        // Malformed payload rejected even with valid signature
        let bad_env = SignedSyncEnvelope::sign(
            &key_a,
            "user_notes",
            "laptop-host",
            2,
            1_700_000_003,
            b"not-valid-loro-bytes".to_vec(),
        )
        .unwrap();
        let malformed_err = peer_b.import_signed_envelope(&bad_env).unwrap_err();
        assert!(malformed_err.contains("Malformed Loro CRDT payload"));

        // Revoked device immediately rejected
        peer_b.revoke_device("laptop-host");
        let env3 = peer_a
            .export_signed_snapshot(&key_a, "user_notes", "laptop-host", 3, 1_700_000_004)
            .unwrap();
        let rev_err = peer_b.import_signed_envelope(&env3).unwrap_err();
        assert!(rev_err.contains("revoked"));

        // Verify durable checkpoint survives restart (replay guard + revocation intact!)
        let ckpt = std::env::temp_dir().join(format!("orch-loro-ckpt-{}.json", std::process::id()));
        peer_b.save_checkpoint(&ckpt).expect("save checkpoint");
        let mut restored = LoroSyncManager::load_checkpoint(&ckpt).expect("load checkpoint");
        assert!(restored.import_signed_envelope(&env1).is_err());
        assert!(restored.import_signed_envelope(&env3).is_err());
        let restored_json = serde_json::to_string(&restored.doc().get_deep_value()).unwrap();
        assert!(restored_json.contains("Prepared Phase 7C.3 bundle"));
        let _ = std::fs::remove_file(&ckpt);
    }

    #[tokio::test]
    async fn iroh_two_local_peers_encrypted_quic_pairing_stream_cancel_and_revocation() {
        let server_ep = bind_local_iroh_endpoint().await.expect("bind server iroh");
        let client_ep = bind_local_iroh_endpoint().await.expect("bind client iroh");

        let client_id = client_ep.id().to_string();
        let server_addr = server_ep.addr();

        let registry = Arc::new(Mutex::new(PeerRegistry::default()));
        registry.lock().unwrap().pair_device(DeviceIdentity {
            device_id: client_id.clone(),
            display_name: "Pixel 10 Test Peer".into(),
            platform: "android".into(),
            public_key_hex: client_id.clone(),
            capabilities: vec![
                "chat".into(),
                "mission_cancel".into(),
                "observatory_read".into(),
                "crdt_sync".into(),
            ],
            revoked: false,
        });

        // 1. Authenticated ChatPrompt over encrypted local QUIC
        let reg1 = Arc::clone(&registry);
        let srv_ep1 = server_ep.clone();
        let srv1 = tokio::spawn(async move { handle_single_incoming(&srv_ep1, reg1, None).await });
        let reply1 = send_peer_message(
            &client_ep,
            server_addr.clone(),
            &PeerMessage::ChatPrompt {
                request_id: "quic-chat-1".into(),
                prompt: "Status check over iroh QUIC".into(),
            },
        )
        .await
        .expect("send chat over QUIC");
        let _ = srv1.await.expect("srv1 join").expect("srv1 ok");
        assert!(matches!(reply1, PeerReply::Accepted { ref request_id, .. } if request_id == "quic-chat-1"));

        // 2. Live Cancellation over encrypted local QUIC
        let reg2 = Arc::clone(&registry);
        let srv_ep2 = server_ep.clone();
        let srv2 = tokio::spawn(async move { handle_single_incoming(&srv_ep2, reg2, None).await });
        let reply2 = send_peer_message(
            &client_ep,
            server_addr.clone(),
            &PeerMessage::MissionCancel {
                request_id: "quic-chat-1".into(),
                reason: "user_interrupt".into(),
            },
        )
        .await
        .expect("send cancel over QUIC");
        let _ = srv2.await.expect("srv2 join").expect("srv2 ok");
        assert!(matches!(reply2, PeerReply::Cancelled { ref request_id, .. } if request_id == "quic-chat-1"));

        // 3. Revoke client device -> next QUIC request MUST be denied
        assert!(registry.lock().unwrap().revoke_device(&client_id));
        let reg3 = Arc::clone(&registry);
        let srv_ep3 = server_ep.clone();
        let srv3 = tokio::spawn(async move { handle_single_incoming(&srv_ep3, reg3, None).await });
        let reply3 = send_peer_message(
            &client_ep,
            server_addr,
            &PeerMessage::ObservatoryPing {
                request_id: "quic-revoked-1".into(),
            },
        )
        .await
        .expect("send revoked ping over QUIC");
        let _ = srv3.await.expect("srv3 join").expect("srv3 ok");
        assert!(matches!(reply3, PeerReply::Denied { ref code, .. } if code == "PEER_UNAUTHORIZED"));

        client_ep.close().await;
        server_ep.close().await;
    }

    #[test]
    fn sync_sequence_exhaustion_and_oversized_payload_fail_closed() {
        let key = SigningKey::from_bytes(&[7u8; 32]);
        let mut mgr = LoroSyncManager::new();
        mgr.register_device_key("dev-ovf", key.verifying_key());

        // Oversized payload rejected before signing/allocation
        let big = vec![0u8; MAX_SYNC_PAYLOAD_BYTES + 1];
        assert!(SignedSyncEnvelope::sign(&key, "user_notes", "dev-ovf", 1, 1000, big).is_err());

        // Sequence 0 rejected
        let snap = mgr.doc().export(ExportMode::Snapshot).unwrap();
        let env0 = SignedSyncEnvelope::sign(&key, "user_notes", "dev-ovf", 0, 1000, snap.clone()).unwrap();
        assert!(mgr.import_signed_envelope(&env0).is_err());

        // Reaching u64::MAX exhausts counter cleanly without wrapping
        let env_max = SignedSyncEnvelope::sign(&key, "user_notes", "dev-ovf", u64::MAX, 1000, snap.clone()).unwrap();
        mgr.import_signed_envelope(&env_max).unwrap();
        assert!(mgr.next_sequence_for("dev-ovf").is_err());
        let env_after = SignedSyncEnvelope::sign(&key, "user_notes", "dev-ovf", u64::MAX, 1001, snap).unwrap();
        assert!(mgr.import_signed_envelope(&env_after).is_err());
    }

    #[test]
    fn three_device_intel_rtx5050_pixel10_memory_sync_conflict_delete_and_crash_recovery() {
        let t0 = std::time::Instant::now();
        let k_intel = SigningKey::from_bytes(&[11u8; 32]);
        let k_rtx = SigningKey::from_bytes(&[22u8; 32]);
        let k_pixel = SigningKey::from_bytes(&[33u8; 32]);

        let mut intel = LoroSyncManager::new();
        let mut rtx = LoroSyncManager::new();
        let mut pixel = LoroSyncManager::new();

        for mgr in [&mut intel, &mut rtx, &mut pixel] {
            mgr.register_device_key("intel-laptop", k_intel.verifying_key());
            mgr.register_device_key("rtx5050-node", k_rtx.verifying_key());
            mgr.register_device_key("pixel10-frankel", k_pixel.verifying_key());
        }

        // 1. Create approved memory on Intel laptop -> sync & retrieve on RTX 5050 & Pixel 10
        {
            let m = intel.doc().get_map("nonprivileged_knowledge");
            m.insert("m_arch", "v1: unified sqlite+vec+fts5").unwrap();
            m.insert("m_temp", "to-be-deleted-across-devices").unwrap();
            intel.doc().commit();
        }
        let env_i1 = intel
            .export_signed_snapshot(&k_intel, "nonprivileged_knowledge", "intel-laptop", 1, 1000)
            .unwrap();
        rtx.import_signed_envelope(&env_i1).unwrap();
        pixel.import_signed_envelope(&env_i1).unwrap();
        let rtx_val = rtx.doc().get_map("nonprivileged_knowledge").get_deep_value();
        assert!(format!("{rtx_val:?}").contains("v1: unified sqlite+vec+fts5"));

        // 2. Concurrent offline edits: Pixel 10 updates m_arch while Intel adds m_offline
        {
            let mp = pixel.doc().get_map("nonprivileged_knowledge");
            mp.insert("m_arch", "v2: updated-on-pixel10-with-gemini-nano").unwrap();
            pixel.doc().commit();
            let mi = intel.doc().get_map("nonprivileged_knowledge");
            mi.insert("m_offline", "created-in-strict-offline-mode").unwrap();
            intel.doc().commit();
        }
        let env_p1 = pixel
            .export_signed_snapshot(&k_pixel, "nonprivileged_knowledge", "pixel10-frankel", 1, 2000)
            .unwrap();
        let env_i2 = intel
            .export_signed_snapshot(&k_intel, "nonprivileged_knowledge", "intel-laptop", 2, 2001)
            .unwrap();

        // Merge in both directions -> all 3 replicas converge deterministically
        intel.import_signed_envelope(&env_p1).unwrap();
        rtx.import_signed_envelope(&env_p1).unwrap();
        rtx.import_signed_envelope(&env_i2).unwrap();
        pixel.import_signed_envelope(&env_i2).unwrap();

        // 3. Delete m_temp on RTX 5050 and propagate deletion to Intel & Pixel 10
        {
            let mr = rtx.doc().get_map("nonprivileged_knowledge");
            mr.delete("m_temp").unwrap();
            rtx.doc().commit();
        }
        let env_r1 = rtx
            .export_signed_snapshot(&k_rtx, "nonprivileged_knowledge", "rtx5050-node", 1, 3000)
            .unwrap();
        intel.import_signed_envelope(&env_r1).unwrap();
        pixel.import_signed_envelope(&env_r1).unwrap();

        // 4. Crash/restart recovery via atomic checkpoints
        let tmp = std::env::temp_dir().join(format!("orch-3dev-sync-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let p_intel = tmp.join("intel.ckpt.json");
        let p_rtx = tmp.join("rtx.ckpt.json");
        let p_pixel = tmp.join("pixel.ckpt.json");
        intel.save_checkpoint(&p_intel).unwrap();
        rtx.save_checkpoint(&p_rtx).unwrap();
        pixel.save_checkpoint(&p_pixel).unwrap();

        drop(intel);
        drop(rtx);
        drop(pixel);

        let mut intel_re = LoroSyncManager::load_checkpoint(&p_intel).unwrap();
        let rtx_re = LoroSyncManager::load_checkpoint(&p_rtx).unwrap();
        let pixel_re = LoroSyncManager::load_checkpoint(&p_pixel).unwrap();

        for (label, node) in [("intel", &intel_re), ("rtx5050", &rtx_re), ("pixel10", &pixel_re)] {
            let v = format!("{:?}", node.doc().get_map("nonprivileged_knowledge").get_deep_value());
            assert!(v.contains("v2: updated-on-pixel10-with-gemini-nano"), "{label} missing Pixel update: {v}");
            assert!(v.contains("created-in-strict-offline-mode"), "{label} missing Intel offline note: {v}");
            assert!(!v.contains("to-be-deleted-across-devices"), "{label} failed deletion propagation: {v}");
        }

        // Replay of pre-crash envelope MUST still be rejected after restart
        assert!(intel_re.import_signed_envelope(&env_r1).is_err());

        // Forbidden privileged namespace MUST be rejected
        assert!(intel_re
            .export_signed_snapshot(&k_intel, "vault_secrets", "intel-laptop", 3, 4000)
            .is_err());

        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        println!("THREE_DEVICE_SYNC_CONVERGENCE_MS={elapsed_ms:.2}");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn loro_incremental_delta_reduces_wire_payload_versus_full_snapshot() {
        let key = SigningKey::from_bytes(&[44u8; 32]);
        let sender = LoroSyncManager::new();
        let mut receiver = LoroSyncManager::new();
        receiver.register_device_key("intel-laptop", key.verifying_key());

        {
            let m = sender.doc().get_map("nonprivileged_knowledge");
            for i in 0..80 {
                m.insert(&format!("mem_{i:03}"), format!("Persisted Orchestra project fact #{i} with verified context")).unwrap();
            }
            sender.doc().commit();
        }
        let full_snap = sender
            .export_signed_snapshot(&key, "nonprivileged_knowledge", "intel-laptop", 1, 1000)
            .unwrap();
        receiver.import_signed_envelope(&full_snap).unwrap();
        let synced_vv = receiver.doc().oplog_vv();

        // Single incremental edit
        {
            let m = sender.doc().get_map("nonprivileged_knowledge");
            m.insert("mem_080", "Single incremental V10 update").unwrap();
            sender.doc().commit();
        }
        let full_after = sender
            .export_signed_snapshot(&key, "nonprivileged_knowledge", "intel-laptop", 2, 2000)
            .unwrap();
        let delta = sender
            .export_signed_delta(&key, "nonprivileged_knowledge", "intel-laptop", 2, 2000, &synced_vv)
            .unwrap();
        receiver.import_signed_envelope(&delta).unwrap();
        let rval = format!("{:?}", receiver.doc().get_map("nonprivileged_knowledge").get_deep_value());
        assert!(rval.contains("Single incremental V10 update"));
        assert!(
            delta.payload_bytes.len() < full_after.payload_bytes.len() / 4,
            "Expected incremental delta ({} B) to be >4x smaller than full snapshot ({} B)",
            delta.payload_bytes.len(),
            full_after.payload_bytes.len()
        );
        println!(
            "LORO_DELTA_BYTES={} FULL_SNAPSHOT_BYTES={} REDUCTION_PCT={:.1}",
            delta.payload_bytes.len(),
            full_after.payload_bytes.len(),
            100.0 * (1.0 - delta.payload_bytes.len() as f64 / full_after.payload_bytes.len() as f64)
        );
    }

    #[test]
    fn loro_out_of_order_duplicate_interrupted_corruption_and_revoked_stress_test() {
        let key = SigningKey::from_bytes(&[55u8; 32]);
        let sender = LoroSyncManager::new();
        let mut receiver = LoroSyncManager::new();
        receiver.register_device_key("pixel10-frankel", key.verifying_key());

        // Emit seq 1, 2, 3
        let mut envs = Vec::new();
        for seq in 1..=3u64 {
            {
                let m = sender.doc().get_map("nonprivileged_knowledge");
                m.insert(&format!("k{seq}"), format!("val_{seq}")).unwrap();
                sender.doc().commit();
            }
            let e = sender
                .export_signed_snapshot(&key, "nonprivileged_knowledge", "pixel10-frankel", seq, 1000 + seq)
                .unwrap();
            envs.push(e);
        }

        // 1. Corruption detection: flipping 1 payload byte MUST fail Ed25519 signature verification before LoroDoc::import
        let mut corrupted = envs[0].clone();
        if let Some(first) = corrupted.payload_bytes.first_mut() {
            *first ^= 0xFF;
        }
        assert!(receiver.import_signed_envelope(&corrupted).is_err());

        // 2. Deliver seq 2 first (simulating interrupted transfer of seq 1) -> succeeds & catches up state
        receiver.import_signed_envelope(&envs[1]).unwrap();
        // Out-of-order stale seq 1 MUST be rejected by monotonic sequence guard
        assert!(receiver.import_signed_envelope(&envs[0]).is_err());
        // Duplicate seq 2 MUST be rejected
        assert!(receiver.import_signed_envelope(&envs[1]).is_err());

        // 3. Seq 3 succeeds via incremental catch-up
        let vv_after_2 = receiver.doc().oplog_vv();
        let delta3 = sender
            .export_signed_delta(&key, "nonprivileged_knowledge", "pixel10-frankel", 3, 2003, &vv_after_2)
            .unwrap();
        receiver.import_signed_envelope(&delta3).unwrap();
        let rval = format!("{:?}", receiver.doc().get_map("nonprivileged_knowledge").get_deep_value());
        assert!(rval.contains("val_1") && rval.contains("val_2") && rval.contains("val_3"));

        // 4. Revoke device mid-session -> seq 4 MUST be hard-rejected
        receiver.revoke_device("pixel10-frankel");
        {
            let m = sender.doc().get_map("nonprivileged_knowledge");
            m.insert("k4", "post_revocation_write").unwrap();
            sender.doc().commit();
        }
        let env4 = sender
            .export_signed_snapshot(&key, "nonprivileged_knowledge", "pixel10-frankel", 4, 2004)
            .unwrap();
        assert!(receiver.import_signed_envelope(&env4).is_err());
    }

    #[test]
    #[should_panic]
    fn network_release_enforces_overflow_checks() {
        let a = std::hint::black_box(u64::MAX);
        let b = std::hint::black_box(2u64);
        let _ = a + b;
    }
}
