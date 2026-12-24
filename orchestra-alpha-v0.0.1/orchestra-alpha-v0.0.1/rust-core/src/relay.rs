// SPDX-License-Identifier: Apache-2.0
//! Orchestra Relay — safe task handoff packets and controlled provider fallback.
//!
//! Guarantees:
//! - Never transfers credentials, tokens, hidden model reasoning, or secret keys.
//! - Never silently upgrades to paid providers or bypasses exhausted budgets.
//! - Preserves exact failure reason and leaves unknown provider quotas as `None`.
#![allow(dead_code)]

use serde_json::{json, Value};

const FORBIDDEN_HANDOFF_KEYS: &[&str] = &[
    "api_key",
    "apikey",
    "password",
    "secret",
    "token",
    "authorization",
    "cookie",
    "credential",
    "private_key",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandoffPacket {
    pub objective: String,
    pub task_state: String,
    pub git_commit: Option<String>,
    pub changed_files: Vec<String>,
    pub test_summary: String,
    pub known_defects: Vec<String>,
    pub remaining_work: Vec<String>,
    pub pending_approvals: Vec<String>,
    pub remaining_request_budget: Option<u64>,
}

impl HandoffPacket {
    /// Reject packets containing obvious credential markers before serialization.
    pub fn validate_no_secrets(&self) -> Result<(), String> {
        let mut haystacks = vec![
            self.objective.as_str(),
            self.task_state.as_str(),
            self.test_summary.as_str(),
        ];
        for s in &self.changed_files {
            haystacks.push(s.as_str());
        }
        for s in &self.known_defects {
            haystacks.push(s.as_str());
        }
        for s in &self.remaining_work {
            haystacks.push(s.as_str());
        }
        for text in haystacks {
            let low = text.to_ascii_lowercase();
            for pat in ["gho_", "sk-", "begin private key", "bearer ", "akia"] {
                if low.contains(pat) {
                    return Err(format!(
                        "handoff packet contains forbidden secret pattern '{pat}'"
                    ));
                }
            }
            for key in FORBIDDEN_HANDOFF_KEYS {
                let marker = format!("{key}=");
                if low.contains(&marker) {
                    return Err(format!(
                        "handoff packet contains forbidden key assignment '{key}='"
                    ));
                }
            }
        }
        Ok(())
    }

    pub fn to_json(&self) -> Result<Value, String> {
        self.validate_no_secrets()?;
        Ok(json!({
            "schema": "orchestra-relay-handoff/2.1",
            "objective": self.objective,
            "task_state": self.task_state,
            "git_commit": self.git_commit,
            "changed_files": self.changed_files,
            "test_summary": self.test_summary,
            "known_defects": self.known_defects,
            "remaining_work": self.remaining_work,
            "pending_approvals": self.pending_approvals,
            "remaining_request_budget": self.remaining_request_budget,
            "includes_hidden_reasoning": false,
            "includes_credentials": false,
        }))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderCandidate {
    pub id: String,
    pub authorized: bool,
    pub healthy: bool,
    pub is_paid: bool,
    pub quota_remaining: Option<u64>, // None means Unknown (never invented)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FallbackDecision {
    pub original_provider: String,
    pub failure_reason: String,
    pub selected_provider: Option<String>,
    pub quota_remaining: Option<u64>,
    pub rejected: Vec<(String, String)>,
}

/// Select an authorized, healthy fallback provider without silently activating
/// paid models or exceeding the remaining request budget.
pub fn select_fallback(
    original_provider: &str,
    failure_reason: &str,
    candidates: &[ProviderCandidate],
    allow_paid: bool,
    remaining_budget: u64,
    retries_used: u32,
    max_retries: u32,
) -> FallbackDecision {
    let mut rejected = Vec::new();
    if remaining_budget == 0 {
        return FallbackDecision {
            original_provider: original_provider.into(),
            failure_reason: failure_reason.into(),
            selected_provider: None,
            quota_remaining: None,
            rejected: vec![("budget".into(), "remaining_budget is zero".into())],
        };
    }
    if retries_used >= max_retries {
        return FallbackDecision {
            original_provider: original_provider.into(),
            failure_reason: failure_reason.into(),
            selected_provider: None,
            quota_remaining: None,
            rejected: vec![("retries".into(), "max_retries reached".into())],
        };
    }

    for c in candidates {
        if c.id == original_provider {
            rejected.push((c.id.clone(), "same as failed provider".into()));
            continue;
        }
        if !c.authorized {
            rejected.push((c.id.clone(), "not authorized".into()));
            continue;
        }
        if !c.healthy {
            rejected.push((c.id.clone(), "unhealthy".into()));
            continue;
        }
        if c.is_paid && !allow_paid {
            rejected.push((
                c.id.clone(),
                "paid provider blocked without approval".into(),
            ));
            continue;
        }
        if c.quota_remaining == Some(0) {
            rejected.push((c.id.clone(), "provider quota exhausted".into()));
            continue;
        }
        return FallbackDecision {
            original_provider: original_provider.into(),
            failure_reason: failure_reason.into(),
            selected_provider: Some(c.id.clone()),
            quota_remaining: c.quota_remaining,
            rejected,
        };
    }

    FallbackDecision {
        original_provider: original_provider.into(),
        failure_reason: failure_reason.into(),
        selected_provider: None,
        quota_remaining: None,
        rejected,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handoff_packet_rejects_secrets_and_omits_hidden_reasoning() {
        let ok = HandoffPacket {
            objective: "Complete AIE memory planner".into(),
            task_state: "in_progress".into(),
            git_commit: Some("6697d9c".into()),
            changed_files: vec!["rust-core/src/aie.rs".into()],
            test_summary: "145/145 passed".into(),
            known_defects: vec![],
            remaining_work: vec!["wire backend".into()],
            pending_approvals: vec![],
            remaining_request_budget: Some(5),
        };
        let j = ok.to_json().unwrap();
        assert_eq!(j["includes_credentials"], false);
        assert_eq!(j["includes_hidden_reasoning"], false);

        let mut bad = ok;
        bad.test_summary = "leak api_key=abc123".into();
        assert!(bad.to_json().is_err());
    }

    #[test]
    fn fallback_blocks_paid_unhealthy_and_exhausted_providers() {
        let candidates = vec![
            ProviderCandidate {
                id: "primary".into(),
                authorized: true,
                healthy: false,
                is_paid: false,
                quota_remaining: None,
            },
            ProviderCandidate {
                id: "paid-cloud".into(),
                authorized: true,
                healthy: true,
                is_paid: true,
                quota_remaining: Some(100),
            },
            ProviderCandidate {
                id: "exhausted-free".into(),
                authorized: true,
                healthy: true,
                is_paid: false,
                quota_remaining: Some(0),
            },
            ProviderCandidate {
                id: "backup-free".into(),
                authorized: true,
                healthy: true,
                is_paid: false,
                quota_remaining: None,
            },
        ];
        let dec = select_fallback("primary", "timeout", &candidates, false, 3, 0, 2);
        assert_eq!(dec.selected_provider.as_deref(), Some("backup-free"));
        assert_eq!(dec.quota_remaining, None); // Unknown stays None
        assert_eq!(dec.rejected.len(), 3);

        let no_budget = select_fallback("primary", "timeout", &candidates, false, 0, 0, 2);
        assert!(no_budget.selected_provider.is_none());

        let maxed_retries = select_fallback("primary", "timeout", &candidates, false, 3, 2, 2);
        assert!(maxed_retries.selected_provider.is_none());
    }
}
