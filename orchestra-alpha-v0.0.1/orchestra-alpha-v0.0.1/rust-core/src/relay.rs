// SPDX-License-Identifier: Apache-2.0
//! Orchestra Relay — safe task handoff packets and controlled provider fallback.
//!
//! Guarantees:
//! - Never transfers credentials, tokens, hidden model reasoning, or secret keys.
//! - Never silently upgrades to paid providers or bypasses exhausted budgets.
//! - Preserves exact failure reason and leaves unknown provider quotas as `None`.
#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const FORBIDDEN_HANDOFF_KEYS: &[&str] = &[
    "api_key",
    "apikey",
    "password",
    "passwd",
    "secret",
    "token",
    "authorization",
    "cookie",
    "credential",
    "private_key",
];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HandoffPacket {
    pub objective: String,
    #[serde(alias = "taskState", alias = "state")]
    pub task_state: String,
    #[serde(alias = "gitCommit")]
    pub git_commit: Option<String>,
    #[serde(alias = "changedFiles")]
    pub changed_files: Vec<String>,
    #[serde(alias = "testSummary")]
    pub test_summary: String,
    #[serde(alias = "knownDefects")]
    pub known_defects: Vec<String>,
    #[serde(alias = "remainingWork")]
    pub remaining_work: Vec<String>,
    #[serde(alias = "pendingApprovals")]
    pub pending_approvals: Vec<String>,
    #[serde(alias = "remainingRequestBudget")]
    pub remaining_request_budget: Option<u64>,
}

fn strip_tag_block(input: &str, open_tag: &str, close_tag: &str) -> (String, bool) {
    let mut out = input.to_string();
    let mut stripped = false;
    loop {
        let low = out.to_ascii_lowercase();
        let Some(start) = low.find(open_tag) else {
            break;
        };
        stripped = true;
        if let Some(rel_end) = low[start..].find(close_tag) {
            let end = start + rel_end + close_tag.len();
            out.replace_range(start..end, "[HIDDEN_REASONING_OMITTED]");
        } else {
            out.truncate(start);
            out.push_str("[HIDDEN_REASONING_OMITTED]");
            break;
        }
    }
    (out, stripped)
}

/// Redact credentials/tokens and strip hidden reasoning tags from arbitrary handoff text.
/// Returns `(sanitized_text, modified)`.
pub fn sanitize_handoff_text(raw: &str) -> (String, bool) {
    let (no_think, s1) = strip_tag_block(raw, "<think>", "</think>");
    let (no_reason, s2) = strip_tag_block(&no_think, "<reasoning>", "</reasoning>");
    let mut redacted = crate::shield::redact_sensitive(&no_reason);

    // Ensure key= / key: / bearer / PEM markers themselves cannot trigger secret-leak scanners.
    for pat in [
        r"(?i)\b(api[_-]?key|apikey|password|passwd|secret|token|authorization|cookie|credential|private_key)\s*([=:])\s*\S+",
        r"(?i)\b(bearer|basic)\s+\S+",
        r"(?i)-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*",
    ] {
        if let Ok(re) = regex::Regex::new(pat) {
            redacted = re.replace_all(&redacted, "[REDACTED]").to_string();
        }
    }
    let changed = s1 || s2 || redacted != raw;
    (redacted, changed)
}

impl HandoffPacket {
    /// Reject packets containing obvious credential markers or hidden reasoning blocks before serialization.
    pub fn validate_no_secrets(&self) -> Result<(), String> {
        let mut haystacks = vec![
            self.objective.as_str(),
            self.task_state.as_str(),
            self.test_summary.as_str(),
        ];
        if let Some(c) = self.git_commit.as_deref() {
            haystacks.push(c);
        }
        for s in &self.changed_files {
            haystacks.push(s.as_str());
        }
        for s in &self.known_defects {
            haystacks.push(s.as_str());
        }
        for s in &self.remaining_work {
            haystacks.push(s.as_str());
        }
        for s in &self.pending_approvals {
            haystacks.push(s.as_str());
        }
        for text in haystacks {
            let low = text.to_ascii_lowercase();
            for pat in [
                "gho_",
                "ghp_",
                "ghu_",
                "ghs_",
                "ghr_",
                "github_pat_",
                "sk-",
                "ya29.",
                "begin private key",
                "bearer ",
                "basic ",
                "akia",
            ] {
                if low.contains(pat) {
                    return Err(format!(
                        "handoff packet contains forbidden secret pattern '{pat}'"
                    ));
                }
            }
            for tag in ["<think>", "<reasoning>"] {
                if low.contains(tag) {
                    return Err(format!(
                        "handoff packet contains forbidden hidden reasoning tag '{tag}'"
                    ));
                }
            }
            for key in FORBIDDEN_HANDOFF_KEYS {
                let eq_marker = format!("{key}=");
                let colon_marker = format!("{key}:");
                if low.contains(&eq_marker) || low.contains(&colon_marker) {
                    return Err(format!(
                        "handoff packet contains forbidden key assignment '{key}'"
                    ));
                }
            }
        }
        Ok(())
    }

    /// Return a copy of this packet with all credentials and hidden reasoning redacted.
    pub fn redacted(&self) -> (Self, bool) {
        let mut any_redacted = false;
        let mut clean = |s: &str| {
            let (out, changed) = sanitize_handoff_text(s);
            if changed {
                any_redacted = true;
            }
            out
        };
        let packet = Self {
            objective: clean(&self.objective),
            task_state: clean(&self.task_state),
            git_commit: self.git_commit.as_deref().map(&mut clean),
            changed_files: self.changed_files.iter().map(|s| clean(s)).collect(),
            test_summary: clean(&self.test_summary),
            known_defects: self.known_defects.iter().map(|s| clean(s)).collect(),
            remaining_work: self.remaining_work.iter().map(|s| clean(s)).collect(),
            pending_approvals: self.pending_approvals.iter().map(|s| clean(s)).collect(),
            remaining_request_budget: self.remaining_request_budget,
        };
        (packet, any_redacted)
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

    /// Produce a redacted JSON handoff packet safe for IPC/CLI relay transport.
    pub fn to_safe_json(&self) -> Result<Value, String> {
        let (clean, secrets_redacted) = self.redacted();
        clean.validate_no_secrets()?;
        Ok(json!({
            "schema": "orchestra-relay-handoff/2.1",
            "objective": clean.objective,
            "task_state": clean.task_state,
            "git_commit": clean.git_commit,
            "changed_files": clean.changed_files,
            "test_summary": clean.test_summary,
            "known_defects": clean.known_defects,
            "remaining_work": clean.remaining_work,
            "pending_approvals": clean.pending_approvals,
            "remaining_request_budget": clean.remaining_request_budget,
            "secrets_redacted": secrets_redacted,
            "includes_hidden_reasoning": false,
            "includes_credentials": false,
        }))
    }
}

/// Convenience helper for CLI (`relay-handoff`) and Tauri IPC (`build_relay_handoff`).
pub fn build_handoff_json(packet: &HandoffPacket) -> Result<Value, String> {
    if packet.objective.trim().is_empty() {
        return Err("relay handoff requires a non-empty objective".into());
    }
    if packet.task_state.trim().is_empty() {
        return Err("relay handoff requires a non-empty task_state".into());
    }
    packet.to_safe_json()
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

        let mut bad = ok.clone();
        bad.test_summary = "leak api_key=abc123".into();
        assert!(bad.to_json().is_err());

        let mut bad_reasoning = ok;
        bad_reasoning.objective = "<think>secret chain of thought</think>Summarize".into();
        assert!(bad_reasoning.to_json().is_err());
    }

    #[test]
    fn build_handoff_json_redacts_secrets_and_strips_hidden_reasoning() {
        let leaky = HandoffPacket {
            objective: "<think>internal scratchpad</think>Hand off compute plan".into(),
            task_state: "paused".into(),
            git_commit: Some("cfd9b3c".into()),
            changed_files: vec!["rust-core/src/relay.rs".into()],
            test_summary: "passed; token=ghp_1234567890abcdef and Bearer secretToken1234".into(),
            known_defects: vec!["sk-proj-secretkey12345678".into()],
            remaining_work: vec!["wire IPC".into()],
            pending_approvals: vec!["-----BEGIN PRIVATE KEY-----\nABC".into()],
            remaining_request_budget: Some(2),
        };

        let safe = build_handoff_json(&leaky).unwrap();
        assert_eq!(safe["schema"], "orchestra-relay-handoff/2.1");
        assert_eq!(safe["includes_credentials"], false);
        assert_eq!(safe["includes_hidden_reasoning"], false);
        assert_eq!(safe["secrets_redacted"], true);
        let serialized = safe.to_string();
        assert!(!serialized.contains("internal scratchpad"));
        assert!(!serialized.contains("ghp_1234567890abcdef"));
        assert!(!serialized.contains("secretToken1234"));
        assert!(!serialized.contains("sk-proj-secretkey12345678"));
        assert!(!serialized.contains("BEGIN PRIVATE KEY"));

        let empty_obj = HandoffPacket::default();
        assert!(build_handoff_json(&empty_obj).is_err());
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
