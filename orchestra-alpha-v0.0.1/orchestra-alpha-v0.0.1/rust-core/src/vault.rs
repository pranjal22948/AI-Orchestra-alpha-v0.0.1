// SPDX-License-Identifier: Apache-2.0
//! AI Orchestra 2.0 — Trusted Synthetic Vault Lease Broker.
//!
//! Security invariants:
//! - Stores and returns ONLY opaque `cred://synthetic/<id>` reference handles.
//! - Rejects raw secret patterns in handles, labels, scopes, sessions, or ops.
//! - Never reads or writes real OS keychains or real user credentials.
//! - Persists state across CLI subprocesses in `$ORCHESTRA_DATA_ROOT/Vault/vault-state.json`
//!   protected by an exclusive `fs2` file lock and `storage::atomic_write_bytes`.
//! - Enforces TTL expiration, explicit revocation, `scope` + `session_id` + `operation`
//!   binding, and bounded consumed-nonce replay rejection (fail-closed).
#![allow(dead_code)]

use crate::shield;
use crate::storage::{atomic_write_bytes, StorageConfig};
use fs2::FileExt;
use serde_json::{json, Value};
use std::fs::{self, OpenOptions};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_VAULT_HANDLES: usize = 64;
pub const MAX_VAULT_LEASES: usize = 256;
pub const MAX_CONSUMED_NONCES: usize = 1024;
pub const MIN_LEASE_TTL_SECS: u64 = 1;
pub const MAX_LEASE_TTL_SECS: u64 = 300;

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn generate_random_hex(n_bytes: usize) -> String {
    #[cfg(unix)]
    {
        if let Ok(mut f) = fs::File::open("/dev/urandom") {
            let mut buf = vec![0u8; n_bytes];
            if f.read_exact(&mut buf).is_ok() {
                return buf.iter().map(|b| format!("{b:02x}")).collect();
            }
        }
    }
    use std::hash::{BuildHasher, Hasher};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let pid = std::process::id() as u64;
    let mut out = Vec::with_capacity(n_bytes);
    let mut counter = 0u64;
    while out.len() < n_bytes {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u64(nanos);
        h.write_u64(pid);
        h.write_u64(counter);
        out.extend_from_slice(&h.finish().to_le_bytes());
        counter += 1;
    }
    out.truncate(n_bytes);
    out.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn resolve_vault_state_path(data_root: Option<&Path>) -> PathBuf {
    let root = data_root
        .map(Path::to_path_buf)
        .unwrap_or_else(|| StorageConfig::default_platform().data_root);
    root.join("Vault").join("vault-state.json")
}

fn reject_raw_secret(field: &str, value: &str) -> Result<(), String> {
    if value.contains('\0') || value.chars().any(|c| c.is_control()) {
        return Err(format!("{field} contains forbidden control characters"));
    }
    let redacted = shield::redact_sensitive(value);
    if redacted != value {
        return Err(format!(
            "{field} appears to contain raw secret material (rejected)"
        ));
    }
    let lower = value.to_ascii_lowercase();
    for marker in [
        "-----begin",
        "sk-",
        "ghp_",
        "gho_",
        "github_pat_",
        "akia",
        "ya29.",
        "bearer ",
        "password=",
        "secret=",
        "api_key=",
        "xoxb-",
        "xoxp-",
    ] {
        if lower.contains(marker) {
            return Err(format!(
                "{field} appears to contain raw secret material (rejected)"
            ));
        }
    }
    Ok(())
}

fn validate_identifier(field: &str, raw: &str, max_len: usize) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > max_len {
        return Err(format!("{field} must be 1..={max_len} characters"));
    }
    reject_raw_secret(field, trimmed)?;
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ':' | '/'))
    {
        return Err(format!("{field} contains unsupported characters"));
    }
    if trimmed.contains("..") {
        return Err(format!("{field} must not contain '..'"));
    }
    Ok(trimmed.to_string())
}

fn validate_synthetic_handle(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    reject_raw_secret("handle", trimmed)?;
    let slug = trimmed
        .strip_prefix("cred://synthetic/")
        .ok_or_else(|| "handle must start with 'cred://synthetic/'".to_string())?;
    if slug.is_empty() || slug.len() > 96 {
        return Err("synthetic handle slug must be 1..=96 chars".into());
    }
    if !slug
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_'))
    {
        return Err(
            "synthetic handle slug must use lowercase ASCII letters, digits, '-' or '_'".into(),
        );
    }
    Ok(trimmed.to_string())
}

fn slugify_label(label: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in label.trim().to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "cred".to_string()
    } else {
        out.chars().take(64).collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntheticHandleMeta {
    pub handle: String,
    pub label: String,
    pub scope: String,
    pub kind: String,
    pub synthetic: bool,
    pub created_at_unix: u64,
}

impl SyntheticHandleMeta {
    pub fn to_json(&self) -> Value {
        json!({
            "handle": self.handle,
            "label": self.label,
            "scope": self.scope,
            "kind": self.kind,
            "synthetic": true,
            "created_at_unix": self.created_at_unix,
        })
    }

    fn from_json(v: &Value) -> Result<Self, String> {
        let handle = validate_synthetic_handle(
            v.get("handle")
                .and_then(Value::as_str)
                .ok_or("handle entry missing 'handle'")?,
        )?;
        let label = v
            .get("label")
            .and_then(Value::as_str)
            .ok_or("handle entry missing 'label'")?
            .to_string();
        reject_raw_secret("label", &label)?;
        let scope = validate_identifier(
            "scope",
            v.get("scope")
                .and_then(Value::as_str)
                .ok_or("handle entry missing 'scope'")?,
            128,
        )?;
        let kind = v
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("api_key")
            .to_string();
        Ok(Self {
            handle,
            label,
            scope,
            kind,
            synthetic: true,
            created_at_unix: v
                .get("created_at_unix")
                .and_then(Value::as_u64)
                .unwrap_or(0),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultLease {
    pub lease_id: String,
    pub handle: String,
    pub scope: String,
    pub session_id: String,
    pub operation: String,
    pub nonce: String,
    pub issued_at_unix: u64,
    pub expires_at_unix: u64,
    pub revoked: bool,
    pub used: bool,
}

impl VaultLease {
    pub fn to_json(&self) -> Value {
        json!({
            "lease_id": self.lease_id,
            "handle": self.handle,
            "scope": self.scope,
            "session_id": self.session_id,
            "operation": self.operation,
            "nonce": self.nonce,
            "issued_at_unix": self.issued_at_unix,
            "expires_at_unix": self.expires_at_unix,
            "revoked": self.revoked,
            "used": self.used,
        })
    }

    /// Public listing view that redacts the raw single-use nonce so callers
    /// cannot harvest unconsumed nonces from `vault list` (GEN-SEC-01).
    pub fn to_redacted_json(&self) -> Value {
        json!({
            "lease_id": self.lease_id,
            "handle": self.handle,
            "scope": self.scope,
            "session_id": self.session_id,
            "operation": self.operation,
            "nonce_redacted": true,
            "issued_at_unix": self.issued_at_unix,
            "expires_at_unix": self.expires_at_unix,
            "revoked": self.revoked,
            "used": self.used,
        })
    }

    fn from_json(v: &Value) -> Result<Self, String> {
        let req_str = |k: &str| -> Result<String, String> {
            v.get(k)
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| format!("lease missing '{k}'"))
        };
        Ok(Self {
            lease_id: req_str("lease_id")?,
            handle: validate_synthetic_handle(&req_str("handle")?)?,
            scope: req_str("scope")?,
            session_id: req_str("session_id")?,
            operation: req_str("operation")?,
            nonce: req_str("nonce")?,
            issued_at_unix: v
                .get("issued_at_unix")
                .and_then(Value::as_u64)
                .ok_or("lease missing issued_at_unix")?,
            expires_at_unix: v
                .get("expires_at_unix")
                .and_then(Value::as_u64)
                .ok_or("lease missing expires_at_unix")?,
            revoked: v.get("revoked").and_then(Value::as_bool).unwrap_or(false),
            used: v.get("used").and_then(Value::as_bool).unwrap_or(false),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultVerifyResult {
    pub ok: bool,
    pub lease_id: String,
    pub reason: String,
    pub handle: Option<String>,
    pub scope: Option<String>,
    pub session_id: Option<String>,
    pub operation: Option<String>,
}

impl VaultVerifyResult {
    pub fn to_json(&self) -> Value {
        json!({
            "ok": self.ok,
            "valid": self.ok,
            "lease_id": self.lease_id,
            "reason": self.reason,
            "handle": self.handle,
            "scope": self.scope,
            "session_id": self.session_id,
            "operation": self.operation,
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct VaultState {
    pub handles: Vec<SyntheticHandleMeta>,
    pub leases: Vec<VaultLease>,
    pub consumed_nonces: Vec<String>,
}

impl VaultState {
    fn seed_defaults_if_empty(&mut self, now_unix: u64) {
        if !self.handles.is_empty() {
            return;
        }
        self.handles.push(SyntheticHandleMeta {
            handle: "cred://synthetic/demo-ollama-loopback".into(),
            label: "Demo Ollama Loopback".into(),
            scope: "ollama:loopback".into(),
            kind: "api_key".into(),
            synthetic: true,
            created_at_unix: now_unix,
        });
        self.handles.push(SyntheticHandleMeta {
            handle: "cred://synthetic/demo-repo-read-only".into(),
            label: "Demo Repo Read-Only".into(),
            scope: "forge:read".into(),
            kind: "ssh_key".into(),
            synthetic: true,
            created_at_unix: now_unix,
        });
    }

    fn load_from_path(path: &Path) -> Result<Self, String> {
        if !path.exists() {
            let mut st = Self::default();
            st.seed_defaults_if_empty(now_unix_secs());
            return Ok(st);
        }
        let raw = fs::read_to_string(path)
            .map_err(|e| format!("cannot read vault state {}: {e}", path.display()))?;
        let v: Value = serde_json::from_str(&raw)
            .map_err(|e| format!("corrupt vault state JSON {}: {e}", path.display()))?;
        let mut handles = Vec::new();
        if let Some(arr) = v.get("handles").and_then(Value::as_array) {
            for item in arr {
                handles.push(SyntheticHandleMeta::from_json(item)?);
            }
        }
        let mut leases = Vec::new();
        if let Some(arr) = v.get("leases").and_then(Value::as_array) {
            for item in arr {
                leases.push(VaultLease::from_json(item)?);
            }
        }
        let consumed_nonces = v
            .get("consumed_nonces")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        Ok(Self {
            handles,
            leases,
            consumed_nonces,
        })
    }

    fn save_to_path(&self, path: &Path) -> Result<(), String> {
        let payload = json!({
            "schema": "orchestra-synthetic-vault/1.0",
            "synthetic_only": true,
            "os_keychain_touched": false,
            "handles": self.handles.iter().map(SyntheticHandleMeta::to_json).collect::<Vec<_>>(),
            "leases": self.leases.iter().map(VaultLease::to_json).collect::<Vec<_>>(),
            "consumed_nonces": self.consumed_nonces,
        });
        let bytes = serde_json::to_vec_pretty(&payload)
            .map_err(|e| format!("failed to serialize vault state: {e}"))?;
        atomic_write_bytes(path, &bytes)
    }

    fn push_consumed_nonce(&mut self, nonce: &str) {
        if !self.consumed_nonces.iter().any(|n| n == nonce) {
            if self.consumed_nonces.len() >= MAX_CONSUMED_NONCES {
                let overflow = self.consumed_nonces.len() + 1 - MAX_CONSUMED_NONCES;
                self.consumed_nonces.drain(0..overflow);
            }
            self.consumed_nonces.push(nonce.to_string());
        }
    }

    pub fn register_synthetic_at(
        &mut self,
        label: &str,
        scope: &str,
        kind: &str,
        explicit_handle: Option<&str>,
        now_unix: u64,
    ) -> Result<SyntheticHandleMeta, String> {
        let label_clean = label.trim();
        if label_clean.is_empty() || label_clean.len() > 96 {
            return Err("label must be 1..=96 characters".into());
        }
        reject_raw_secret("label", label_clean)?;
        let scope_clean = validate_identifier("scope", scope, 128)?;
        let kind_clean = match kind.trim().to_ascii_lowercase().as_str() {
            "api_key" | "ssh_key" | "note" => kind.trim().to_ascii_lowercase(),
            _ => return Err("kind must be one of api_key, ssh_key, note".into()),
        };
        let handle = match explicit_handle {
            Some(h) => validate_synthetic_handle(h)?,
            None => format!("cred://synthetic/{}", slugify_label(label_clean)),
        };
        let entry = SyntheticHandleMeta {
            handle: handle.clone(),
            label: label_clean.to_string(),
            scope: scope_clean,
            kind: kind_clean,
            synthetic: true,
            created_at_unix: now_unix,
        };
        if let Some(existing) = self.handles.iter_mut().find(|h| h.handle == handle) {
            *existing = entry.clone();
        } else {
            if self.handles.len() >= MAX_VAULT_HANDLES {
                return Err(format!(
                    "vault handle capacity limit ({MAX_VAULT_HANDLES}) reached"
                ));
            }
            self.handles.push(entry.clone());
        }
        Ok(entry)
    }

    pub fn issue_lease_at(
        &mut self,
        handle: &str,
        scope: &str,
        session_id: &str,
        operation: &str,
        ttl_secs: u64,
        now_unix: u64,
    ) -> Result<VaultLease, String> {
        let handle_clean = validate_synthetic_handle(handle)?;
        let scope_clean = validate_identifier("scope", scope, 128)?;
        let session_clean = validate_identifier("session_id", session_id, 128)?;
        let op_clean = validate_identifier("operation", operation, 128)?;
        if !(MIN_LEASE_TTL_SECS..=MAX_LEASE_TTL_SECS).contains(&ttl_secs) {
            return Err(format!(
                "lease ttl_secs must be between {MIN_LEASE_TTL_SECS} and {MAX_LEASE_TTL_SECS}"
            ));
        }
        let meta = self
            .handles
            .iter()
            .find(|h| h.handle == handle_clean)
            .ok_or_else(|| format!("unknown synthetic handle '{handle_clean}'"))?;
        if meta.scope != scope_clean {
            return Err(format!(
                "scope mismatch: handle scoped to '{}', requested '{}'",
                meta.scope, scope_clean
            ));
        }
        let lease = VaultLease {
            lease_id: format!("lease-{}", generate_random_hex(8)),
            handle: handle_clean,
            scope: scope_clean,
            session_id: session_clean,
            operation: op_clean,
            nonce: format!("vn-{}", generate_random_hex(16)),
            issued_at_unix: now_unix,
            expires_at_unix: now_unix.saturating_add(ttl_secs),
            revoked: false,
            used: false,
        };
        if self.leases.len() >= MAX_VAULT_LEASES {
            let remove_n = self.leases.len() + 1 - MAX_VAULT_LEASES;
            self.leases.drain(0..remove_n);
        }
        self.leases.push(lease.clone());
        Ok(lease)
    }

    pub fn revoke_lease_at(&mut self, lease_id: &str) -> Result<VaultLease, String> {
        let id = lease_id.trim();
        let lease = self
            .leases
            .iter_mut()
            .find(|l| l.lease_id == id)
            .ok_or_else(|| format!("unknown lease '{id}'"))?;
        lease.revoked = true;
        Ok(lease.clone())
    }

    pub fn verify_lease_at(
        &mut self,
        lease_id: &str,
        scope: &str,
        session_id: &str,
        operation: &str,
        nonce: &str,
        now_unix: u64,
    ) -> VaultVerifyResult {
        let id = lease_id.trim();
        let nonce_clean = nonce.trim();
        let deny = |reason: &str| VaultVerifyResult {
            ok: false,
            lease_id: id.to_string(),
            reason: reason.to_string(),
            handle: None,
            scope: None,
            session_id: None,
            operation: None,
        };
        if nonce_clean.is_empty() {
            return deny("missing nonce");
        }
        if self.consumed_nonces.iter().any(|n| n == nonce_clean) {
            return deny("replay detected: nonce already consumed");
        }
        let Some(idx) = self.leases.iter().position(|l| l.lease_id == id) else {
            return deny("unknown lease");
        };
        let lease = self.leases[idx].clone();
        if lease.revoked {
            return deny("lease revoked");
        }
        if lease.used {
            return deny("lease already used");
        }
        if now_unix >= lease.expires_at_unix {
            return deny("lease expired");
        }
        if lease.scope != scope.trim() {
            return deny("scope mismatch");
        }
        if lease.session_id != session_id.trim() {
            return deny("session_id mismatch");
        }
        if lease.operation != operation.trim() {
            return deny("operation mismatch");
        }
        if lease.nonce != nonce_clean {
            return deny("invalid nonce");
        }

        self.leases[idx].used = true;
        self.push_consumed_nonce(nonce_clean);
        VaultVerifyResult {
            ok: true,
            lease_id: lease.lease_id,
            reason: "authorized single-use synthetic lease".into(),
            handle: Some(lease.handle),
            scope: Some(lease.scope),
            session_id: Some(lease.session_id),
            operation: Some(lease.operation),
        }
    }
}

fn with_locked_vault<T, F>(data_root: Option<&Path>, f: F) -> Result<T, String>
where
    F: FnOnce(&mut VaultState) -> Result<T, String>,
{
    let state_path = resolve_vault_state_path(data_root);
    if let Some(parent) = state_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create vault directory {}: {e}", parent.display()))?;
    }
    let lock_path = state_path.with_extension("lock");
    let lock_file = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(&lock_path)
        .map_err(|e| format!("cannot open vault lock {}: {e}", lock_path.display()))?;
    lock_file
        .lock_exclusive()
        .map_err(|e| format!("cannot acquire vault lock: {e}"))?;
    let res = (|| {
        let mut st = VaultState::load_from_path(&state_path)?;
        let out = f(&mut st)?;
        st.save_to_path(&state_path)?;
        Ok(out)
    })();
    let _ = FileExt::unlock(&lock_file);
    res
}

pub fn list_vault_state(data_root: Option<&Path>) -> Result<Value, String> {
    with_locked_vault(data_root, |st| {
        Ok(json!({
            "synthetic_only": true,
            "os_keychain_touched": false,
            "state_path": resolve_vault_state_path(data_root).to_string_lossy(),
            "handles": st.handles.iter().map(SyntheticHandleMeta::to_json).collect::<Vec<_>>(),
            "leases": st.leases.iter().map(VaultLease::to_redacted_json).collect::<Vec<_>>(),
            "consumed_nonce_count": st.consumed_nonces.len(),
        }))
    })
}

pub fn register_synthetic_handle(
    data_root: Option<&Path>,
    label: &str,
    scope: &str,
    kind: &str,
    explicit_handle: Option<&str>,
) -> Result<SyntheticHandleMeta, String> {
    let now = now_unix_secs();
    with_locked_vault(data_root, |st| {
        st.register_synthetic_at(label, scope, kind, explicit_handle, now)
    })
}

pub fn issue_lease(
    data_root: Option<&Path>,
    handle: &str,
    scope: &str,
    session_id: &str,
    operation: &str,
    ttl_secs: u64,
) -> Result<VaultLease, String> {
    let now = now_unix_secs();
    with_locked_vault(data_root, |st| {
        st.issue_lease_at(handle, scope, session_id, operation, ttl_secs, now)
    })
}

pub fn verify_lease(
    data_root: Option<&Path>,
    lease_id: &str,
    scope: &str,
    session_id: &str,
    operation: &str,
    nonce: &str,
) -> Result<VaultVerifyResult, String> {
    let now = now_unix_secs();
    with_locked_vault(data_root, |st| {
        Ok(st.verify_lease_at(lease_id, scope, session_id, operation, nonce, now))
    })
}

pub fn revoke_lease(data_root: Option<&Path>, lease_id: &str) -> Result<VaultLease, String> {
    with_locked_vault(data_root, |st| st.revoke_lease_at(lease_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(suffix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "orchestra-vault-{suffix}-{}-{nanos}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn vault_persists_across_calls_and_enforces_session_operation_and_replay() {
        let root = temp_root("persist");
        let meta = register_synthetic_handle(
            Some(&root),
            "Test Local Inference",
            "ollama:loopback",
            "api_key",
            None,
        )
        .unwrap();
        assert_eq!(meta.handle, "cred://synthetic/test-local-inference");
        assert!(meta.synthetic);

        let lease = issue_lease(
            Some(&root),
            &meta.handle,
            "ollama:loopback",
            "ses-alpha-1",
            "chat.infer",
            60,
        )
        .unwrap();

        // Wrong session must fail closed WITHOUT consuming the lease.
        let bad_ses = verify_lease(
            Some(&root),
            &lease.lease_id,
            "ollama:loopback",
            "ses-other",
            "chat.infer",
            &lease.nonce,
        )
        .unwrap();
        assert!(!bad_ses.ok);
        assert!(bad_ses.reason.contains("session_id"));

        // Wrong operation must fail closed WITHOUT consuming the lease.
        let bad_op = verify_lease(
            Some(&root),
            &lease.lease_id,
            "ollama:loopback",
            "ses-alpha-1",
            "fs.write",
            &lease.nonce,
        )
        .unwrap();
        assert!(!bad_op.ok);
        assert!(bad_op.reason.contains("operation"));

        // Wrong scope must fail closed.
        let bad_scope = verify_lease(
            Some(&root),
            &lease.lease_id,
            "forge:write",
            "ses-alpha-1",
            "chat.infer",
            &lease.nonce,
        )
        .unwrap();
        assert!(!bad_scope.ok);
        assert!(bad_scope.reason.contains("scope"));

        // Valid verification succeeds once.
        let ok = verify_lease(
            Some(&root),
            &lease.lease_id,
            "ollama:loopback",
            "ses-alpha-1",
            "chat.infer",
            &lease.nonce,
        )
        .unwrap();
        assert!(ok.ok);
        assert_eq!(ok.handle.as_deref(), Some(meta.handle.as_str()));

        // Replay against persisted vault-state.json must fail closed.
        let replay = verify_lease(
            Some(&root),
            &lease.lease_id,
            "ollama:loopback",
            "ses-alpha-1",
            "chat.infer",
            &lease.nonce,
        )
        .unwrap();
        assert!(!replay.ok);
        assert!(replay.reason.contains("replay"));

        let listed = list_vault_state(Some(&root)).unwrap();
        assert_eq!(listed["synthetic_only"], true);
        assert_eq!(listed["os_keychain_touched"], false);
        assert!(listed["consumed_nonce_count"].as_u64().unwrap() >= 1);
        assert!(resolve_vault_state_path(Some(&root)).is_file());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn vault_rejects_raw_secrets_expiry_revocation_and_bad_ttl() {
        let root = temp_root("secrets");
        // Reject raw secret shapes in handle, label, scope, session, operation.
        assert!(register_synthetic_handle(
            Some(&root),
            "sk-1234567890abcdef",
            "ollama:loopback",
            "api_key",
            None
        )
        .is_err());
        assert!(register_synthetic_handle(
            Some(&root),
            "Valid Label",
            "ollama:loopback",
            "api_key",
            Some("cred://real/my-secret")
        )
        .is_err());
        assert!(register_synthetic_handle(
            Some(&root),
            "Valid Label",
            "ollama:loopback",
            "api_key",
            Some("cred://synthetic/ghp_1234567890abcdef")
        )
        .is_err());

        let meta =
            register_synthetic_handle(Some(&root), "Forge Read", "forge:read", "ssh_key", None)
                .unwrap();
        assert!(issue_lease(
            Some(&root),
            &meta.handle,
            "forge:read",
            "ses-1",
            "git.status",
            0
        )
        .is_err());
        assert!(issue_lease(
            Some(&root),
            &meta.handle,
            "forge:read",
            "ses-1",
            "git.status",
            3600
        )
        .is_err());
        assert!(issue_lease(
            Some(&root),
            &meta.handle,
            "forge:write",
            "ses-1",
            "git.status",
            30
        )
        .is_err());

        // Revocation fails closed.
        let l1 = issue_lease(
            Some(&root),
            &meta.handle,
            "forge:read",
            "ses-1",
            "git.status",
            30,
        )
        .unwrap();
        revoke_lease(Some(&root), &l1.lease_id).unwrap();
        let rev_res = verify_lease(
            Some(&root),
            &l1.lease_id,
            "forge:read",
            "ses-1",
            "git.status",
            &l1.nonce,
        )
        .unwrap();
        assert!(!rev_res.ok);
        assert!(rev_res.reason.contains("revoked"));

        // Expiry fails closed using deterministic timestamp test.
        let mut st = VaultState::default();
        st.seed_defaults_if_empty(100);
        let l2 = st
            .issue_lease_at(
                "cred://synthetic/demo-ollama-loopback",
                "ollama:loopback",
                "ses-exp",
                "chat.infer",
                10,
                1000,
            )
            .unwrap();
        let exp_res = st.verify_lease_at(
            &l2.lease_id,
            "ollama:loopback",
            "ses-exp",
            "chat.infer",
            &l2.nonce,
            1010,
        );
        assert!(!exp_res.ok);
        assert!(exp_res.reason.contains("expired"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn vault_list_redacts_raw_nonces_gen_sec_01() {
        let root = temp_root("redact-nonce");
        let h = register_synthetic_handle(Some(&root), "Demo", "forge:read", "api_key", None)
            .unwrap();
        let lease =
            issue_lease(Some(&root), &h.handle, "forge:read", "ses-redact", "git.status", 60)
                .unwrap();
        assert!(lease.nonce.starts_with("vn-"));
        let listed = list_vault_state(Some(&root)).unwrap();
        let serialized = listed.to_string();
        assert!(
            !serialized.contains(&lease.nonce),
            "vault list must not disclose raw nonce"
        );
        assert_eq!(listed["leases"][0]["nonce_redacted"], true);
        let _ = fs::remove_dir_all(&root);
    }
}
