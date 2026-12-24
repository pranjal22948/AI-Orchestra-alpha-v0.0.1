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
}
