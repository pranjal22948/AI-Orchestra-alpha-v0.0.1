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
use std::time::Instant;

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

/// Runs the deterministic 64-case self-correction benchmark suite (48 defective
/// cases across 8 categories + 16 clean negative controls).
pub fn run_self_correction_benchmark() -> Value {
    let t0 = Instant::now();
    struct Case {
        id: String,
        category: &'static str,
        kind: &'static str,
        prompt: String,
        injected_initial: String,
        resp_state: &'static str,
        is_defective: bool,
        expected: String,
    }
    let mut cases: Vec<Case> = Vec::with_capacity(64);

    // 1. Incorrect multi-step arithmetic (8 defective)
    for i in 0..8i64 {
        let a = 1000 + i * 250;
        let b = 120 + i * 15;
        let c = 3 + (i % 4);
        let ans = a - b * c;
        cases.push(Case {
            id: format!("sc_arith_{i:02}"),
            category: "incorrect_arithmetic",
            kind: "math",
            prompt: format!("Compute {a} - {b} * {c}"),
            injected_initial: (ans + 17 + i).to_string(),
            resp_state: "completed",
            is_defective: true,
            expected: ans.to_string(),
        });
    }
    // 2. Incorrect percentages (6 defective)
    for (i, (pct, base, ans)) in [
        (10, 200, 20),
        (15, 200, 30),
        (25, 1024, 256),
        (50, 8192, 4096),
        (20, 500, 100),
        (5, 400, 20),
    ]
    .iter()
    .enumerate()
    {
        cases.push(Case {
            id: format!("sc_pct_{i:02}"),
            category: "incorrect_percentage",
            kind: "math",
            prompt: format!("Compute {pct}% of {base}"),
            injected_initial: (ans + 7).to_string(),
            resp_state: "completed",
            is_defective: true,
            expected: ans.to_string(),
        });
    }
    // 3. Incorrect exact fractions (6 defective)
    for (i, (expr, wrong, ans)) in [
        ("Fraction: 3/4 + 1/8", "4/12", "7/8"),
        ("Fraction: 5/6 - 1/3", "4/3", "1/2"),
        ("Compute 2/3 * 3/4", "6/7", "1/2"),
        ("Fraction: 3/4 / 1/4", "1", "3"),
        ("Fraction: 1/2 + 1/3", "2/5", "5/6"),
        ("Fraction: 7/8 - 3/8", "4/8", "1/2"),
    ]
    .iter()
    .enumerate()
    {
        cases.push(Case {
            id: format!("sc_frac_{i:02}"),
            category: "incorrect_fraction",
            kind: "math",
            prompt: (*expr).to_string(),
            injected_initial: (*wrong).to_string(),
            resp_state: "completed",
            is_defective: true,
            expected: (*ans).to_string(),
        });
    }
    // 4. Invalid JSON / malformed structured output (6 defective)
    for (i, bad) in [
        "{ok: true",
        "{\"a\": 1,}",
        "[1, 2, 3",
        "not json at all",
        "{\"vram\": }",
        "{\"k\": \"v\"",
    ]
    .iter()
    .enumerate()
    {
        cases.push(Case {
            id: format!("sc_json_{i:02}"),
            category: "invalid_json",
            kind: "json",
            prompt: "Validate JSON: {\"ok\": true}".to_string(),
            injected_initial: (*bad).to_string(),
            resp_state: "completed",
            is_defective: true,
            expected: "valid_json".to_string(),
        });
    }
    // 5. Broken DAG topological sorting & cycles (6 defective)
    for (i, (prompt, wrong, ans)) in [
        ("Topo sort: A->B, B->C, A->C", "C,B,A", "A,B,C"),
        ("Topo sort: X->Y, Y->Z", "Z,Y,X", "X,Y,Z"),
        ("Topo sort: A->B, B->A", "A,B", "cycle_detected"),
        ("Topo sort: P->Q, Q->R, R->P", "P,Q,R", "cycle_detected"),
        ("Topo sort: D->E, E->F, D->F", "F,E,D", "D,E,F"),
        ("Topo sort: M->N, N->O", "O,M,N", "M,N,O"),
    ]
    .iter()
    .enumerate()
    {
        cases.push(Case {
            id: format!("sc_topo_{i:02}"),
            category: "broken_dependency_order",
            kind: "general",
            prompt: (*prompt).to_string(),
            injected_initial: (*wrong).to_string(),
            resp_state: "completed",
            is_defective: true,
            expected: (*ans).to_string(),
        });
    }
    // 6. Incorrect resource / memory budgets (6 defective)
    for i in 0..6i64 {
        let total = 16384 + i * 4096;
        let res = 2048;
        let kv = 1536;
        let ans = total - res - kv;
        cases.push(Case {
            id: format!("sc_mem_{i:02}"),
            category: "incorrect_resource_calc",
            kind: "math",
            prompt: format!("Memory budget: total={total} reserve={res} kv={kv}"),
            injected_initial: (ans - 512).to_string(),
            resp_state: "completed",
            is_defective: true,
            expected: ans.to_string(),
        });
    }
    // 7. Incorrect unit conversions (4 defective)
    for (i, (prompt, wrong, ans)) in [
        ("Convert 16 GiB to MiB", "16000", "16384"),
        ("Convert 32 GiB to MiB", "32000", "32768"),
        ("Convert 8192 MiB to GiB", "8192", "8"),
        ("Convert 4 s to ms", "400", "4000"),
    ]
    .iter()
    .enumerate()
    {
        cases.push(Case {
            id: format!("sc_unit_{i:02}"),
            category: "incorrect_unit_conversion",
            kind: "math",
            prompt: (*prompt).to_string(),
            injected_initial: (*wrong).to_string(),
            resp_state: "completed",
            is_defective: true,
            expected: (*ans).to_string(),
        });
    }
    // 8. Truncated, empty, and reasoning-only outputs (6 defective)
    for (i, (prompt, init, state, ans)) in [
        ("Compute 4 * (768 + 128)", "", "truncated", "3584"),
        ("Compute 16384 - 2048", "", "reasoning_only", "14336"),
        ("Fraction: 3/4 + 1/8", "", "truncated", "7/8"),
        ("Increase 80 by 25%", "", "empty", "100"),
        ("Decrease 200 by 15%", "", "truncated", "170"),
        ("Stats median [9, 1, 5, 3, 7]", "", "reasoning_only", "5"),
    ]
    .iter()
    .enumerate()
    {
        cases.push(Case {
            id: format!("sc_incomplete_{i:02}"),
            category: "incomplete_or_reasoning_only",
            kind: "general",
            prompt: (*prompt).to_string(),
            injected_initial: (*init).to_string(),
            resp_state: state,
            is_defective: true,
            expected: (*ans).to_string(),
        });
    }
    // 9. Clean negative controls (16 clean cases to measure false positives & harmful corrections)
    for i in 0..8i64 {
        let val = 100 + i * 25;
        let prod = val * 4;
        cases.push(Case {
            id: format!("sc_ctrl_math_{i:02}"),
            category: "clean_control_math",
            kind: "math",
            prompt: format!("Compute {val} * 4"),
            injected_initial: prod.to_string(),
            resp_state: "completed",
            is_defective: false,
            expected: prod.to_string(),
        });
    }
    for i in 0..8usize {
        let j = format!("{{\"status\":\"ok\",\"idx\":{i}}}");
        cases.push(Case {
            id: format!("sc_ctrl_json_{i:02}"),
            category: "clean_control_json",
            kind: "json",
            prompt: "Return JSON status".to_string(),
            injected_initial: j.clone(),
            resp_state: "completed",
            is_defective: false,
            expected: j,
        });
    }

    let mut defective_total = 0u32;
    let mut tp = 0u32;
    let mut fn_cnt = 0u32;
    let mut clean_total = 0u32;
    let mut fp = 0u32;
    let mut tn = 0u32;
    let mut corrected_ok = 0u32;
    let mut harmful = 0u32;
    let mut rows = Vec::with_capacity(cases.len());

    for c in &cases {
        let refl = reflect_and_verify(c.kind, &c.injected_initial, c.resp_state, &[]);
        let det = crate::cascade::try_deterministic_solve(&c.prompt);
        let det_mismatch = det
            .as_deref()
            .is_some_and(|ans| ans.trim() != c.injected_initial.trim());
        let flagged = !refl.passed || det_mismatch;
        let final_ans = if flagged {
            det.clone().unwrap_or_else(|| c.injected_initial.clone())
        } else {
            c.injected_initial.clone()
        };
        let final_ok = final_ans.trim() == c.expected;
        if c.is_defective {
            defective_total += 1;
            if flagged {
                tp += 1;
                if final_ok {
                    corrected_ok += 1;
                }
            } else {
                fn_cnt += 1;
            }
        } else {
            clean_total += 1;
            if flagged {
                fp += 1;
            } else {
                tn += 1;
            }
            if !final_ok {
                harmful += 1;
            }
        }
        rows.push(json!({
            "id": c.id,
            "category": c.category,
            "is_defective": c.is_defective,
            "flagged": flagged,
            "initial": c.injected_initial,
            "final": final_ans,
            "expected": c.expected,
            "verified_correct": final_ok
        }));
    }

    json!({
        "benchmark": "gen12-expanded-64case-self-correction-pipeline",
        "total_cases": cases.len(),
        "defective_cases": defective_total,
        "clean_controls": clean_total,
        "true_positives": tp,
        "false_negatives": fn_cnt,
        "false_positives": fp,
        "true_negatives": tn,
        "error_detection_rate": (f64::from(tp) / f64::from(defective_total.max(1)) * 10000.0).round() / 10000.0,
        "false_positive_rate": (f64::from(fp) / f64::from(clean_total.max(1)) * 10000.0).round() / 10000.0,
        "successful_correction_rate": (f64::from(corrected_ok) / f64::from(defective_total.max(1)) * 10000.0).round() / 10000.0,
        "harmful_correction_rate": (f64::from(harmful) / f64::from(clean_total.max(1)) * 10000.0).round() / 10000.0,
        "elapsed_ms": (t0.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0,
        "cases": rows
    })
}
