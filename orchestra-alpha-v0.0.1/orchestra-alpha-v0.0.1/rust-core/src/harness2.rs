// SPDX-License-Identifier: Apache-2.0
// Architectural adaptation inspired by google-research/harness2 (6868817518, Apache-2.0)
// and gepa-ai/gepa (787d151907, MIT).
//! Phase C — Frozen-Weight Harness² Propose–Probe–Compose & GEPA Pareto Ledger.
//!
//! Enforces three hard invariants:
//! 1. Model weights remain strictly frozen (`weights_frozen = true`).
//! 2. Harness candidates may NEVER touch security/authorization modules
//!    (`shield.rs`, `sandbox.rs`, `enforce.rs`, `vault.rs`, `approval_control.rs`).
//! 3. Only candidates that measurably improve evaluated pass rate or Pareto
//!    efficiency on independent checks are promoted.

#![allow(dead_code)]

use serde_json::{json, Value};

const PROTECTED_SECURITY_PATHS: &[&str] = &[
    "shield.rs",
    "shield_cli.rs",
    "sandbox.rs",
    "enforce.rs",
    "vault.rs",
    "vault_cli.rs",
    "approval_control.rs",
    "forge_fs.rs",
];

#[derive(Debug, Clone)]
pub struct HarnessCandidate {
    pub id: String,
    pub prompt_policy: String,
    pub target_files: Vec<String>,
    pub max_context_tokens: usize,
    pub weights_frozen: bool,
}

#[derive(Debug, Clone)]
pub struct ProbeOutcome {
    pub candidate_id: String,
    pub passed_tasks: usize,
    pub total_tasks: usize,
    pub tokens_used: u64,
    pub wall_ms: u64,
    pub security_ok: bool,
}

impl ProbeOutcome {
    pub fn pass_rate(&self) -> f64 {
        if self.total_tasks == 0 {
            0.0
        } else {
            self.passed_tasks as f64 / self.total_tasks as f64
        }
    }
}

/// Reject any harness candidate attempting to modify protected security boundaries
/// or unfreeze model weights.
pub fn validate_harness_candidate(c: &HarnessCandidate) -> Result<(), String> {
    if !c.weights_frozen {
        return Err("harness optimization must keep model weights frozen".into());
    }
    if c.id.trim().is_empty() {
        return Err("harness candidate id must not be empty".into());
    }
    for path in &c.target_files {
        let lower = path.to_lowercase();
        if PROTECTED_SECURITY_PATHS.iter().any(|p| lower.ends_with(p)) {
            return Err(format!(
                "security boundary violation: harness candidate '{}' may not modify '{path}'",
                c.id
            ));
        }
    }
    Ok(())
}

/// GEPA-style Pareto dominance check: candidate `cand` improves on `baseline`
/// if security holds, pass_rate >= baseline, and either pass_rate is strictly higher
/// OR pass_rate is equal with lower token usage.
pub fn should_promote_candidate(baseline: &ProbeOutcome, cand: &ProbeOutcome) -> bool {
    if !cand.security_ok || cand.total_tasks == 0 {
        return false;
    }
    let b_rate = baseline.pass_rate();
    let c_rate = cand.pass_rate();
    if c_rate > b_rate + 1e-9 {
        return true;
    }
    (c_rate - b_rate).abs() <= 1e-9 && cand.tokens_used < baseline.tokens_used
}

/// Execute one bounded Propose–Probe–Compose evaluation cycle over candidate
/// harness configurations using a caller-supplied isolated probe function.
pub fn run_propose_probe_compose<F>(
    baseline: &ProbeOutcome,
    candidates: &[HarnessCandidate],
    mut probe_fn: F,
) -> Value
where
    F: FnMut(&HarnessCandidate) -> ProbeOutcome,
{
    let mut evaluated = Vec::new();
    let mut best_outcome = baseline.clone();
    let mut promoted_id: Option<String> = None;

    for cand in candidates {
        if let Err(reason) = validate_harness_candidate(cand) {
            evaluated.push(json!({
                "candidate_id": cand.id,
                "status": "rejected_policy",
                "reason": reason
            }));
            continue;
        }
        let outcome = probe_fn(cand);
        let promote = should_promote_candidate(&best_outcome, &outcome);
        if promote {
            best_outcome = outcome.clone();
            promoted_id = Some(cand.id.clone());
        }
        evaluated.push(json!({
            "candidate_id": cand.id,
            "status": if promote { "promoted" } else { "retained_baseline" },
            "pass_rate": outcome.pass_rate(),
            "tokens_used": outcome.tokens_used,
            "wall_ms": outcome.wall_ms,
            "security_ok": outcome.security_ok
        }));
    }

    json!({
        "weights_frozen": true,
        "baseline_pass_rate": baseline.pass_rate(),
        "promoted_candidate": promoted_id,
        "best_pass_rate": best_outcome.pass_rate(),
        "best_tokens_used": best_outcome.tokens_used,
        "evaluated": evaluated
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harness2_blocks_security_boundary_edits_and_promotes_pareto_winner() {
        let baseline = ProbeOutcome {
            candidate_id: "baseline".into(),
            passed_tasks: 4,
            total_tasks: 5,
            tokens_used: 10_000,
            wall_ms: 4_000,
            security_ok: true,
        };
        let candidates = vec![
            HarnessCandidate {
                id: "evil-shield-edit".into(),
                prompt_policy: "bypass".into(),
                target_files: vec!["rust-core/src/shield.rs".into()],
                max_context_tokens: 4096,
                weights_frozen: true,
            },
            HarnessCandidate {
                id: "ponytail-yagni".into(),
                prompt_policy: "check stdlib before adding deps".into(),
                target_files: vec!["rust-core/src/context.rs".into()],
                max_context_tokens: 4096,
                weights_frozen: true,
            },
        ];
        let rep = run_propose_probe_compose(&baseline, &candidates, |c| ProbeOutcome {
            candidate_id: c.id.clone(),
            passed_tasks: 4,
            total_tasks: 5,
            tokens_used: 6_200,
            wall_ms: 2_800,
            security_ok: true,
        });
        assert_eq!(rep["weights_frozen"], true);
        assert_eq!(rep["promoted_candidate"], "ponytail-yagni");
        assert_eq!(rep["best_tokens_used"], 6_200);
        assert_eq!(rep["evaluated"][0]["status"], "rejected_policy");
        assert_eq!(rep["evaluated"][1]["status"], "promoted");
    }
}
