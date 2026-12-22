// SPDX-License-Identifier: Apache-2.0
//! AI Orchestra 2.0 — Hardware-Aware Governor planning.
//!
//! Combines the existing fail-closed resource guard, cascade prediction and
//! dynamic routing plan into one admission decision: whether a task may run,
//! where (zero-LLM fast path, shared GPU model, or shared CPU model), with how
//! much output/reasoning budget and concurrency, or why it is blocked.
//!
//! The Governor is a deterministic planner. It does not launch inference and
//! does not claim measured performance; `measured` is always false.
#![allow(dead_code)]

use super::*;
use crate::resource::HardwareProfile;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GovernorProfile {
    Eco,
    Balanced,
    Performance,
    Deep,
}

impl GovernorProfile {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "eco" => Some(Self::Eco),
            "balanced" => Some(Self::Balanced),
            "performance" => Some(Self::Performance),
            "deep" => Some(Self::Deep),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Eco => "eco",
            Self::Balanced => "balanced",
            Self::Performance => "performance",
            Self::Deep => "deep",
        }
    }

    fn concurrency_cap(self) -> u64 {
        match self {
            Self::Eco => 1,
            Self::Balanced => 1,
            Self::Performance => 2,
            Self::Deep => 4,
        }
    }
}

fn hardware_json(hw: &HardwareProfile) -> Value {
    json!({
        "name": hw.name,
        "os": hw.os,
        "cpu": hw.cpu,
        "simulated": hw.simulated,
        "headless": hw.headless,
        "total_ram_mib": hw.total_ram_mib,
        "available_ram_mib": hw.available_ram_mib,
        "host_available_mib": hw.host_available_mib,
        "disk_free_gib": hw.disk_free_gib,
        "gpu_name": hw.gpu_name,
        "gpu_total_vram_mib": hw.gpu_total_vram_mib,
        "gpu_free_vram_mib": hw.gpu_free_vram_mib,
        "gpu_temp_c": hw.gpu_temp_c,
        "cpu_temp_c": hw.cpu_temp_c,
        "psi_full": hw.psi_full,
        "telemetry_age_secs": hw.telemetry_age_secs,
    })
}

fn guard_json(budget: &resource::ResourceBudget) -> Value {
    json!({
        "ram_reserve_mib": budget.ram_reserve_mib,
        "usable_ram_mib": budget.usable_ram_mib,
        "usable_vram_mib": budget.usable_vram_mib,
        "max_slots_by_ram": budget.max_slots_by_ram,
        "telemetry_stale": budget.telemetry_stale,
        "thermal_blocked": budget.thermal_blocked,
        "memory_blocked": budget.memory_blocked,
        "storage_blocked": budget.storage_blocked,
    })
}

/// Produce an admission and execution plan for `task` on `hw`.
pub fn plan_governor(
    task: &str,
    hw: &HardwareProfile,
    profile: &str,
    base_output_tokens: u64,
    supports_reasoning_budget: bool,
    loaded_model: Option<&str>,
) -> std::result::Result<Value, String> {
    let task = task.trim();
    if task.is_empty() {
        return Err("task must not be empty".into());
    }
    let profile = GovernorProfile::parse(profile).ok_or_else(|| {
        format!("unknown governor profile '{profile}'; use eco, balanced, performance, or deep")
    })?;
    let base_output = base_output_tokens.clamp(64, 16384);
    let budget = resource::evaluate_budget(hw, 0, 85, 15.0);
    let cascade_est = cascade::predict_and_cascade(task);
    let deterministic = cascade_est.deterministic_answer.is_some();

    let mut block_reasons: Vec<&'static str> = Vec::new();
    if budget.memory_blocked {
        block_reasons.push("memory-pressure-or-insufficient-available-ram");
    }
    if budget.storage_blocked {
        block_reasons.push("insufficient-disk-space");
    }
    if budget.thermal_blocked {
        block_reasons.push("thermal-limit-reached");
    }
    if budget.telemetry_stale {
        block_reasons.push("telemetry-stale-or-missing");
    }
    let gpu_ready = hw.gpu_name.is_some() && budget.usable_vram_mib >= 2048;
    let cpu_ready = budget.usable_ram_mib >= 2048;
    if !deterministic && !gpu_ready && !cpu_ready {
        block_reasons.push("insufficient-local-memory-budget");
    }

    let blocked = !block_reasons.is_empty();
    let execution_mode = if blocked {
        "blocked"
    } else if deterministic {
        "deterministic_zero_llm"
    } else if gpu_ready {
        "local_gpu_shared_model"
    } else {
        "local_cpu_shared_model"
    };

    let output_budget = match profile {
        GovernorProfile::Eco => base_output.min(256),
        GovernorProfile::Balanced | GovernorProfile::Performance => base_output,
        GovernorProfile::Deep => base_output.saturating_mul(2).min(16384),
    };
    let reasoning_budget: Option<u64> = if deterministic || !supports_reasoning_budget {
        None
    } else {
        Some(match profile {
            GovernorProfile::Eco => 0,
            GovernorProfile::Balanced => 256.min(output_budget),
            GovernorProfile::Performance => 512.min(output_budget),
            GovernorProfile::Deep => 1024.min(output_budget),
        })
    };
    let concurrency = if blocked {
        0
    } else if deterministic {
        1
    } else {
        profile
            .concurrency_cap()
            .min(budget.max_slots_by_ram.max(1))
    };

    let routing_plan = routing::classify_and_plan(task, output_budget, supports_reasoning_budget);
    let loaded_model = loaded_model.map(str::trim).filter(|s| !s.is_empty());
    let model_required = !blocked && !deterministic;

    Ok(json!({
        "governor": "orchestra-governor/2.0-experimental",
        "measured": false,
        "task_chars": task.chars().count(),
        "profile": profile.as_str(),
        "hardware": hardware_json(hw),
        "resource_guard": guard_json(&budget),
        "admission": {
            "status": if blocked { "blocked" } else { "admitted" },
            "block_reasons": block_reasons,
        },
        "execution": {
            "mode": execution_mode,
            "model_required": model_required,
            "loaded_model": loaded_model,
            "model_selection": "defer_to_explicit_runtime_model_choice",
            "shared_model_strategy": routing_plan.shared_model_strategy,
            "concurrency": concurrency,
            "output_budget_tokens": output_budget,
            "reasoning_budget_tokens": reasoning_budget,
            "require_independent_verification": true,
            "verification_note": "Results may be recorded in VEX only after independent verification.",
        },
        "routing": routing_plan.to_json(),
        "cascade": cascade_est.to_json(),
    }))
}

pub struct GovernorRunConfig<'a> {
    pub task: &'a str,
    pub hw: &'a HardwareProfile,
    pub profile: &'a str,
    pub base_output_tokens: u64,
    pub supports_reasoning_budget: bool,
    pub loaded_model: Option<&'a str>,
    pub simulated_hardware: bool,
    /// Optional VEX database. A record is written only when the run produced
    /// an independently verified success AND `verifier` names the independent
    /// verifier (self-claims such as "model" or "agent" are rejected by VEX).
    pub vex_db: Option<&'a Path>,
    pub verifier: Option<&'a str>,
}

/// Execute the Governor plan. This iteration wires only the deterministic
/// zero-LLM path: model-backed execution is explicitly refused (fail closed)
/// rather than launching inference without an approved runtime.
pub fn run_governor(cfg: &GovernorRunConfig<'_>) -> std::result::Result<Value, String> {
    let plan = plan_governor(
        cfg.task,
        cfg.hw,
        cfg.profile,
        cfg.base_output_tokens,
        cfg.supports_reasoning_budget,
        cfg.loaded_model,
    )?;
    let status = plan["admission"]["status"].as_str().unwrap_or("blocked");
    let mode = plan["execution"]["mode"].as_str().unwrap_or("blocked");
    let mut run = json!({
        "governor_run": "orchestra-governor-run/2.0-experimental",
        "measured": false,
        "simulated_hardware": cfg.simulated_hardware,
        "plan": plan,
        "executed": false,
        "status": "blocked",
        "answer": null,
        "verification": {"performed": false, "verified": false},
        "vex_record": null,
    });
    if status != "admitted" {
        run["status"] = json!("blocked");
        run["reason"] = json!("admission blocked by resource guard; nothing was executed");
        return Ok(run);
    }
    if mode != "deterministic_zero_llm" {
        run["status"] = json!("refused_runtime_unavailable");
        run["reason"] = json!(
            "model-backed execution is not wired into governor-run; refusing to launch inference (fail closed)"
        );
        return Ok(run);
    }
    let planned_answer = plan["cascade"]["deterministic_answer"]
        .as_str()
        .ok_or("deterministic plan is missing its answer")?
        .to_string();
    // Independent recomputation: a fresh pass over the task must produce the
    // same answer before the result is considered verified.
    let recomputed = cascade::predict_and_cascade(cfg.task).deterministic_answer;
    let answer_hash = shield::sha256_hex(&planned_answer);
    let verified = recomputed.as_deref() == Some(planned_answer.as_str());
    run["executed"] = json!(true);
    run["status"] = json!(if verified {
        "completed"
    } else {
        "verification_failed"
    });
    run["answer"] = json!(planned_answer);
    run["verification"] = json!({
        "performed": true,
        "verified": verified,
        "method": "deterministic-recompute",
        "answer_sha256": answer_hash,
    });

    if let Some(db) = cfg.vex_db {
        if verified {
            match cfg.verifier.map(str::trim).filter(|v| !v.is_empty()) {
                Some(verifier) => {
                    let conn = vex::open(db)?;
                    let rec = vex::add_experience(
                        &conn,
                        &vex::NewExperience {
                            task: cfg.task.to_string(),
                            model: "deterministic-zero-llm".to_string(),
                            strategy: format!("governor:{}", cfg.profile),
                            outcome: "verified_success".to_string(),
                            verifier: verifier.to_string(),
                            evidence: format!(
                                "governor deterministic recompute matched; answer_sha256={answer_hash}; simulated_hardware={}",
                                cfg.simulated_hardware
                            ),
                            tokens: Some(0),
                            latency_ms: None,
                        },
                    )?;
                    run["vex_record"] =
                        json!({"recorded": true, "id": rec.id, "entry_hash": rec.entry_hash});
                }
                None => {
                    run["vex_record"] = json!({
                        "recorded": false,
                        "reason": "no independent verifier supplied (--verifier); verified outcomes are not recorded without one"
                    });
                }
            }
        } else {
            run["vex_record"] = json!({"recorded": false, "reason": "verification failed"});
        }
    }
    Ok(run)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sim(name: &str) -> HardwareProfile {
        resource::simulation_profile(name).expect("known simulation profile")
    }

    #[test]
    fn deterministic_task_uses_zero_llm_path_without_model() {
        let out = plan_governor(
            "Compute 42 * 13",
            &sim("legion-32"),
            "balanced",
            512,
            true,
            None,
        )
        .unwrap();
        assert_eq!(out["admission"]["status"], "admitted");
        assert_eq!(out["execution"]["mode"], "deterministic_zero_llm");
        assert_eq!(out["execution"]["model_required"], false);
        assert_eq!(out["execution"]["concurrency"], 1);
        assert_eq!(out["execution"]["reasoning_budget_tokens"], Value::Null);
        assert_eq!(out["measured"], false);
        assert_eq!(out["hardware"]["simulated"], true);
        assert_eq!(out["cascade"]["deterministic_answer"], "546");
    }

    #[test]
    fn gpu_and_cpu_profiles_select_matching_shared_model_mode() {
        let task = "Fix the rust borrow checker error in controller.rs";
        let gpu = plan_governor(
            task,
            &sim("legion-32"),
            "balanced",
            512,
            true,
            Some("local/qwen3-8b"),
        )
        .unwrap();
        assert_eq!(gpu["admission"]["status"], "admitted");
        assert_eq!(gpu["execution"]["mode"], "local_gpu_shared_model");
        assert_eq!(gpu["execution"]["model_required"], true);
        assert_eq!(gpu["execution"]["loaded_model"], "local/qwen3-8b");
        assert_eq!(gpu["execution"]["concurrency"], 1);
        assert_eq!(gpu["execution"]["reasoning_budget_tokens"], 256);
        assert_eq!(gpu["execution"]["require_independent_verification"], true);

        let cpu = plan_governor(task, &sim("cpu-16"), "balanced", 512, false, None).unwrap();
        assert_eq!(cpu["admission"]["status"], "admitted");
        assert_eq!(cpu["execution"]["mode"], "local_cpu_shared_model");
        assert_eq!(cpu["execution"]["reasoning_budget_tokens"], Value::Null);
    }

    #[test]
    fn profiles_scale_effort_within_ram_slot_ceiling() {
        let task = "Fix the rust borrow checker error in controller.rs";
        let hw = sim("legion-32");
        let eco = plan_governor(task, &hw, "eco", 512, true, None).unwrap();
        assert_eq!(eco["execution"]["output_budget_tokens"], 256);
        assert_eq!(eco["execution"]["reasoning_budget_tokens"], 0);
        assert_eq!(eco["execution"]["concurrency"], 1);

        let perf = plan_governor(task, &hw, "performance", 512, true, None).unwrap();
        assert_eq!(perf["execution"]["concurrency"], 2);
        assert_eq!(perf["execution"]["reasoning_budget_tokens"], 512);

        let deep = plan_governor(task, &hw, "deep", 512, true, None).unwrap();
        // legion-32 has a two-slot RAM policy ceiling even though deep allows four.
        assert_eq!(deep["execution"]["concurrency"], 2);
        assert_eq!(deep["execution"]["output_budget_tokens"], 1024);

        assert!(GovernorProfile::parse("turbo").is_none());
        assert!(plan_governor(task, &hw, "turbo", 512, true, None).is_err());
        assert!(plan_governor("   ", &hw, "balanced", 512, true, None).is_err());
    }

    #[test]
    fn low_disk_and_thermal_pressure_fail_closed() {
        let task = "Fix the rust borrow checker error in controller.rs";
        let mut hw = sim("legion-32");
        hw.disk_free_gib = Some(2.0);
        let out = plan_governor(task, &hw, "balanced", 512, true, None).unwrap();
        assert_eq!(out["admission"]["status"], "blocked");
        assert_eq!(out["execution"]["mode"], "blocked");
        assert_eq!(out["execution"]["model_required"], false);
        assert_eq!(out["execution"]["concurrency"], 0);
        assert!(out["admission"]["block_reasons"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "insufficient-disk-space"));

        let mut hot = sim("legion-32");
        hot.gpu_temp_c = Some(95);
        let out = plan_governor(task, &hot, "balanced", 512, true, None).unwrap();
        assert_eq!(out["admission"]["status"], "blocked");
        assert!(out["admission"]["block_reasons"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "thermal-limit-reached"));

        let mut stale = sim("legion-32");
        stale.telemetry_age_secs = None;
        let out = plan_governor(task, &stale, "balanced", 512, true, None).unwrap();
        assert_eq!(out["admission"]["status"], "blocked");
        assert!(out["admission"]["block_reasons"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "telemetry-stale-or-missing"));
    }

    #[test]
    fn governor_run_executes_only_deterministic_tasks_and_fails_closed_otherwise() {
        let hw = sim("legion-32");
        let det = run_governor(&GovernorRunConfig {
            task: "Compute 42 * 13",
            hw: &hw,
            profile: "balanced",
            base_output_tokens: 512,
            supports_reasoning_budget: true,
            loaded_model: None,
            simulated_hardware: true,
            vex_db: None,
            verifier: None,
        })
        .unwrap();
        assert_eq!(det["status"], "completed");
        assert_eq!(det["executed"], true);
        assert_eq!(det["answer"], "546");
        assert_eq!(det["verification"]["verified"], true);
        assert_eq!(det["verification"]["method"], "deterministic-recompute");
        assert_eq!(det["vex_record"], Value::Null);

        // Model-required tasks are refused: no inference is launched.
        let model_task = run_governor(&GovernorRunConfig {
            task: "Fix the rust borrow checker error in controller.rs",
            hw: &hw,
            profile: "balanced",
            base_output_tokens: 512,
            supports_reasoning_budget: true,
            loaded_model: Some("local/qwen3-8b"),
            simulated_hardware: true,
            vex_db: None,
            verifier: None,
        })
        .unwrap();
        assert_eq!(model_task["status"], "refused_runtime_unavailable");
        assert_eq!(model_task["executed"], false);
        assert!(model_task["answer"].is_null());

        // Resource-guard blocks refuse before any execution.
        let mut low_disk = sim("legion-32");
        low_disk.disk_free_gib = Some(2.0);
        let blocked = run_governor(&GovernorRunConfig {
            task: "Compute 42 * 13",
            hw: &low_disk,
            profile: "balanced",
            base_output_tokens: 512,
            supports_reasoning_budget: true,
            loaded_model: None,
            simulated_hardware: true,
            vex_db: None,
            verifier: None,
        })
        .unwrap();
        assert_eq!(blocked["status"], "blocked");
        assert_eq!(blocked["executed"], false);
    }

    #[test]
    fn governor_run_records_vex_only_with_independent_verifier() {
        let hw = sim("legion-32");
        let dir = std::env::temp_dir().join(format!(
            "orchestra-governor-vex-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        fs::create_dir_all(&dir).unwrap();
        let db = dir.join("vex.sqlite");

        // No verifier supplied: run succeeds but nothing is recorded in VEX.
        let unverified = run_governor(&GovernorRunConfig {
            task: "Compute 42 * 13",
            hw: &hw,
            profile: "balanced",
            base_output_tokens: 512,
            supports_reasoning_budget: true,
            loaded_model: None,
            simulated_hardware: true,
            vex_db: Some(&db),
            verifier: None,
        })
        .unwrap();
        assert_eq!(unverified["status"], "completed");
        assert_eq!(unverified["vex_record"]["recorded"], false);

        // Self-claim verifier names are rejected by VEX and never recorded.
        let self_claim = run_governor(&GovernorRunConfig {
            task: "Compute 42 * 13",
            hw: &hw,
            profile: "balanced",
            base_output_tokens: 512,
            supports_reasoning_budget: true,
            loaded_model: None,
            simulated_hardware: true,
            vex_db: Some(&db),
            verifier: Some("model"),
        });
        assert!(self_claim.is_err());

        // Independent verifier: recorded as verified_success with provenance.
        let recorded = run_governor(&GovernorRunConfig {
            task: "Compute 42 * 13",
            hw: &hw,
            profile: "balanced",
            base_output_tokens: 512,
            supports_reasoning_budget: true,
            loaded_model: None,
            simulated_hardware: true,
            vex_db: Some(&db),
            verifier: Some("governor-recompute-test"),
        })
        .unwrap();
        assert_eq!(recorded["vex_record"]["recorded"], true);
        let conn = vex::open(&db).unwrap();
        let rows = vex::list_experiences(&conn, 10, None).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].outcome, "verified_success");
        assert_eq!(rows[0].verifier, "governor-recompute-test");
        assert!(rows[0].evidence.contains("answer_sha256="));
        let _ = fs::remove_dir_all(&dir);
    }
}
