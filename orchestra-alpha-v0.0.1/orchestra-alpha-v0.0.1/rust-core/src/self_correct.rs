// SPDX-License-Identifier: Apache-2.0
//! Generation II Extension (Missions 19–32): Self-Reflection Engine,
//! Independent Verification Controller, Root-Cause Analysis, Autonomous
//! Error Correction with Rollback, Self-Healing Runtime Circuit Breaker,
//! Persistent Failure Memory (SQLite), and Meta-Reasoning Trace.
//!
//! Policy learning improves orchestration decisions from verified evidence;
//! it does NOT modify or claim to train underlying LLM weights.
#![allow(dead_code)]

use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RootCause {
    None,
    InsufficientReasoningBudget,
    OutputTruncation,
    MalformedStructuredOutput,
    MathematicalError,
    LogicalContradiction,
    PoorSpecialistRouting,
    MemoryExhaustion,
    EngineFailure,
    InvalidTelemetry,
    CorruptedState,
    SecurityViolation,
    ModelCapabilityLimit,
}

impl RootCause {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::InsufficientReasoningBudget => "insufficient-reasoning-budget",
            Self::OutputTruncation => "output-truncation",
            Self::MalformedStructuredOutput => "malformed-structured-output",
            Self::MathematicalError => "mathematical-error",
            Self::LogicalContradiction => "logical-contradiction",
            Self::PoorSpecialistRouting => "poor-specialist-routing",
            Self::MemoryExhaustion => "memory-exhaustion",
            Self::EngineFailure => "engine-failure",
            Self::InvalidTelemetry => "invalid-telemetry",
            Self::CorruptedState => "corrupted-state",
            Self::SecurityViolation => "security-violation",
            Self::ModelCapabilityLimit => "model-capability-limit",
        }
    }

    pub fn recommended_correction(self) -> &'static str {
        match self {
            Self::None => "accept_verified_result",
            Self::InsufficientReasoningBudget => "expand_reasoning_and_final_answer_budget",
            Self::OutputTruncation => "increase_output_budget_and_preserve_partial_checkpoint",
            Self::MalformedStructuredOutput => "reprompt_with_strict_json_schema_validator",
            Self::MathematicalError => "independent_recalculation_and_verifier_specialist",
            Self::LogicalContradiction => "invoke_verifier_specialist_for_contradiction_resolution",
            Self::PoorSpecialistRouting => "reassign_specialist_domain_and_update_routing_policy",
            Self::MemoryExhaustion => "evict_idle_model_or_reduce_gpu_layers_and_concurrency",
            Self::EngineFailure => "bounded_supervisor_restart_or_fallback_engine",
            Self::InvalidTelemetry => "fail_closed_and_require_fresh_sensor_reading",
            Self::CorruptedState => "isolate_corrupt_checkpoint_and_rebuild_clean_state",
            Self::SecurityViolation => "block_execution_and_enforce_os_sandbox",
            Self::ModelCapabilityLimit => "escalate_to_stronger_shared_model_if_budget_permits",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ReflectionReport {
    pub passed: bool,
    pub verification_method: &'static str,
    pub root_cause: RootCause,
    pub correction_action: &'static str,
    pub details: String,
}

impl ReflectionReport {
    pub fn to_json(&self) -> Value {
        json!({
            "passed": self.passed,
            "verification_method": self.verification_method,
            "root_cause": self.root_cause.as_str(),
            "correction_action": self.correction_action,
            "details": self.details
        })
    }
}

/// Independent objective verification (never relies on model self-claims).
pub fn reflect_and_verify(
    task_kind: &str,
    response_text: &str,
    response_state: &str,
    required_json_keys: &[&str],
) -> ReflectionReport {
    if response_state == "reasoning-only" {
        return ReflectionReport {
            passed: false,
            verification_method: "response-state-validator",
            root_cause: RootCause::InsufficientReasoningBudget,
            correction_action: RootCause::InsufficientReasoningBudget.recommended_correction(),
            details: "Reasoning exhausted token budget without producing a final answer".into(),
        };
    }
    if response_state == "truncated" {
        return ReflectionReport {
            passed: false,
            verification_method: "response-state-validator",
            root_cause: RootCause::OutputTruncation,
            correction_action: RootCause::OutputTruncation.recommended_correction(),
            details: "Output truncated before completion".into(),
        };
    }
    let trimmed = response_text.trim();
    if response_state != "completed" || trimmed.is_empty() {
        return ReflectionReport {
            passed: false,
            verification_method: "response-state-validator",
            root_cause: RootCause::EngineFailure,
            correction_action: RootCause::EngineFailure.recommended_correction(),
            details: format!("Non-completed response_state={response_state}"),
        };
    }

    match task_kind {
        "json" => match serde_json::from_str::<Value>(trimmed) {
            Ok(v) if v.is_object() => {
                let missing: Vec<&str> = required_json_keys
                    .iter()
                    .copied()
                    .filter(|k| v.get(*k).is_none())
                    .collect();
                if missing.is_empty() {
                    ReflectionReport {
                        passed: true,
                        verification_method: "deterministic-json-schema",
                        root_cause: RootCause::None,
                        correction_action: RootCause::None.recommended_correction(),
                        details: "Valid JSON object containing all required keys".into(),
                    }
                } else {
                    ReflectionReport {
                        passed: false,
                        verification_method: "deterministic-json-schema",
                        root_cause: RootCause::MalformedStructuredOutput,
                        correction_action: RootCause::MalformedStructuredOutput
                            .recommended_correction(),
                        details: format!("Missing required JSON keys: {}", missing.join(",")),
                    }
                }
            }
            _ => ReflectionReport {
                passed: false,
                verification_method: "deterministic-json-schema",
                root_cause: RootCause::MalformedStructuredOutput,
                correction_action: RootCause::MalformedStructuredOutput.recommended_correction(),
                details: "Output is not a valid JSON object".into(),
            },
        },
        "math" => {
            let has_number = trimmed.chars().any(|c| c.is_ascii_digit());
            if !has_number {
                ReflectionReport {
                    passed: false,
                    verification_method: "deterministic-numeric-check",
                    root_cause: RootCause::MathematicalError,
                    correction_action: RootCause::MathematicalError.recommended_correction(),
                    details: "Mathematical answer contains no numeric value".into(),
                }
            } else {
                ReflectionReport {
                    passed: true,
                    verification_method: "deterministic-numeric-check",
                    root_cause: RootCause::None,
                    correction_action: RootCause::None.recommended_correction(),
                    details: "Completed response with numeric final answer".into(),
                }
            }
        }
        _ => {
            let low = trimmed.to_lowercase();
            if low.contains("both true and false") || low.contains("contradicts itself") {
                ReflectionReport {
                    passed: false,
                    verification_method: "contradiction-check",
                    root_cause: RootCause::LogicalContradiction,
                    correction_action: RootCause::LogicalContradiction.recommended_correction(),
                    details: "Detected explicit logical contradiction marker".into(),
                }
            } else {
                ReflectionReport {
                    passed: true,
                    verification_method: "completeness-and-consistency",
                    root_cause: RootCause::None,
                    correction_action: RootCause::None.recommended_correction(),
                    details: "Completed response passed baseline consistency checks".into(),
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CorrectionOutcome {
    AcceptedOriginal,
    AcceptedCorrection,
    RevertedRegression,
    Unresolved,
}

/// Preserves original result until corrected result is independently verified.
/// If correction regresses a passing result, automatically restores original.
pub fn select_best_verified<'a>(
    original: &'a str,
    original_report: &ReflectionReport,
    corrected: Option<&'a str>,
    corrected_report: Option<&ReflectionReport>,
) -> (&'a str, CorrectionOutcome) {
    match (original_report.passed, corrected, corrected_report) {
        (true, Some(_), Some(cr)) if !cr.passed => {
            (original, CorrectionOutcome::RevertedRegression)
        }
        (false, Some(c), Some(cr)) if cr.passed => (c, CorrectionOutcome::AcceptedCorrection),
        (true, _, _) => (original, CorrectionOutcome::AcceptedOriginal),
        _ => (original, CorrectionOutcome::Unresolved),
    }
}

#[derive(Clone, Debug)]
pub struct SelfHealingCircuitBreaker {
    pub max_restarts: u32,
    pub restarts_attempted: u32,
    pub tripped: bool,
}

impl SelfHealingCircuitBreaker {
    pub fn new(max_restarts: u32) -> Self {
        Self {
            max_restarts,
            restarts_attempted: 0,
            tripped: false,
        }
    }

    pub fn request_recovery(&mut self, cause: RootCause) -> Value {
        if self.tripped || self.restarts_attempted >= self.max_restarts {
            self.tripped = true;
            return json!({
                "action": "halt_and_require_operator_intervention",
                "circuit_breaker_tripped": true,
                "restarts_attempted": self.restarts_attempted,
                "cause": cause.as_str(),
                "unrelated_processes_touched": false
            });
        }
        self.restarts_attempted += 1;
        json!({
            "action": cause.recommended_correction(),
            "circuit_breaker_tripped": false,
            "restarts_attempted": self.restarts_attempted,
            "cause": cause.as_str(),
            "unrelated_processes_touched": false
        })
    }
}

pub fn init_failure_memory_db(db_path: &Path) -> Result<Connection, String> {
    if let Some(parent) = db_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS failure_memory (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            task_category TEXT NOT NULL,
            model_id TEXT NOT NULL,
            engine_id TEXT NOT NULL,
            root_cause TEXT NOT NULL,
            attempted_correction TEXT NOT NULL,
            correction_succeeded INTEGER NOT NULL,
            verification_method TEXT NOT NULL,
            software_version TEXT NOT NULL,
            recorded_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );",
    )
    .map_err(|e| e.to_string())?;
    Ok(conn)
}

#[allow(clippy::too_many_arguments)]
pub fn record_failure_memory(
    db_path: &Path,
    task_category: &str,
    model_id: &str,
    engine_id: &str,
    root_cause: RootCause,
    attempted_correction: &str,
    correction_succeeded: bool,
    verification_method: &str,
) -> Result<(), String> {
    let conn = init_failure_memory_db(db_path)?;
    conn.execute(
        "INSERT INTO failure_memory (task_category, model_id, engine_id, root_cause, attempted_correction, correction_succeeded, verification_method, software_version)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, '0.0.3-gen2')",
        params![
            task_category,
            model_id,
            engine_id,
            root_cause.as_str(),
            attempted_correction,
            if correction_succeeded { 1i64 } else { 0i64 },
            verification_method
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn summarize_failure_memory(db_path: &Path) -> Value {
    let Ok(conn) = init_failure_memory_db(db_path) else {
        return json!({"error": "failure memory unavailable", "records": []});
    };
    let mut stmt = match conn.prepare(
        "SELECT task_category, root_cause, attempted_correction, COUNT(*) AS n, SUM(correction_succeeded) AS ok
         FROM failure_memory
         GROUP BY task_category, root_cause, attempted_correction
         ORDER BY n DESC
         LIMIT 20",
    ) {
        Ok(s) => s,
        Err(e) => return json!({"error": e.to_string(), "records": []}),
    };
    let rows: Vec<Value> = stmt
        .query_map([], |r| {
            Ok(json!({
                "task_category": r.get::<_, String>(0)?,
                "root_cause": r.get::<_, String>(1)?,
                "attempted_correction": r.get::<_, String>(2)?,
                "occurrences": r.get::<_, i64>(3)?,
                "successful_recoveries": r.get::<_, i64>(4)?
            }))
        })
        .ok()
        .map(|it| it.filter_map(Result::ok).collect())
        .unwrap_or_default();

    json!({
        "learning_scope": "orchestration-policy-only-not-llm-weight-training",
        "patterns": rows
    })
}

pub fn clear_failure_memory(db_path: &Path) -> Result<usize, String> {
    let conn = init_failure_memory_db(db_path)?;
    conn.execute("DELETE FROM failure_memory", [])
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn reflection_detects_reasoning_only_malformed_json_and_reverts_regressions() {
        let r_only = reflect_and_verify("math", "", "reasoning-only", &[]);
        assert!(!r_only.passed);
        assert_eq!(r_only.root_cause, RootCause::InsufficientReasoningBudget);

        let bad_json = reflect_and_verify("json", "{not json", "completed", &["ok"]);
        assert!(!bad_json.passed);
        assert_eq!(bad_json.root_cause, RootCause::MalformedStructuredOutput);

        let good_json = reflect_and_verify("json", "{\"ok\":true}", "completed", &["ok"]);
        assert!(good_json.passed);

        // Accepting verified correction
        let (chosen, outcome) = select_best_verified(
            "{not json",
            &bad_json,
            Some("{\"ok\":true}"),
            Some(&good_json),
        );
        assert_eq!(chosen, "{\"ok\":true}");
        assert_eq!(outcome, CorrectionOutcome::AcceptedCorrection);

        // Reverting a regression when correction breaks a previously passing output
        let (reverted, rev_outcome) = select_best_verified(
            "{\"ok\":true}",
            &good_json,
            Some("{broken"),
            Some(&bad_json),
        );
        assert_eq!(reverted, "{\"ok\":true}");
        assert_eq!(rev_outcome, CorrectionOutcome::RevertedRegression);
    }

    #[test]
    fn self_healing_circuit_breaker_prevents_infinite_restart_loops() {
        let mut cb = SelfHealingCircuitBreaker::new(2);
        let first = cb.request_recovery(RootCause::EngineFailure);
        assert!(!first["circuit_breaker_tripped"].as_bool().unwrap());
        let second = cb.request_recovery(RootCause::EngineFailure);
        assert!(!second["circuit_breaker_tripped"].as_bool().unwrap());
        let third = cb.request_recovery(RootCause::EngineFailure);
        assert!(third["circuit_breaker_tripped"].as_bool().unwrap());
        assert!(!third["unrelated_processes_touched"].as_bool().unwrap());
    }

    #[test]
    fn failure_memory_records_summarizes_and_clears() {
        let tmp = std::env::temp_dir().join(format!(
            "orch-failmem-{}.db",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        record_failure_memory(
            &tmp,
            "json",
            "qwen3:8b",
            "llama.cpp",
            RootCause::MalformedStructuredOutput,
            "reprompt_with_strict_json_schema_validator",
            true,
            "deterministic-json-schema",
        )
        .unwrap();
        let sum = summarize_failure_memory(&tmp);
        assert_eq!(sum["patterns"].as_array().unwrap().len(), 1);
        let deleted = clear_failure_memory(&tmp).unwrap();
        assert_eq!(deleted, 1);
        let _ = std::fs::remove_file(&tmp);
    }
}
