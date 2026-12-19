// SPDX-License-Identifier: Apache-2.0
//! Mission 2 (v0.0.2): Adaptive Intelligence Controller.
//!
//! Coordinates task complexity estimation, dynamic specialist selection,
//! adaptive reasoning/output budgets, verification requirements, early stopping,
//! confidence calibration, and bounded escalation—all sharing a single loaded
//! inference model (First Ideology: agents are not models).
#![allow(dead_code)]

use crate::routing::{self, DynamicNode, TaskDifficulty};
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffortProfile {
    Fast,
    Balanced,
    Quality,
    Conservative,
}

impl EffortProfile {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "fast" | "throughput" => Self::Fast,
            "quality" | "thorough" => Self::Quality,
            "conservative" | "low-power" | "battery" => Self::Conservative,
            _ => Self::Balanced,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fast => "fast",
            Self::Balanced => "balanced",
            Self::Quality => "quality",
            Self::Conservative => "conservative",
        }
    }

    pub fn budget_multiplier(self) -> f64 {
        match self {
            Self::Fast => 0.75,
            Self::Balanced => 1.0,
            Self::Quality => 1.35,
            Self::Conservative => 0.8,
        }
    }

    pub fn early_stop_threshold(self) -> f64 {
        match self {
            Self::Fast => 0.72,
            Self::Balanced => 0.82,
            Self::Quality => 0.92,
            Self::Conservative => 0.78,
        }
    }
}

#[derive(Clone, Debug)]
pub struct IntelligencePlan {
    pub complexity_score: f64,
    pub difficulty: TaskDifficulty,
    pub domains: Vec<&'static str>,
    pub strategy: &'static str,
    pub effort_profile: EffortProfile,
    pub recommended_model_tier: &'static str,
    pub shared_model_enforced: bool,
    pub verification_required: bool,
    pub early_stop_threshold: f64,
    pub max_escalations: u32,
    pub nodes: Vec<DynamicNode>,
}

impl IntelligencePlan {
    pub fn to_json(&self) -> Value {
        json!({
            "controller_version": "0.0.2-alpha",
            "complexity_score": (self.complexity_score * 1000.0).round() / 1000.0,
            "difficulty": self.difficulty.as_str(),
            "domains": self.domains,
            "strategy": self.strategy,
            "effort_profile": self.effort_profile.as_str(),
            "recommended_model_tier": self.recommended_model_tier,
            "shared_model_enforced": self.shared_model_enforced,
            "verification_required": self.verification_required,
            "early_stop_threshold": self.early_stop_threshold,
            "max_escalations": self.max_escalations,
            "selected_specialist_count": self.nodes.len(),
            "estimated_call_savings_pct": ((10usize.saturating_sub(self.nodes.len())) * 100) / 10,
            "nodes": self.nodes.iter().map(|n| json!({
                "role": n.role,
                "deps": n.deps,
                "output_budget_tokens": n.output_budget_tokens,
                "reasoning_budget_tokens": n.reasoning_budget_tokens,
                "verifier": n.verifier
            })).collect::<Vec<_>>()
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConfidenceAssessment {
    pub confidence: f64,
    pub early_stop: bool,
    pub escalate: bool,
    pub escalation_action: &'static str,
    pub reason: &'static str,
}

impl ConfidenceAssessment {
    pub fn to_json(&self) -> Value {
        json!({
            "confidence": (self.confidence * 1000.0).round() / 1000.0,
            "early_stop": self.early_stop,
            "escalate": self.escalate,
            "escalation_action": self.escalation_action,
            "reason": self.reason
        })
    }
}

pub fn estimate_complexity(task: &str, domains: &[&str]) -> f64 {
    let words = task.split_whitespace().count();
    let low = task.to_lowercase();
    let mut score = 0.15_f64;
    score += (words.min(80) as f64 / 80.0) * 0.25;
    score += (domains.len().min(4) as f64 / 4.0) * 0.30;
    for kw in [
        "security",
        "deadlock",
        "concurrency",
        "migration",
        "architect",
        "proof",
        "verify",
        "audit",
        "race condition",
        "memory leak",
    ] {
        if low.contains(kw) {
            score += 0.12;
        }
    }
    score.clamp(0.05, 1.0)
}

pub fn plan_intelligence(
    task: &str,
    base_output: u64,
    effort: EffortProfile,
    supports_reasoning_budget: bool,
) -> IntelligencePlan {
    let scaled_output = ((base_output.max(128) as f64) * effort.budget_multiplier()).round() as u64;
    let base_plan = routing::classify_and_plan(task, scaled_output, supports_reasoning_budget);
    let complexity = estimate_complexity(task, &base_plan.domains);

    // Informed by physical v0.0.1 128-task study:
    // - Trivial tasks -> single_direct / single specialist (90% call savings)
    // - Single-domain moderate tasks -> single_step_by_step (95.3% accuracy at 0.601 tasks/s)
    // - Quality profile or complex tasks -> single_self_review or specialist_verifier
    // - High-risk / multi-domain -> dynamic_orchestra with explicit verifier
    let (strategy, verification_required, recommended_model_tier, max_escalations) =
        match (base_plan.difficulty, effort) {
            (TaskDifficulty::Trivial, EffortProfile::Fast | EffortProfile::Conservative) => {
                ("single_direct", false, "fast-small", 1)
            }
            (TaskDifficulty::Trivial, _) => ("single_step_by_step", false, "fast-small", 1),
            (TaskDifficulty::Moderate, EffortProfile::Quality) => {
                ("single_self_review", true, "balanced-medium", 2)
            }
            (TaskDifficulty::Moderate, _) => ("single_step_by_step", false, "balanced-medium", 1),
            (TaskDifficulty::Complex, EffortProfile::Fast) => {
                ("specialist_verifier", true, "balanced-medium", 1)
            }
            (TaskDifficulty::Complex, _) => ("dynamic_orchestra", true, "balanced-medium", 2),
            (TaskDifficulty::HighRisk, _) => ("dynamic_orchestra", true, "high-capacity-moe", 2),
        };

    // Trim redundant verifier nodes for Fast/Balanced Moderate tasks where single-call CoT excels
    let mut nodes = base_plan.nodes;
    if !verification_required && nodes.len() > 1 {
        nodes.retain(|n| !n.verifier);
        if nodes.is_empty() {
            nodes.push(DynamicNode {
                role: "backend",
                deps: vec![],
                output_budget_tokens: scaled_output.max(256),
                reasoning_budget_tokens: if supports_reasoning_budget {
                    Some((scaled_output / 3).max(96))
                } else {
                    None
                },
                verifier: false,
            });
        }
    }

    IntelligencePlan {
        complexity_score: complexity,
        difficulty: base_plan.difficulty,
        domains: base_plan.domains,
        strategy,
        effort_profile: effort,
        recommended_model_tier,
        shared_model_enforced: true,
        verification_required,
        early_stop_threshold: effort.early_stop_threshold(),
        max_escalations,
        nodes,
    }
}

pub fn assess_confidence_and_escalation(
    answer_text: &str,
    response_state: &str,
    plan: &IntelligencePlan,
    escalations_used: u32,
) -> ConfidenceAssessment {
    let trimmed = answer_text.trim();
    if response_state == "reasoning-only" {
        return ConfidenceAssessment {
            confidence: 0.0,
            early_stop: false,
            escalate: escalations_used < plan.max_escalations,
            escalation_action: "retry_with_expanded_final_answer_budget",
            reason: "reasoning_only_missing_final_answer",
        };
    }
    if response_state == "truncated" {
        return ConfidenceAssessment {
            confidence: 0.25,
            early_stop: false,
            escalate: escalations_used < plan.max_escalations,
            escalation_action: "retry_with_larger_output_budget",
            reason: "truncated_output",
        };
    }
    if response_state != "completed" || trimmed.is_empty() {
        return ConfidenceAssessment {
            confidence: 0.0,
            early_stop: false,
            escalate: escalations_used < plan.max_escalations,
            escalation_action: "escalate_to_verifier_or_retry",
            reason: "incomplete_or_empty_response",
        };
    }

    let low = trimmed.to_lowercase();
    let mut conf = 0.86_f64;
    if trimmed.len() < 4 {
        conf -= 0.15;
    }
    for hedge in [
        "i am not sure",
        "cannot determine",
        "uncertain",
        "might be wrong",
        "todo",
    ] {
        if low.contains(hedge) {
            conf -= 0.28;
        }
    }
    if plan.difficulty == TaskDifficulty::HighRisk {
        conf -= 0.10;
    }
    conf = conf.clamp(0.0, 1.0);

    let early_stop = !plan.verification_required && conf >= plan.early_stop_threshold;
    let escalate = conf < 0.65 && escalations_used < plan.max_escalations;
    let (action, reason) = if early_stop {
        ("accept_early_stop", "high_confidence_sufficient")
    } else if escalate {
        ("invoke_verifier_specialist", "low_confidence_escalation")
    } else {
        ("accept_and_continue", "calibrated_confidence_ok")
    };

    ConfidenceAssessment {
        confidence: conf,
        early_stop,
        escalate,
        escalation_action: action,
        reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trivial_fast_task_uses_single_call_and_early_stops() {
        let plan = plan_intelligence("Update spelling in README", 512, EffortProfile::Fast, true);
        assert_eq!(plan.strategy, "single_direct");
        assert!(plan.shared_model_enforced);
        assert_eq!(plan.nodes.len(), 1);
        let c = assess_confidence_and_escalation(
            "Updated typo in README.md line 14.",
            "completed",
            &plan,
            0,
        );
        assert!(c.early_stop);
        assert!(!c.escalate);
    }

    #[test]
    fn high_risk_security_task_requires_verification() {
        let plan = plan_intelligence(
            "Audit authentication sandbox and fix SQLite concurrency deadlock",
            512,
            EffortProfile::Balanced,
            true,
        );
        assert_eq!(plan.difficulty, TaskDifficulty::HighRisk);
        assert!(plan.verification_required);
        assert_eq!(plan.strategy, "dynamic_orchestra");
        assert!(plan.nodes.iter().any(|n| n.verifier));
    }

    #[test]
    fn reasoning_only_and_hedged_answers_trigger_bounded_escalation() {
        let plan = plan_intelligence(
            "Optimize Rust HTTP parser",
            512,
            EffortProfile::Balanced,
            true,
        );
        let r_only = assess_confidence_and_escalation("", "reasoning-only", &plan, 0);
        assert!(r_only.escalate);
        assert_eq!(
            r_only.escalation_action,
            "retry_with_expanded_final_answer_budget"
        );

        let exhausted = assess_confidence_and_escalation("", "reasoning-only", &plan, 5);
        assert!(!exhausted.escalate);

        let hedged = assess_confidence_and_escalation(
            "I am not sure, this might be wrong and TODO fix later.",
            "completed",
            &plan,
            0,
        );
        assert!(hedged.escalate);
        assert_eq!(hedged.escalation_action, "invoke_verifier_specialist");
    }
}
