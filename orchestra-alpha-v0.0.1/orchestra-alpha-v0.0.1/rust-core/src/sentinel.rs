// SPDX-License-Identifier: Apache-2.0
//! Orchestra Sentinel — privileged system-intelligence permission model & lease gate.
//!
//! Security invariants:
//! - Never runs Orchestra itself as root/Administrator.
//! - Agents cannot approve their own elevation (`approver_id != agent_id`).
//! - `Administrator` and `Recovery` modes require explicit separate human approval
//!   and an active, unexpired, unrevoked, target-bound `PrivilegeLease`.
//! - Never stores passwords in leases or previews; never promises rollback for
//!   irreversible operations.
#![allow(dead_code)]

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PermissionMode {
    Observer,
    Assistant,
    Developer,
    Administrator,
    Recovery,
}

impl PermissionMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Observer => "observer",
            Self::Assistant => "assistant",
            Self::Developer => "developer",
            Self::Administrator => "administrator",
            Self::Recovery => "recovery",
        }
    }

    pub fn requires_elevation(self) -> bool {
        matches!(self, Self::Administrator | Self::Recovery)
    }

    pub fn requires_per_action_human_approval(self) -> bool {
        matches!(self, Self::Recovery)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RiskLevel {
    Low,
    Medium,
    High,
    Critical,
}

impl RiskLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Critical => "critical",
        }
    }
}

#[derive(Clone, Debug)]
pub struct PrivilegeLease {
    pub lease_id: String,
    pub agent_id: String,
    pub approver_id: String,
    pub mode: PermissionMode,
    pub allowed_executable: String,
    pub target_resource: String,
    pub expires_at_epoch: u64,
    pub max_uses: u32,
    pub uses_consumed: u32,
    pub revoked: bool,
}

impl PrivilegeLease {
    pub fn is_self_approved(&self) -> bool {
        self.agent_id
            .trim()
            .eq_ignore_ascii_case(self.approver_id.trim())
    }
}

#[derive(Clone, Debug)]
pub struct ActionPreview {
    pub executable: String,
    pub args: Vec<String>,
    pub target_resource: String,
    pub required_mode: PermissionMode,
    pub risk: RiskLevel,
    pub reversible: bool,
    pub backup_required: bool,
    pub verification_step: String,
    pub rollback_note: Option<String>,
}

impl ActionPreview {
    pub fn to_json(&self) -> Value {
        json!({
            "executable": self.executable,
            "args": self.args,
            "target_resource": self.target_resource,
            "required_mode": self.required_mode.as_str(),
            "risk": self.risk.as_str(),
            "reversible": self.reversible,
            "backup_required": self.backup_required,
            "verification_step": self.verification_step,
            "rollback_note": if self.reversible { self.rollback_note.clone() } else { None },
            "preview_is_exhaustive_guarantee": false,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeaseDecision {
    pub allowed: bool,
    pub reason: String,
}

/// Evaluate whether an elevated or scoped action may proceed under `lease`.
pub fn evaluate_privileged_action(
    lease: &PrivilegeLease,
    action: &ActionPreview,
    now_epoch: u64,
    separate_human_confirmed: bool,
) -> LeaseDecision {
    if lease.revoked {
        return LeaseDecision {
            allowed: false,
            reason: "privilege lease has been revoked".into(),
        };
    }
    if lease.is_self_approved() {
        return LeaseDecision {
            allowed: false,
            reason: "agents cannot approve their own privilege elevation".into(),
        };
    }
    if now_epoch >= lease.expires_at_epoch {
        return LeaseDecision {
            allowed: false,
            reason: "privilege lease has expired".into(),
        };
    }
    if lease.uses_consumed >= lease.max_uses {
        return LeaseDecision {
            allowed: false,
            reason: "privilege lease usage limit exhausted".into(),
        };
    }
    if lease.mode < action.required_mode {
        return LeaseDecision {
            allowed: false,
            reason: format!(
                "lease mode '{}' is insufficient for required mode '{}'",
                lease.mode.as_str(),
                action.required_mode.as_str()
            ),
        };
    }
    if lease.allowed_executable != action.executable {
        return LeaseDecision {
            allowed: false,
            reason: "action executable does not match leased executable".into(),
        };
    }
    if lease.target_resource != action.target_resource {
        return LeaseDecision {
            allowed: false,
            reason: "action target resource does not match leased resource".into(),
        };
    }
    if action.required_mode.requires_per_action_human_approval() && !separate_human_confirmed {
        return LeaseDecision {
            allowed: false,
            reason: "recovery-mode action requires separate per-action human confirmation".into(),
        };
    }
    if action.required_mode.requires_elevation() && !separate_human_confirmed {
        return LeaseDecision {
            allowed: false,
            reason: "elevated action requires explicit human confirmation".into(),
        };
    }
    LeaseDecision {
        allowed: true,
        reason: "authorized by scoped privilege lease".into(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IsolationMatrixEntry {
    pub id: String,
    pub layer: String,
    pub state: String,
    pub enforced: bool,
    pub note: String,
}

impl IsolationMatrixEntry {
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "layer": self.layer,
            "state": self.state,
            "enforced": self.enforced,
            "note": self.note,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SentinelDiagnostics {
    pub running_as_root: bool,
    pub sentinel_mode: String,
    pub strict_sandbox_mode: bool,
    pub bwrap_installed: bool,
    pub bwrap_version: Option<String>,
    pub bwrap_probe_ok: bool,
    pub podman_installed: bool,
    pub polkit_present: bool,
    pub audit_chain_present: bool,
    pub matrix: Vec<IsolationMatrixEntry>,
    pub note: String,
}

impl SentinelDiagnostics {
    pub fn to_json(&self) -> Value {
        json!({
            "running_as_root": self.running_as_root,
            "sentinel_mode": self.sentinel_mode,
            "strict_sandbox_mode": false, // Non-negotiable until full execution-path isolation is proven.
            "bwrap_installed": self.bwrap_installed,
            "bwrap_version": self.bwrap_version,
            "bwrap_probe_ok": self.bwrap_probe_ok,
            "podman_installed": self.podman_installed,
            "polkit_present": self.polkit_present,
            "audit_chain_present": self.audit_chain_present,
            "matrix": self.matrix.iter().map(IsolationMatrixEntry::to_json).collect::<Vec<_>>(),
            "note": self.note,
        })
    }
}

fn check_running_as_root() -> bool {
    #[cfg(unix)]
    {
        if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
            for line in status.lines() {
                if let Some(rest) = line.strip_prefix("Uid:") {
                    if rest.split_whitespace().any(|id| id == "0") {
                        return true;
                    }
                    return false;
                }
            }
        }
        Command::new("id")
            .arg("-u")
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "0")
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        false
    }
}

fn default_audit_candidate() -> PathBuf {
    let cfg = crate::storage::StorageConfig::default_platform();
    let in_audit = cfg.audit_dir.join("shield-audit.jsonl");
    if in_audit.is_file() {
        return in_audit;
    }
    let in_root = cfg.data_root.join("shield-audit.jsonl");
    if in_root.is_file() {
        return in_root;
    }
    in_audit
}

pub fn build_isolation_matrix(
    bwrap_installed: bool,
    bwrap_version: Option<&str>,
    bwrap_probe_ok: bool,
    podman_installed: bool,
    polkit_present: bool,
    audit_chain_present: bool,
) -> Vec<IsolationMatrixEntry> {
    vec![
        IsolationMatrixEntry {
            id: "shield_policy".into(),
            layer: "Shield Policy & Approval Gate".into(),
            state: "enforced".into(),
            enforced: true,
            note: "Default-deny policy engine + typed IPC + single-use scoped approvals.".into(),
        },
        IsolationMatrixEntry {
            id: "bubblewrap_probe".into(),
            layer: "Bubblewrap (bwrap) Namespace Probe".into(),
            state: if bwrap_probe_ok {
                "probe_ok_unattached".into()
            } else if bwrap_installed {
                "installed_probe_blocked".into()
            } else {
                "absent".into()
            },
            enforced: false,
            note: match (bwrap_installed, bwrap_version, bwrap_probe_ok) {
                (true, Some(v), true) => format!(
                    "{v} probe succeeded, but not yet enforced across every child execution path."
                ),
                (true, _, false) => "bwrap installed, but user-namespace probe failed.".into(),
                _ => "bwrap binary not found on PATH.".into(),
            },
        },
        IsolationMatrixEntry {
            id: "rootless_podman".into(),
            layer: "Rootless Container (Podman)".into(),
            state: if podman_installed {
                "detected_unused".into()
            } else {
                "absent".into()
            },
            enforced: false,
            note: if podman_installed {
                "Rootless podman binary detected; container isolation is not attached to runtime."
            } else {
                "Podman not installed."
            }
            .into(),
        },
        IsolationMatrixEntry {
            id: "polkit_pkexec".into(),
            layer: "Polkit Privilege Escalation (pkexec)".into(),
            state: if polkit_present {
                "present_unused".into()
            } else {
                "absent".into()
            },
            enforced: false,
            note: "Orchestra runs strictly unprivileged; pkexec is never invoked.".into(),
        },
        IsolationMatrixEntry {
            id: "strict_sandbox_mode".into(),
            layer: "Strict OS Sandbox Mode".into(),
            state: "disabled".into(),
            enforced: false,
            note:
                "Kept explicitly disabled until full execution-path isolation is proven end-to-end."
                    .into(),
        },
        IsolationMatrixEntry {
            id: "audit_hash_chain".into(),
            layer: "SHA-256 Audit Log Chain".into(),
            state: if audit_chain_present {
                "active".into()
            } else {
                "empty".into()
            },
            enforced: true,
            note: if audit_chain_present {
                "Tamper-evident SHA-256 hash-chained shield-audit.jsonl present."
            } else {
                "No audit events written yet in active data root."
            }
            .into(),
        },
    ]
}

pub fn probe_diagnostics(audit_path: Option<&Path>) -> SentinelDiagnostics {
    let running_as_root = check_running_as_root();
    let bwrap_version = Command::new("bwrap")
        .arg("--version")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty());
    let bwrap_installed = bwrap_version.is_some();
    let bwrap_probe_ok = if bwrap_installed {
        Command::new("bwrap")
            .args([
                "--ro-bind",
                "/usr",
                "/usr",
                "--ro-bind",
                "/lib",
                "/lib",
                "--ro-bind",
                "/lib64",
                "/lib64",
                "--unshare-pid",
                "--die-with-parent",
                "/usr/bin/true",
            ])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    } else {
        false
    };
    let podman_installed = Command::new("podman")
        .arg("--version")
        .output()
        .ok()
        .is_some_and(|o| o.status.success());
    let polkit_present = Path::new("/usr/bin/pkexec").is_file();
    let resolved_audit = audit_path
        .map(Path::to_path_buf)
        .unwrap_or_else(default_audit_candidate);
    let audit_chain_present = resolved_audit.is_file();
    let matrix = build_isolation_matrix(
        bwrap_installed,
        bwrap_version.as_deref(),
        bwrap_probe_ok,
        podman_installed,
        polkit_present,
        audit_chain_present,
    );

    SentinelDiagnostics {
        running_as_root,
        sentinel_mode: "observer".into(),
        strict_sandbox_mode: false,
        bwrap_installed,
        bwrap_version,
        bwrap_probe_ok,
        podman_installed,
        polkit_present,
        audit_chain_present,
        matrix,
        note: "Read-only Observer diagnostics. Strict OS Sandbox Mode remains disabled until full execution-path enforcement is proven.".into(),
    }
}

/// Primary zero-argument Sentinel diagnostics JSON contract for
/// `orchestra-core sentinel diagnostics` and Tauri IPC.
pub fn diagnostics_json() -> Value {
    probe_diagnostics(None).to_json()
}

pub fn diagnostics_json_with_audit(audit_path: Option<&Path>) -> Value {
    probe_diagnostics(audit_path).to_json()
}

pub fn eval_lease_json(input: &Value) -> std::result::Result<Value, String> {
    let parse_mode = |s: &str| -> std::result::Result<PermissionMode, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "observer" => Ok(PermissionMode::Observer),
            "assistant" => Ok(PermissionMode::Assistant),
            "developer" => Ok(PermissionMode::Developer),
            "administrator" => Ok(PermissionMode::Administrator),
            "recovery" => Ok(PermissionMode::Recovery),
            other => Err(format!("unknown permission mode '{other}'")),
        }
    };
    let parse_risk = |s: &str| -> RiskLevel {
        match s.trim().to_ascii_lowercase().as_str() {
            "low" => RiskLevel::Low,
            "high" => RiskLevel::High,
            "critical" => RiskLevel::Critical,
            _ => RiskLevel::Medium,
        }
    };
    let lease_obj = input.get("lease").unwrap_or(input);
    let action_obj = input.get("action").unwrap_or(input);
    let lease = PrivilegeLease {
        lease_id: lease_obj["lease_id"]
            .as_str()
            .unwrap_or("lease-eval")
            .to_string(),
        agent_id: lease_obj["agent_id"].as_str().unwrap_or("").to_string(),
        approver_id: lease_obj["approver_id"].as_str().unwrap_or("").to_string(),
        mode: parse_mode(lease_obj["mode"].as_str().unwrap_or("observer"))?,
        allowed_executable: lease_obj["allowed_executable"]
            .as_str()
            .unwrap_or("")
            .to_string(),
        target_resource: lease_obj["target_resource"]
            .as_str()
            .unwrap_or("")
            .to_string(),
        expires_at_epoch: lease_obj["expires_at_epoch"].as_u64().unwrap_or(0),
        max_uses: lease_obj["max_uses"].as_u64().unwrap_or(1) as u32,
        uses_consumed: lease_obj["uses_consumed"].as_u64().unwrap_or(0) as u32,
        revoked: lease_obj["revoked"].as_bool().unwrap_or(false),
    };
    let action = ActionPreview {
        executable: action_obj["executable"].as_str().unwrap_or("").to_string(),
        args: action_obj["args"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
        target_resource: action_obj["target_resource"]
            .as_str()
            .unwrap_or("")
            .to_string(),
        required_mode: parse_mode(action_obj["required_mode"].as_str().unwrap_or("observer"))?,
        risk: parse_risk(action_obj["risk"].as_str().unwrap_or("medium")),
        reversible: action_obj["reversible"].as_bool().unwrap_or(false),
        backup_required: action_obj["backup_required"].as_bool().unwrap_or(false),
        verification_step: action_obj["verification_step"]
            .as_str()
            .unwrap_or("")
            .to_string(),
        rollback_note: action_obj["rollback_note"].as_str().map(str::to_string),
    };
    let now_epoch = input["now_epoch"].as_u64().unwrap_or_else(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    });
    let confirmed = input["separate_human_confirmed"].as_bool().unwrap_or(false);
    let dec = evaluate_privileged_action(&lease, &action, now_epoch, confirmed);
    Ok(json!({
        "allowed": dec.allowed,
        "reason": dec.reason,
        "strict_sandbox_mode": false,
        "action_preview": action.to_json(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_lease(mode: PermissionMode) -> PrivilegeLease {
        PrivilegeLease {
            lease_id: "lease-001".into(),
            agent_id: "agent-sentinel".into(),
            approver_id: "human-owner".into(),
            mode,
            allowed_executable: "/usr/bin/systemctl".into(),
            target_resource: "ollama.service".into(),
            expires_at_epoch: 1000,
            max_uses: 1,
            uses_consumed: 0,
            revoked: false,
        }
    }

    fn sample_action(mode: PermissionMode, reversible: bool) -> ActionPreview {
        ActionPreview {
            executable: "/usr/bin/systemctl".into(),
            args: vec!["status".into(), "ollama.service".into()],
            target_resource: "ollama.service".into(),
            required_mode: mode,
            risk: RiskLevel::Medium,
            reversible,
            backup_required: false,
            verification_step: "verify exit code 0".into(),
            rollback_note: Some("systemctl start ollama.service".into()),
        }
    }

    #[test]
    fn sentinel_blocks_self_approval_expiry_revocation_and_mismatch() {
        let mut lease = sample_lease(PermissionMode::Administrator);
        let action = sample_action(PermissionMode::Administrator, true);
        assert!(evaluate_privileged_action(&lease, &action, 500, true).allowed);
        assert!(!evaluate_privileged_action(&lease, &action, 500, false).allowed);
        assert!(!evaluate_privileged_action(&lease, &action, 1000, true).allowed);

        lease.approver_id = "agent-sentinel".into();
        assert!(!evaluate_privileged_action(&lease, &action, 500, true).allowed);

        lease.approver_id = "human-owner".into();
        lease.revoked = true;
        assert!(!evaluate_privileged_action(&lease, &action, 500, true).allowed);

        lease.revoked = false;
        let mut wrong_target = action;
        wrong_target.target_resource = "sshd.service".into();
        assert!(!evaluate_privileged_action(&lease, &wrong_target, 500, true).allowed);
    }

    #[test]
    fn irreversible_preview_never_promises_rollback() {
        let act = sample_action(PermissionMode::Recovery, false);
        let j = act.to_json();
        assert!(j["rollback_note"].is_null());
        assert_eq!(j["preview_is_exhaustive_guarantee"], false);

        let lease = sample_lease(PermissionMode::Recovery);
        assert!(!evaluate_privileged_action(&lease, &act, 500, false).allowed);
        assert!(evaluate_privileged_action(&lease, &act, 500, true).allowed);
    }

    #[test]
    fn sentinel_diagnostics_keeps_strict_sandbox_disabled_and_exposes_matrix() {
        let diag = diagnostics_json();
        assert_eq!(diag["strict_sandbox_mode"], false);
        assert_eq!(diag["sentinel_mode"], "observer");
        assert!(diag["running_as_root"].is_boolean());
        assert!(diag["bwrap_installed"].is_boolean());
        assert!(diag["bwrap_probe_ok"].is_boolean());
        assert!(diag["podman_installed"].is_boolean());
        assert!(diag["polkit_present"].is_boolean());
        assert!(diag["audit_chain_present"].is_boolean());
        let matrix = diag["matrix"].as_array().expect("matrix array");
        assert!(matrix.len() >= 5);
        let strict_entry = matrix
            .iter()
            .find(|e| e["id"] == "strict_sandbox_mode")
            .expect("strict_sandbox_mode row");
        assert_eq!(strict_entry["state"], "disabled");
        assert_eq!(strict_entry["enforced"], false);
    }

    #[test]
    fn sentinel_eval_lease_json_validates_and_rejects_self_approval() {
        let bad = json!({
            "lease": {
                "lease_id": "l1",
                "agent_id": "bot",
                "approver_id": "bot",
                "mode": "administrator",
                "allowed_executable": "/usr/bin/true",
                "target_resource": "svc",
                "expires_at_epoch": 9999,
                "max_uses": 1,
                "uses_consumed": 0,
                "revoked": false
            },
            "action": {
                "executable": "/usr/bin/true",
                "args": [],
                "target_resource": "svc",
                "required_mode": "administrator",
                "risk": "high",
                "reversible": false
            },
            "now_epoch": 100,
            "separate_human_confirmed": true
        });
        let out = eval_lease_json(&bad).unwrap();
        assert_eq!(out["allowed"], false);
        assert_eq!(out["strict_sandbox_mode"], false);
    }
}
