// SPDX-License-Identifier: Apache-2.0
//! Generation III (Missions 34, 35, 36, 39, 42): Predictive Task Difficulty,
//! 9-Stage Intelligence Cascade (starting with Stage 1 Zero-LLM deterministic
//! solver), Predictive Failure Prevention, and Shadow/Canary Policy Validation.
//!
//! Preserves the First Ideology: agents are not models.
#![allow(dead_code)]

use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CascadeStage {
    DeterministicZeroLlm = 1,
    SmallModelDirect = 2,
    SharedModelSingleSpecialist = 3,
    ExpandedReasoningBudget = 4,
    SpecialistSelfReview = 5,
    IndependentVerifier = 6,
    MultiSpecialistTeam = 7,
    StrongerSharedModel = 8,
    DeepMultiStageInvestigation = 9,
}

impl CascadeStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DeterministicZeroLlm => "stage1-deterministic-zero-llm",
            Self::SmallModelDirect => "stage2-small-model-direct",
            Self::SharedModelSingleSpecialist => "stage3-shared-model-single-specialist",
            Self::ExpandedReasoningBudget => "stage4-expanded-reasoning-budget",
            Self::SpecialistSelfReview => "stage5-specialist-self-review",
            Self::IndependentVerifier => "stage6-independent-verifier",
            Self::MultiSpecialistTeam => "stage7-multi-specialist-team",
            Self::StrongerSharedModel => "stage8-stronger-shared-model",
            Self::DeepMultiStageInvestigation => "stage9-deep-multi-stage-investigation",
        }
    }

    pub fn next_escalation(self) -> Option<Self> {
        match self {
            Self::DeterministicZeroLlm => Some(Self::SmallModelDirect),
            Self::SmallModelDirect => Some(Self::SharedModelSingleSpecialist),
            Self::SharedModelSingleSpecialist => Some(Self::ExpandedReasoningBudget),
            Self::ExpandedReasoningBudget => Some(Self::SpecialistSelfReview),
            Self::SpecialistSelfReview => Some(Self::IndependentVerifier),
            Self::IndependentVerifier => Some(Self::MultiSpecialistTeam),
            Self::MultiSpecialistTeam => Some(Self::StrongerSharedModel),
            Self::StrongerSharedModel => Some(Self::DeepMultiStageInvestigation),
            Self::DeepMultiStageInvestigation => None,
        }
    }
}

/// Stage 1 Zero-LLM Deterministic Solver for trivial binary integer arithmetic
/// (`a + b`, `a - b`, `a * b`) to avoid unnecessary GPU/LLM inference calls.
pub fn try_deterministic_solve(task: &str) -> Option<String> {
    let cleaned = task
        .replace("Compute", "")
        .replace("compute", "")
        .replace("Reply with ONLY the integer.", "")
        .replace('?', "");
    let tokens: Vec<&str> = cleaned.split_whitespace().collect();
    if tokens.len() == 3 {
        let a: i64 = tokens[0].parse().ok()?;
        let op = tokens[1];
        let b: i64 = tokens[2].parse().ok()?;
        let val = match op {
            "+" => a.checked_add(b)?,
            "-" => a.checked_sub(b)?,
            "*" => a.checked_mul(b)?,
            _ => return None,
        };
        return Some(val.to_string());
    }
    None
}

#[derive(Clone, Debug)]
pub struct PredictiveEstimate {
    pub initial_stage: CascadeStage,
    pub deterministic_answer: Option<String>,
    pub predicted_completion_tokens: u64,
    pub predicted_latency_ms: u64,
    pub predicted_failure_prob: f64,
    pub uncertainty: f64,
    pub llm_calls_avoided: u32,
}

impl PredictiveEstimate {
    pub fn to_json(&self) -> Value {
        json!({
            "initial_stage": self.initial_stage.as_str(),
            "stage_number": self.initial_stage as u8,
            "deterministic_answer": self.deterministic_answer,
            "predicted_completion_tokens": self.predicted_completion_tokens,
            "predicted_latency_ms": self.predicted_latency_ms,
            "predicted_failure_prob": (self.predicted_failure_prob * 1000.0).round() / 1000.0,
            "uncertainty": (self.uncertainty * 1000.0).round() / 1000.0,
            "llm_calls_avoided": self.llm_calls_avoided,
            "first_ideology_shared_model": true
        })
    }
}

pub fn predict_and_cascade(task: &str) -> PredictiveEstimate {
    if let Some(ans) = try_deterministic_solve(task) {
        return PredictiveEstimate {
            initial_stage: CascadeStage::DeterministicZeroLlm,
            deterministic_answer: Some(ans),
            predicted_completion_tokens: 0,
            predicted_latency_ms: 1,
            predicted_failure_prob: 0.0,
            uncertainty: 0.0,
            llm_calls_avoided: 1,
        };
    }
    let low = task.to_lowercase();
    let words = task.split_whitespace().count();
    let is_security_or_dag = low.contains("security")
        || low.contains("deadlock")
        || low.contains("audit")
        || low.contains("sandbox")
        || low.contains("dag");
    let is_code_or_debug = low.contains("rust")
        || low.contains("python")
        || low.contains("bug")
        || low.contains("trace")
        || low.contains("fix");

    if is_security_or_dag {
        PredictiveEstimate {
            initial_stage: CascadeStage::IndependentVerifier,
            deterministic_answer: None,
            predicted_completion_tokens: 380,
            predicted_latency_ms: 6800,
            predicted_failure_prob: 0.18,
            uncertainty: 0.14,
            llm_calls_avoided: 0,
        }
    } else if is_code_or_debug || words > 25 {
        PredictiveEstimate {
            initial_stage: CascadeStage::SharedModelSingleSpecialist,
            deterministic_answer: None,
            predicted_completion_tokens: 220,
            predicted_latency_ms: 3900,
            predicted_failure_prob: 0.14,
            uncertainty: 0.12,
            llm_calls_avoided: 0,
        }
    } else {
        PredictiveEstimate {
            initial_stage: CascadeStage::SmallModelDirect,
            deterministic_answer: None,
            predicted_completion_tokens: 64,
            predicted_latency_ms: 850,
            predicted_failure_prob: 0.08,
            uncertainty: 0.10,
            llm_calls_avoided: 0,
        }
    }
}

/// Mission 39: Predictive failure prevention from resource trends before OOM/thermal trip.
pub fn preventive_action(
    vram_free_mib: u64,
    ram_avail_mib: u64,
    gpu_temp_c: Option<u64>,
    temp_delta_c: i64,
    queue_depth: usize,
) -> Value {
    let mut actions: Vec<&'static str> = Vec::new();
    let mut risk = "low";
    if vram_free_mib < 1536 {
        actions.push("reduce_concurrency_and_defer_new_admissions");
        risk = "high";
    }
    if ram_avail_mib < 4096 {
        actions.push("unload_idle_model_and_preserve_checkpoints");
        risk = "high";
    }
    if gpu_temp_c.unwrap_or(0) >= 78 && temp_delta_c >= 3 {
        actions.push("preemptive_thermal_throttle_before_85c_limit");
        if risk == "low" {
            risk = "elevated";
        }
    }
    if queue_depth > 8 {
        actions.push("apply_admission_backpressure");
        if risk == "low" {
            risk = "elevated";
        }
    }
    json!({
        "predicted_risk": risk,
        "preventive_actions": actions,
        "physical_safety_guards_authoritative": true
    })
}

#[derive(Clone, Debug)]
pub struct PolicyMetrics {
    pub accuracy: f64,
    pub correct_tasks_per_sec: f64,
    pub failure_rate: f64,
    pub sample_count: usize,
}

/// Mission 42: Shadow/Canary validation gate comparing production vs candidate policy.
pub fn evaluate_canary_promotion(prod: &PolicyMetrics, cand: &PolicyMetrics) -> Value {
    let enough_samples = cand.sample_count >= 16;
    let no_acc_regression = cand.accuracy + 0.01 >= prod.accuracy;
    let no_fail_regression = cand.failure_rate <= prod.failure_rate + 0.01;
    let measurable_gain = cand.accuracy > prod.accuracy + 0.02
        || cand.correct_tasks_per_sec > prod.correct_tasks_per_sec * 1.05;

    let promote = enough_samples && no_acc_regression && no_fail_regression && measurable_gain;
    let decision = if !enough_samples {
        "hold_insufficient_canary_samples"
    } else if !no_acc_regression || !no_fail_regression {
        "rollback_candidate_regression_detected"
    } else if promote {
        "promote_candidate_to_production"
    } else {
        "keep_production_no_material_gain"
    };

    json!({
        "decision": decision,
        "promote": promote,
        "production_accuracy": prod.accuracy,
        "candidate_accuracy": cand.accuracy,
        "production_tasks_per_sec": prod.correct_tasks_per_sec,
        "candidate_tasks_per_sec": cand.correct_tasks_per_sec,
        "canary_samples": cand.sample_count
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage1_zero_llm_solves_trivial_arithmetic_deterministically() {
        let est = predict_and_cascade("Compute 42 * 13");
        assert_eq!(est.initial_stage, CascadeStage::DeterministicZeroLlm);
        assert_eq!(est.deterministic_answer.as_deref(), Some("546"));
        assert_eq!(est.llm_calls_avoided, 1);
    }

    #[test]
    fn security_task_starts_at_independent_verifier_and_escalates() {
        let est = predict_and_cascade("Audit sandbox security and fix deadlock");
        assert_eq!(est.initial_stage, CascadeStage::IndependentVerifier);
        assert_eq!(
            est.initial_stage.next_escalation(),
            Some(CascadeStage::MultiSpecialistTeam)
        );
    }

    #[test]
    fn canary_validation_promotes_gains_and_rolls_back_regressions() {
        let prod = PolicyMetrics {
            accuracy: 0.80,
            correct_tasks_per_sec: 0.20,
            failure_rate: 0.05,
            sample_count: 32,
        };
        let better = PolicyMetrics {
            accuracy: 0.85,
            correct_tasks_per_sec: 0.24,
            failure_rate: 0.03,
            sample_count: 32,
        };
        let worse = PolicyMetrics {
            accuracy: 0.72,
            correct_tasks_per_sec: 0.30,
            failure_rate: 0.05,
            sample_count: 32,
        };
        assert!(evaluate_canary_promotion(&prod, &better)["promote"]
            .as_bool()
            .unwrap());
        assert_eq!(
            evaluate_canary_promotion(&prod, &worse)["decision"],
            "rollback_candidate_regression_detected"
        );
    }
}
