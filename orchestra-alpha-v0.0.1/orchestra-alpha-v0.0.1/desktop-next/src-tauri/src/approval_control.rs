// SPDX-License-Identifier: Apache-2.0
//! Approval token cache, SEC-05 WebView resolution boundary, and Emergency Stop
//! generation-counter admission barrier for Tauri native commands.
//!
//! Actual Shield policy and persistent approval enforcement remains in Rust Core;
//! this module coordinates desktop-side token caching and prevents concurrent
//! admission races during Emergency Stop.

use crate::core_process::run_core_json;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

pub(crate) struct ApprovalControlState {
    tokens: HashMap<String, (String, String)>,
    generation: u64,
    emergency_stopped: bool,
}

#[derive(Clone)]
pub(crate) struct ApprovalTokens(pub(crate) Arc<Mutex<ApprovalControlState>>);

impl ApprovalTokens {
    pub(crate) fn new() -> Self {
        Self(Arc::new(Mutex::new(ApprovalControlState {
            tokens: HashMap::new(),
            generation: 0,
            emergency_stopped: false,
        })))
    }

    /// Returns the current admission generation if Emergency Stop is not active.
    pub(crate) fn current_generation_if_active(&self) -> Result<u64, String> {
        let guard = self
            .0
            .lock()
            .map_err(|_| "approval control lock poisoned".to_string())?;
        if guard.emergency_stopped {
            return Err(
                "Emergency Stop is active; new privileged approvals and executions are blocked"
                    .into(),
            );
        }
        Ok(guard.generation)
    }

    /// Inserts a resolved approval token ONLY if Emergency Stop has not fired since
    /// `expected_gen` was observed.
    pub(crate) fn insert_if_generation(
        &self,
        approval_id: &str,
        nonce: String,
        token: String,
        expected_gen: u64,
    ) -> Result<(), String> {
        let mut guard = self
            .0
            .lock()
            .map_err(|_| "approval control lock poisoned".to_string())?;
        if guard.emergency_stopped || guard.generation != expected_gen {
            return Err("Emergency Stop invalidated in-flight approval resolution".into());
        }
        if guard.tokens.len() >= 256 {
            guard.tokens.clear();
        }
        guard
            .tokens
            .insert(approval_id.trim().to_string(), (nonce, token));
        Ok(())
    }

    /// Atomically removes a cached token for single-use consumption, failing closed
    /// when Emergency Stop is active.
    pub(crate) fn take_for_consumption(
        &self,
        approval_id: &str,
    ) -> Result<Option<(String, String)>, String> {
        let mut guard = self
            .0
            .lock()
            .map_err(|_| "approval control lock poisoned".to_string())?;
        if guard.emergency_stopped {
            return Err("Emergency Stop is active; approval consumption is blocked".into());
        }
        Ok(guard.tokens.remove(approval_id.trim()))
    }

    pub(crate) fn remove(&self, approval_id: &str) {
        if let Ok(mut guard) = self.0.lock() {
            guard.tokens.remove(approval_id.trim());
        }
    }

    /// Atomically activates Emergency Stop, bumps the generation counter to reject
    /// any in-flight approval resolutions, and purges all cached tokens.
    pub(crate) fn trigger_emergency_stop(&self) -> u64 {
        if let Ok(mut guard) = self.0.lock() {
            guard.emergency_stopped = true;
            guard.generation = guard.generation.wrapping_add(1);
            guard.tokens.clear();
            guard.generation
        } else {
            u64::MAX
        }
    }

    #[cfg(test)]
    pub(crate) fn resume_after_stop(&self) {
        if let Ok(mut guard) = self.0.lock() {
            guard.emergency_stopped = false;
            guard.generation = guard.generation.wrapping_add(1);
        }
    }
}

/// SEC-05: Enforces the native approval resolution boundary for WebView IPC calls.
/// Denial/revocation is permitted from WebView; approval fails closed unless an
/// out-of-band host secret matches in constant time, and the secret is NEVER
/// forwarded as `--reason` to `orchestra-core` or audit logs.
pub(crate) fn authorize_webview_approval_resolution(
    decision: &str,
    reason: Option<&str>,
    host_secret: &str,
) -> Result<Option<String>, String> {
    let norm_decision = decision.trim().to_ascii_lowercase();
    if norm_decision == "deny" || norm_decision == "revoke" {
        let cleaned = reason.map(str::trim).filter(|s| !s.is_empty()).map(|s| {
            if !host_secret.is_empty() && s.contains(host_secret) {
                "operator-action".to_string()
            } else {
                s.to_string()
            }
        });
        return Ok(cleaned);
    }
    let provided = reason.unwrap_or("").trim();
    let authorized = !host_secret.is_empty()
        && host_secret.len() == provided.len()
        && host_secret
            .as_bytes()
            .iter()
            .zip(provided.as_bytes())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0;
    if !authorized {
        return Err(
            "SEC-05 containment: WebView self-approval is disabled; approve privileged actions via the native CLI (`orchestra-core shield approval-resolve`) until an OS-native confirmation dialog is integrated."
                .into(),
        );
    }
    Ok(Some("out-of-band-operator-approved".to_string()))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn consume_shield_approval_via_core(
    tokens: &ApprovalTokens,
    store_path: &Path,
    audit_path: &Path,
    approval_id: &str,
    action: &str,
    resource: &str,
    scope: &str,
    content_sha256: Option<&str>,
    explicit_nonce: Option<&str>,
) -> Result<(), String> {
    let trimmed_id = approval_id.trim();
    if trimmed_id.is_empty() {
        return Err("approval_id is required".into());
    }
    let stored = tokens.take_for_consumption(trimmed_id)?;
    let (nonce, token_opt) = match (
        explicit_nonce.map(str::trim).filter(|s| !s.is_empty()),
        stored,
    ) {
        (Some(n), Some((_, tok))) => (n.to_string(), Some(tok)),
        (Some(n), None) => (n.to_string(), None),
        (None, Some((n, tok))) => (n, Some(tok)),
        (None, None) => {
            return Err(
                "approval must be resolved via Shield approval queue before execution".into(),
            )
        }
    };
    let mut args = vec![
        "shield".to_string(),
        "approval-consume".to_string(),
        "--store".to_string(),
        store_path.to_string_lossy().into_owned(),
        "--audit".to_string(),
        audit_path.to_string_lossy().into_owned(),
        "--id".to_string(),
        trimmed_id.to_string(),
        "--action".to_string(),
        action.to_string(),
        "--resource".to_string(),
        resource.to_string(),
        "--scope".to_string(),
        scope.to_string(),
        "--nonce".to_string(),
        nonce,
    ];
    if let Some(tok) = token_opt {
        args.push("--token".into());
        args.push(tok);
    }
    if let Some(sha) = content_sha256 {
        args.push("--content-sha256".into());
        args.push(sha.to_string());
    }
    let _ = run_core_json(&args, "shield approval-consume")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sec05_approval_boundary_blocks_self_approval_and_never_forwards_secret() {
        // 1. Default empty host secret: WebView self-approval MUST fail closed
        assert!(authorize_webview_approval_resolution("approve", None, "").is_err());
        assert!(authorize_webview_approval_resolution("approve", Some("anything"), "").is_err());

        // 2. Wrong secret: rejected
        assert!(
            authorize_webview_approval_resolution("approve", Some("wrong"), "host-sec").is_err()
        );

        // 3. Deny/revoke permitted from WebView; accidental secret substring redacted
        assert_eq!(
            authorize_webview_approval_resolution("deny", Some("user declined"), "host-sec"),
            Ok(Some("user declined".to_string()))
        );
        assert_eq!(
            authorize_webview_approval_resolution("revoke", Some("leaked host-sec"), "host-sec"),
            Ok(Some("operator-action".to_string()))
        );

        // 4. Valid out-of-band secret succeeds AND NEVER forwards the secret as --reason
        let safe_reason =
            authorize_webview_approval_resolution("approve", Some("host-sec"), "host-sec")
                .expect("matching out-of-band secret should authorize");
        assert_eq!(
            safe_reason.as_deref(),
            Some("out-of-band-operator-approved")
        );
        assert!(!safe_reason.unwrap().contains("host-sec"));
    }

    #[test]
    fn emergency_stop_generation_barrier_blocks_stale_insert_and_consumption() {
        let store = ApprovalTokens::new();
        let gen0 = store
            .current_generation_if_active()
            .expect("initially active");
        store
            .insert_if_generation("apr-1", "n1".into(), "t1".into(), gen0)
            .expect("valid insert before stop");

        // Concurrent Emergency Stop fires while another approval resolution was in-flight at gen0
        let gen1 = store.trigger_emergency_stop();
        assert_ne!(gen0, gen1);

        // Stale in-flight resolution MUST NOT be cached
        assert!(store
            .insert_if_generation("apr-2", "n2".into(), "t2".into(), gen0)
            .is_err());
        // New admission and token consumption MUST fail closed while stopped
        assert!(store.current_generation_if_active().is_err());
        assert!(store.take_for_consumption("apr-1").is_err());

        // After explicit resume, old apr-1 token remains purged (cannot be replayed)
        store.resume_after_stop();
        assert_eq!(store.take_for_consumption("apr-1"), Ok(None));
    }
}
