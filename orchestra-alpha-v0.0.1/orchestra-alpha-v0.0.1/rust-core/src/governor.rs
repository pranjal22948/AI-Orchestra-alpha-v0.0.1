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
    // Bounded zero-LLM deterministic calculations use negligible RAM and must not
    // inherit the large-model reserve floor, while still refusing unknown/severe OOM (< 512 MiB).
    let det_memory_blocked = hw.available_ram_mib.is_none_or(|m| m < 512);
    if (!deterministic && budget.memory_blocked) || (deterministic && det_memory_blocked) {
        block_reasons.push("memory-pressure-or-insufficient-available-ram");
    }
    // Bounded zero-LLM deterministic calculations do not allocate model files or
    // persist large artifacts, so skip the disk-space floor for them while keeping
    // storage checks strict for all model/non-deterministic workloads.
    if !deterministic && budget.storage_blocked {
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

pub struct OpencodeBackend<'a> {
    pub base_url: &'a str,
    pub provider: Option<&'a str>,
    pub model: Option<&'a str>,
    pub wait_ms: u64,
    pub timeout_ms: u64,
    pub policy: Option<&'a shield::Policy>,
    pub audit_path: Option<&'a Path>,
    pub actor: &'a str,
}

pub struct OllamaBackend<'a> {
    pub base_url: &'a str,
    pub model: &'a str,
    pub num_ctx: Option<u32>,
    pub num_predict: Option<u32>,
    pub timeout_ms: u64,
    pub policy: Option<&'a shield::Policy>,
    pub audit_path: Option<&'a Path>,
    pub actor: &'a str,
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
    /// Optional explicit OpenCode backend for model-required tasks. When
    /// `None` (and no `OllamaBackend` is passed), model-required tasks fail
    /// closed with `refused_runtime_unavailable`.
    pub opencode: Option<OpencodeBackend<'a>>,
}

/// Execute the Governor plan. Deterministic zero-LLM tasks run locally and are
/// independently recomputed. Model-required tasks fail closed unless an
/// explicit `opencode` backend is supplied AND authorized by Shield policy
/// (`net.request` must evaluate to `allow`).
pub fn run_governor(cfg: &GovernorRunConfig<'_>) -> std::result::Result<Value, String> {
    run_governor_with_ollama(cfg, None)
}

/// Execute the Governor plan with an optional loopback Ollama backend.
/// Preserves the deterministic zero-LLM fast path (512 MiB OOM floor) and
/// fail-closed admission (6144 MiB model reserve floor). Local Ollama execution
/// validates loopback-only URLs and evaluates Shield `net.request` policy.
pub fn run_governor_with_ollama(
    cfg: &GovernorRunConfig<'_>,
    local_ollama: Option<&OllamaBackend<'_>>,
) -> std::result::Result<Value, String> {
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
        if let Some(ol) = local_ollama {
            let validated_url = ollama::validate_loopback_base(ol.base_url)?;
            let default_pol;
            let policy = match ol.policy {
                Some(p) => p,
                None => {
                    default_pol = shield::Policy::default_policy();
                    &default_pol
                }
            };
            let decision = shield::evaluate(policy, "net.request", &validated_url)?;
            if let Some(audit_path) = ol.audit_path {
                let entry = shield::append_audit(audit_path, ol.actor, &decision)?;
                run["shield_audit"] = entry.to_json();
            }
            run["shield_decision"] = decision.to_json();
            if decision.effect != shield::Effect::Allow {
                run["status"] = json!(match decision.effect {
                    shield::Effect::Deny => "shield_denied",
                    shield::Effect::Ask => "shield_approval_required",
                    shield::Effect::Allow => unreachable!(),
                });
                run["reason"] = json!(format!(
                    "Shield policy blocked net.request to {}: {}",
                    validated_url, decision.reason
                ));
                return Ok(run);
            }
            let model_name = {
                let m = ol.model.trim();
                if !m.is_empty() {
                    m.to_string()
                } else if let Some(lm) = cfg.loaded_model.map(str::trim).filter(|s| !s.is_empty()) {
                    lm.to_string()
                } else {
                    return Err(
                        "local Ollama execution requires a non-empty model name (--model)".into(),
                    );
                }
            };
            let req = ollama::OllamaChatRequest {
                base_url: validated_url.clone(),
                model: model_name,
                prompt: cfg.task.to_string(),
                num_ctx: ol.num_ctx,
                num_predict: ol.num_predict,
                timeout_ms: ol.timeout_ms,
            };
            let res = ollama::chat_once(&req, None, None, ol.actor)?;
            run["executed"] = json!(true);
            run["status"] = json!(if res.completed {
                "completed"
            } else {
                "partial"
            });
            run["answer"] = json!(res.content);
            run["backend"] = json!({
                "adapter": "ollama",
                "loopback": true,
                "base_url": validated_url,
                "model": res.model,
                "prompt_eval_count": res.prompt_eval_count,
                "eval_count": res.eval_count,
                "total_duration_ns": res.total_duration_ns,
                "elapsed_ms": res.elapsed_ms,
            });
            run["verification"] = json!({
                "performed": false,
                "verified": false,
                "method": "none",
                "note": "Model output is unverified; do not record as verified_success in VEX without an independent verifier.",
            });
            return Ok(run);
        }

        let Some(oc) = &cfg.opencode else {
            run["status"] = json!("refused_runtime_unavailable");
            run["reason"] = json!(
                "model-backed execution is not configured; pass --local-ollama-url or --opencode-url to opt in (fail closed)"
            );
            return Ok(run);
        };
        let default_pol;
        let policy = match oc.policy {
            Some(p) => p,
            None => {
                default_pol = shield::Policy::default_policy();
                &default_pol
            }
        };
        let decision = shield::evaluate(policy, "net.request", oc.base_url)?;
        if let Some(audit_path) = oc.audit_path {
            let entry = shield::append_audit(audit_path, oc.actor, &decision)?;
            run["shield_audit"] = entry.to_json();
        }
        run["shield_decision"] = decision.to_json();
        if decision.effect != shield::Effect::Allow {
            run["status"] = json!(match decision.effect {
                shield::Effect::Deny => "shield_denied",
                shield::Effect::Ask => "shield_approval_required",
                shield::Effect::Allow => unreachable!(),
            });
            run["reason"] = json!(format!(
                "Shield policy blocked net.request to {}: {}",
                oc.base_url, decision.reason
            ));
            return Ok(run);
        }
        let model_ref =
            match (oc.provider, oc.model) {
                (Some(p), Some(m)) => Some((p, m)),
                (None, None) => None,
                _ => return Err(
                    "opencode backend requires both provider and model when either is specified"
                        .into(),
                ),
            };
        let auth = adapters::opencode_auth_header();
        let created = adapters::opencode_create_session(
            oc.base_url,
            auth.as_deref(),
            "orchestra-governor",
            None,
            model_ref,
            oc.timeout_ms,
        )?;
        let session_id = created["data"]["id"]
            .as_str()
            .ok_or("opencode session.create response missing data.id")?
            .to_string();
        let turn = adapters::opencode_prompt_and_wait(
            oc.base_url,
            auth.as_deref(),
            &session_id,
            cfg.task,
            oc.wait_ms,
            oc.timeout_ms,
        );
        // Best-effort cleanup of the ephemeral session.
        let delete_ok = adapters::opencode_delete_session(
            oc.base_url,
            auth.as_deref(),
            &session_id,
            oc.timeout_ms,
        )
        .is_ok();
        let turn = turn?;
        let completed = turn["completed"].as_bool().unwrap_or(false);
        let timed_out = turn["timed_out"].as_bool().unwrap_or(false);
        run["executed"] = json!(true);
        run["status"] = json!(if completed {
            "completed"
        } else if timed_out {
            "timed_out"
        } else {
            "backend_error"
        });
        run["answer"] = turn.get("assistant_text").cloned().unwrap_or(Value::Null);
        run["backend"] = json!({
            "adapter": "opencode",
            "session_id": session_id,
            "session_deleted": delete_ok,
            "timed_out": timed_out,
            "completed": completed,
            "session_status": turn.get("session_status").cloned().unwrap_or(Value::Null),
            "polls": turn.get("polls").cloned().unwrap_or(Value::Null),
        });
        // Never fabricate verification for model-generated answers.
        run["verification"] = json!({
            "performed": false,
            "verified": false,
            "method": "none",
            "note": "Model output is unverified; do not record as verified_success in VEX without an independent verifier.",
        });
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

/// Hybrid cloud-local execution policies. Never silently switches to a paid
/// provider; escalation requires explicit authorization and remaining budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HybridMode {
    LocalOnly,
    CloudOnly,
    LocalFirst,
    CloudSupervisedLocal,
    QualityFirst,
    EfficiencyFirst,
}

impl HybridMode {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "local-only" => Some(Self::LocalOnly),
            "cloud-only" => Some(Self::CloudOnly),
            "local-first" => Some(Self::LocalFirst),
            "cloud-supervised-local" => Some(Self::CloudSupervisedLocal),
            "quality-first" => Some(Self::QualityFirst),
            "efficiency-first" => Some(Self::EfficiencyFirst),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::LocalOnly => "local-only",
            Self::CloudOnly => "cloud-only",
            Self::LocalFirst => "local-first",
            Self::CloudSupervisedLocal => "cloud-supervised-local",
            Self::QualityFirst => "quality-first",
            Self::EfficiencyFirst => "efficiency-first",
        }
    }
}

/// Build an explainable hybrid cloud-local execution & supervision plan.
///
/// Guarantees:
/// - Deterministic zero-LLM tasks execute locally with 0 escalations.
/// - Resource-guard blocks refuse before any model call.
/// - Escalation is allowed only when authorized, justified by mode/risk, and
///   within `max_requests`. Agreement by a second model is never treated as
///   proof of correctness.
pub fn plan_hybrid_supervision(
    task: &str,
    hw: &HardwareProfile,
    mode: HybridMode,
    profile: &str,
    max_requests: u64,
    cloud_authorized: bool,
    primary_verified: Option<bool>,
) -> std::result::Result<Value, String> {
    let base = plan_governor(task, hw, profile, 512, true, None)?;
    let admitted = base["admission"]["status"].as_str() == Some("admitted");
    let deterministic = base["execution"]["mode"].as_str() == Some("deterministic_zero_llm");

    if !admitted {
        return Ok(json!({
            "hybrid": "orchestra-hybrid/2.0-experimental",
            "mode": mode.as_str(),
            "status": "blocked",
            "initial_tier": "none",
            "escalate": false,
            "requests_planned": 0,
            "max_requests": max_requests,
            "cloud_authorized": cloud_authorized,
            "explanation": "Resource guard blocked admission; no model request permitted.",
            "governor_plan": base,
        }));
    }

    if deterministic {
        return Ok(json!({
            "hybrid": "orchestra-hybrid/2.0-experimental",
            "mode": mode.as_str(),
            "status": "deterministic_zero_llm",
            "initial_tier": "zero_llm",
            "escalate": false,
            "requests_planned": 0,
            "max_requests": max_requests,
            "cloud_authorized": cloud_authorized,
            "explanation": "Task solved deterministically with independent recomputation; zero model calls or escalation needed.",
            "governor_plan": base,
        }));
    }

    let initial_tier = match mode {
        HybridMode::CloudOnly | HybridMode::QualityFirst => {
            if cloud_authorized {
                "cloud"
            } else {
                "blocked_cloud_unauthorized"
            }
        }
        HybridMode::LocalOnly
        | HybridMode::LocalFirst
        | HybridMode::CloudSupervisedLocal
        | HybridMode::EfficiencyFirst => "local",
    };

    if initial_tier == "blocked_cloud_unauthorized" {
        return Ok(json!({
            "hybrid": "orchestra-hybrid/2.0-experimental",
            "mode": mode.as_str(),
            "status": "refused_cloud_unauthorized",
            "initial_tier": "none",
            "escalate": false,
            "requests_planned": 0,
            "max_requests": max_requests,
            "cloud_authorized": false,
            "explanation": "Mode requires an authorized cloud provider; refusing to silently switch to a paid service.",
            "governor_plan": base,
        }));
    }

    let wants_supervision = matches!(
        mode,
        HybridMode::LocalFirst | HybridMode::CloudSupervisedLocal
    ) && primary_verified == Some(false);
    let can_escalate = wants_supervision && cloud_authorized && max_requests >= 2;
    let requests_planned = if max_requests == 0 {
        0
    } else if can_escalate {
        2
    } else {
        1
    };
    let status = if max_requests == 0 {
        "budget_exhausted"
    } else if can_escalate {
        "escalate_to_cloud_supervisor"
    } else {
        "execute_initial_tier"
    };
    let explanation = if max_requests == 0 {
        "Request budget exhausted before dispatch."
    } else if can_escalate {
        "Primary attempt failed independent verification; escalating to authorized cloud supervisor. Corrected output still requires independent verification."
    } else if wants_supervision && !cloud_authorized {
        "Escalation desired after verification failure, but cloud provider is not authorized; refusing silent paid fallback."
    } else if wants_supervision && max_requests < 2 {
        "Escalation desired after verification failure, but max_requests < 2 prevents reserving a supervisor call."
    } else {
        "Executing initial authorized tier only; second-model agreement is never treated as proof of correctness."
    };

    Ok(json!({
        "hybrid": "orchestra-hybrid/2.0-experimental",
        "mode": mode.as_str(),
        "status": status,
        "initial_tier": initial_tier,
        "escalate": can_escalate,
        "requests_planned": requests_planned,
        "max_requests": max_requests,
        "cloud_authorized": cloud_authorized,
        "requires_independent_verification": true,
        "explanation": explanation,
        "governor_plan": base,
    }))
}

pub struct HybridRunConfig<'a> {
    pub task: &'a str,
    pub hw: &'a HardwareProfile,
    pub mode: HybridMode,
    pub profile: &'a str,
    pub max_requests: u64,
    pub cloud_authorized: bool,
    pub primary_verified: Option<bool>,
    pub primary: Option<OpencodeBackend<'a>>,
    pub supervisor: Option<OpencodeBackend<'a>>,
}

fn invoke_shield_gated_opencode(
    oc: &OpencodeBackend<'_>,
    prompt: &str,
    title: &str,
) -> std::result::Result<Value, String> {
    let default_pol;
    let policy = match oc.policy {
        Some(p) => p,
        None => {
            default_pol = shield::Policy::default_policy();
            &default_pol
        }
    };
    let decision = shield::evaluate(policy, "net.request", oc.base_url)?;
    let audit = match oc.audit_path {
        Some(p) => Some(shield::append_audit(p, oc.actor, &decision)?.to_json()),
        None => None,
    };
    if decision.effect != shield::Effect::Allow {
        return Ok(json!({
            "executed": false,
            "status": match decision.effect {
                shield::Effect::Deny => "shield_denied",
                shield::Effect::Ask => "shield_approval_required",
                shield::Effect::Allow => unreachable!(),
            },
            "shield_decision": decision.to_json(),
            "shield_audit": audit,
            "answer": null,
        }));
    }
    let model_ref = match (oc.provider, oc.model) {
        (Some(p), Some(m)) => Some((p, m)),
        (None, None) => None,
        _ => {
            return Err("opencode backend requires both provider and model when specified".into());
        }
    };
    let auth = adapters::opencode_auth_header();
    let created = adapters::opencode_create_session(
        oc.base_url,
        auth.as_deref(),
        title,
        None,
        model_ref,
        oc.timeout_ms,
    )?;
    let session_id = created["data"]["id"]
        .as_str()
        .ok_or("opencode session.create response missing data.id")?
        .to_string();
    let turn = adapters::opencode_prompt_and_wait(
        oc.base_url,
        auth.as_deref(),
        &session_id,
        prompt,
        oc.wait_ms,
        oc.timeout_ms,
    );
    let session_deleted =
        adapters::opencode_delete_session(oc.base_url, auth.as_deref(), &session_id, oc.timeout_ms)
            .is_ok();
    let turn = turn?;
    let completed = turn["completed"].as_bool().unwrap_or(false);
    let timed_out = turn["timed_out"].as_bool().unwrap_or(false);
    Ok(json!({
        "executed": true,
        "status": if completed { "completed" } else if timed_out { "timed_out" } else { "backend_error" },
        "session_id": session_id,
        "session_deleted": session_deleted,
        "shield_decision": decision.to_json(),
        "shield_audit": audit,
        "answer": turn.get("assistant_text").cloned().unwrap_or(Value::Null),
    }))
}

/// Real hybrid execution coordinator consuming `plan_hybrid_supervision()`.
/// Enforces `max_requests` directly in the backend before every HTTP dispatch,
/// checks Shield policy on each endpoint, never silently switches to a paid
/// provider, and never marks unverified model outputs as `verified: true`.
pub fn run_hybrid_supervision(cfg: &HybridRunConfig<'_>) -> std::result::Result<Value, String> {
    let plan = plan_hybrid_supervision(
        cfg.task,
        cfg.hw,
        cfg.mode,
        cfg.profile,
        cfg.max_requests,
        cfg.cloud_authorized,
        cfg.primary_verified,
    )?;
    let plan_status = plan["status"].as_str().unwrap_or("blocked");
    if plan_status == "deterministic_zero_llm" {
        let det = run_governor(&GovernorRunConfig {
            task: cfg.task,
            hw: cfg.hw,
            profile: cfg.profile,
            base_output_tokens: 512,
            supports_reasoning_budget: true,
            loaded_model: None,
            simulated_hardware: cfg.hw.simulated,
            vex_db: None,
            verifier: None,
            opencode: None,
        })?;
        return Ok(json!({
            "hybrid_run": "orchestra-hybrid-run/2.0-experimental",
            "mode": cfg.mode.as_str(),
            "status": det["status"],
            "requests_used": 0,
            "max_requests": cfg.max_requests,
            "escalated": false,
            "answer": det["answer"],
            "verification": det["verification"],
            "plan": plan,
        }));
    }
    let Some(primary) = &cfg.primary else {
        return Ok(plan);
    };
    if matches!(
        plan_status,
        "blocked" | "budget_exhausted" | "refused_cloud_unauthorized"
    ) || cfg.max_requests == 0
    {
        return Ok(json!({
            "hybrid_run": "orchestra-hybrid-run/2.0-experimental",
            "mode": cfg.mode.as_str(),
            "status": plan_status,
            "requests_used": 0,
            "max_requests": cfg.max_requests,
            "escalated": false,
            "answer": null,
            "verification": {"performed": false, "verified": false, "method": "none"},
            "plan": plan,
        }));
    }

    let mut requests_used = 0u64;
    let primary_res = invoke_shield_gated_opencode(primary, cfg.task, "orchestra-hybrid-primary")?;
    if primary_res["executed"].as_bool() == Some(true) {
        requests_used += 1;
    }
    let primary_answer = primary_res.get("answer").cloned().unwrap_or(Value::Null);
    let primary_status = primary_res["status"].as_str().unwrap_or("error");
    let wants_escalation = matches!(
        cfg.mode,
        HybridMode::LocalFirst | HybridMode::CloudSupervisedLocal
    ) && (cfg.primary_verified == Some(false)
        || primary_status != "completed");
    let mut escalated = false;
    let mut supervisor_res = Value::Null;
    let mut final_answer = primary_answer.clone();
    let mut final_status = primary_status.to_string();

    if wants_escalation
        && cfg.cloud_authorized
        && requests_used < cfg.max_requests
        && cfg.supervisor.is_some()
    {
        let sup = cfg.supervisor.as_ref().expect("checked is_some");
        let clean_task: String = cfg
            .task
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        let clean_draft: String = primary_answer
            .as_str()
            .unwrap_or("")
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        let review_prompt = format!(
            "Review and correct this initial draft. TASK: {} | INITIAL DRAFT: {}",
            clean_task.trim(),
            clean_draft.trim()
        );
        let sr = invoke_shield_gated_opencode(sup, &review_prompt, "orchestra-hybrid-supervisor")?;
        if sr["executed"].as_bool() == Some(true) {
            requests_used += 1;
            escalated = true;
            final_answer = sr.get("answer").cloned().unwrap_or(final_answer);
            final_status = sr["status"].as_str().unwrap_or(&final_status).to_string();
        }
        supervisor_res = sr;
    }

    Ok(json!({
        "hybrid_run": "orchestra-hybrid-run/2.0-experimental",
        "mode": cfg.mode.as_str(),
        "status": final_status,
        "requests_used": requests_used,
        "max_requests": cfg.max_requests,
        "escalated": escalated,
        "answer": final_answer,
        "primary": primary_res,
        "supervisor": supervisor_res,
        "verification": {
            "performed": false,
            "verified": false,
            "method": "none",
            "note": "Second-model review is NOT independent verification; do not promote to verified VEX without an independent check.",
        },
        "plan": plan,
    }))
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
            opencode: None,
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
            opencode: None,
        })
        .unwrap();
        assert_eq!(model_task["status"], "refused_runtime_unavailable");
        assert_eq!(model_task["executed"], false);
        assert!(model_task["answer"].is_null());

        // Resource-guard storage floor still blocks non-deterministic/model tasks before execution.
        let mut low_disk = sim("legion-32");
        low_disk.disk_free_gib = Some(2.0);
        let blocked = run_governor(&GovernorRunConfig {
            task: "Summarize the trade-offs of KV-cache quantization",
            hw: &low_disk,
            profile: "balanced",
            base_output_tokens: 512,
            supports_reasoning_budget: true,
            loaded_model: None,
            simulated_hardware: true,
            vex_db: None,
            verifier: None,
            opencode: None,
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
            opencode: None,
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
            opencode: None,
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
            opencode: None,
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

    #[test]
    fn hybrid_supervision_respects_authorization_budget_and_zero_llm() {
        let hw = sim("legion-32");
        let det = plan_hybrid_supervision(
            "Compute 42 * 13",
            &hw,
            HybridMode::CloudSupervisedLocal,
            "balanced",
            2,
            true,
            None,
        )
        .unwrap();
        assert_eq!(det["status"], "deterministic_zero_llm");
        assert_eq!(det["requests_planned"], 0);
        assert_eq!(det["escalate"], false);

        // Local-only never escalates even when primary verification fails.
        let local = plan_hybrid_supervision(
            "Fix borrow checker error",
            &hw,
            HybridMode::LocalOnly,
            "balanced",
            3,
            true,
            Some(false),
        )
        .unwrap();
        assert_eq!(local["escalate"], false);
        assert_eq!(local["requests_planned"], 1);

        // Cloud-only refuses when cloud is not authorized.
        let denied = plan_hybrid_supervision(
            "Design lock manager",
            &hw,
            HybridMode::CloudOnly,
            "balanced",
            2,
            false,
            None,
        )
        .unwrap();
        assert_eq!(denied["status"], "refused_cloud_unauthorized");
        assert_eq!(denied["requests_planned"], 0);

        // Cloud-supervised escalates only when authorized AND budget >= 2.
        let esc = plan_hybrid_supervision(
            "Design lock manager",
            &hw,
            HybridMode::CloudSupervisedLocal,
            "balanced",
            2,
            true,
            Some(false),
        )
        .unwrap();
        assert_eq!(esc["status"], "escalate_to_cloud_supervisor");
        assert_eq!(esc["escalate"], true);
        assert_eq!(esc["requests_planned"], 2);

        let low_budget = plan_hybrid_supervision(
            "Design lock manager",
            &hw,
            HybridMode::CloudSupervisedLocal,
            "balanced",
            1,
            true,
            Some(false),
        )
        .unwrap();
        assert_eq!(low_budget["escalate"], false);
        assert_eq!(low_budget["requests_planned"], 1);
    }

    fn spawn_hybrid_mock(reply: &'static str) -> (String, std::thread::JoinHandle<()>) {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            for _ in 0..4 {
                let Ok((mut s, _)) = listener.accept() else {
                    break;
                };
                let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(2)));
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("");
                let (status, body) = if first.starts_with("POST /api/session ") {
                    (
                        "200 OK",
                        r#"{"id":"ses_hyb","status":"running"}"#.to_string(),
                    )
                } else if first.starts_with("POST /api/session/ses_hyb/prompt ") {
                    ("200 OK", r#"{"accepted":true}"#.to_string())
                } else if first.starts_with("GET /api/session/ses_hyb/message ") {
                    (
                        "200 OK",
                        format!(
                            r#"[{{"role":"assistant","parts":[{{"type":"text","text":"{reply}"}}]}}]"#
                        ),
                    )
                } else if first.starts_with("GET /api/session/ses_hyb ") {
                    ("200 OK", r#"{"id":"ses_hyb","status":"idle"}"#.to_string())
                } else if first.starts_with("DELETE /api/session/ses_hyb ") {
                    ("204 No Content", String::new())
                } else {
                    ("404 Not Found", r#"{"error":"not found"}"#.to_string())
                };
                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = s.write_all(resp.as_bytes());
                let _ = s.flush();
                let _ = s.shutdown(std::net::Shutdown::Write);
            }
        });
        (format!("http://{addr}"), handle)
    }

    #[test]
    fn hybrid_supervision_executes_primary_and_escalates_within_backend_budget() {
        let hw = sim("legion-32");
        let (p_url, p_h) = spawn_hybrid_mock("local draft");
        let (s_url, s_h) = spawn_hybrid_mock("supervisor correction");
        let out = run_hybrid_supervision(&HybridRunConfig {
            task: "Fix deadlock in scheduler",
            hw: &hw,
            mode: HybridMode::CloudSupervisedLocal,
            profile: "balanced",
            max_requests: 2,
            cloud_authorized: true,
            primary_verified: Some(false),
            primary: Some(OpencodeBackend {
                base_url: &p_url,
                provider: None,
                model: None,
                wait_ms: 2000,
                timeout_ms: 2000,
                policy: None,
                audit_path: None,
                actor: "test",
            }),
            supervisor: Some(OpencodeBackend {
                base_url: &s_url,
                provider: None,
                model: None,
                wait_ms: 2000,
                timeout_ms: 2000,
                policy: None,
                audit_path: None,
                actor: "test",
            }),
        })
        .unwrap();
        let _ = p_h.join();
        let _ = s_h.join();
        assert_eq!(out["requests_used"], 2);
        assert_eq!(out["escalated"], true);
        assert_eq!(out["answer"], "supervisor correction");
        assert_eq!(out["verification"]["verified"], false);
    }

    #[test]
    fn deterministic_task_bypasses_storage_floor_while_model_task_stays_blocked() {
        let hw = crate::resource::HardwareProfile {
            name: "low-disk-tmpfs".into(),
            os: "linux".into(),
            cpu: None,
            total_ram_mib: Some(16384),
            available_ram_mib: Some(10240),
            gpu_name: None,
            gpu_total_vram_mib: None,
            gpu_free_vram_mib: None,
            gpu_temp_c: None,
            cpu_temp_c: None,
            disk_free_gib: Some(2.0),
            psi_full: Some(0.0),
            telemetry_age_secs: Some(0.0),
            headless: true,
            host_available_mib: None,
            simulated: true,
        };
        let det = plan_governor("Compute 42 * 13", &hw, "balanced", 512, false, None).unwrap();
        assert_eq!(det["admission"]["status"], "admitted");
        assert_eq!(det["execution"]["mode"], "deterministic_zero_llm");
        assert_eq!(det["cascade"]["deterministic_answer"], "546");

        let model = plan_governor(
            "Summarize the trade-offs of KV-cache quantization",
            &hw,
            "balanced",
            512,
            false,
            None,
        )
        .unwrap();
        assert_eq!(model["admission"]["status"], "blocked");
        let reasons = model["admission"]["block_reasons"].as_array().unwrap();
        assert!(reasons.iter().any(|r| r == "insufficient-disk-space"));

        // Deterministic tasks must still respect thermal/telemetry/memory-pressure guards.
        let mut hot = hw.clone();
        hot.cpu_temp_c = Some(95);
        hot.disk_free_gib = Some(50.0);
        let hot_plan =
            plan_governor("Compute 42 * 13", &hot, "balanced", 512, false, None).unwrap();
        assert_eq!(hot_plan["admission"]["status"], "blocked");
        let hot_reasons = hot_plan["admission"]["block_reasons"].as_array().unwrap();
        assert!(hot_reasons.iter().any(|r| r == "thermal-limit-reached"));
    }

    #[test]
    fn deterministic_uses_bounded_ram_floor_while_model_keeps_reserve() {
        let mut hw = HardwareProfile {
            name: "tight-ram".into(),
            os: "linux".into(),
            cpu: None,
            total_ram_mib: Some(15707),
            available_ram_mib: Some(5500), // below 6144 MiB model reserve, above 512 MiB OOM floor
            disk_free_gib: Some(32.0),
            gpu_name: None,
            gpu_total_vram_mib: None,
            gpu_free_vram_mib: None,
            gpu_temp_c: None,
            cpu_temp_c: None,
            psi_full: Some(0.0),
            telemetry_age_secs: Some(0.0),
            headless: false,
            host_available_mib: None,
            simulated: true,
        };
        let det = plan_governor("Compute 42 * 13", &hw, "balanced", 512, false, None).unwrap();
        assert_eq!(det["admission"]["status"], "admitted");
        assert_eq!(det["execution"]["mode"], "deterministic_zero_llm");
        assert_eq!(det["cascade"]["deterministic_answer"], "546");

        let model = plan_governor(
            "Summarize the trade-offs of KV-cache quantization",
            &hw,
            "balanced",
            512,
            false,
            None,
        )
        .unwrap();
        assert_eq!(model["admission"]["status"], "blocked");
        let reasons = model["admission"]["block_reasons"].as_array().unwrap();
        assert!(reasons
            .iter()
            .any(|r| r == "memory-pressure-or-insufficient-available-ram"));

        hw.available_ram_mib = Some(256);
        let oom_det = plan_governor("Compute 42 * 13", &hw, "balanced", 512, false, None).unwrap();
        assert_eq!(oom_det["admission"]["status"], "blocked");
    }

    #[test]
    fn governor_run_executes_loopback_ollama_when_shield_allows_and_blocks_unsafe() {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            if let Ok((mut s, _)) = listener.accept() {
                let mut buf = [0u8; 4096];
                let _ = s.read(&mut buf);
                let body = serde_json::json!({
                    "message": {"role": "assistant", "content": "KV cache stores attention keys/values."},
                    "done": true,
                    "prompt_eval_count": 12,
                    "eval_count": 8,
                    "total_duration": 500000u64
                })
                .to_string();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = s.write_all(resp.as_bytes());
                let _ = s.flush();
            }
        });

        let dir = std::env::temp_dir().join(format!(
            "orchestra-gov-ollama-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        fs::create_dir_all(&dir).unwrap();
        let audit_path = dir.join("audit.jsonl");

        let hw = sim("legion-32");
        let url = format!("http://127.0.0.1:{}", addr.port());
        let out = run_governor_with_ollama(
            &GovernorRunConfig {
                task: "Explain KV cache quantization briefly",
                hw: &hw,
                profile: "balanced",
                base_output_tokens: 256,
                supports_reasoning_budget: false,
                loaded_model: Some("qwen2.5:0.5b"),
                simulated_hardware: true,
                vex_db: None,
                verifier: None,
                opencode: None,
            },
            Some(&OllamaBackend {
                base_url: &url,
                model: "qwen2.5:0.5b",
                num_ctx: Some(2048),
                num_predict: Some(128),
                timeout_ms: 2000,
                policy: None,
                audit_path: Some(&audit_path),
                actor: "governor-test",
            }),
        )
        .unwrap();
        let _ = handle.join();

        assert_eq!(out["status"], "completed");
        assert_eq!(out["executed"], true);
        assert_eq!(out["backend"]["adapter"], "ollama");
        assert_eq!(out["backend"]["loopback"], true);
        assert_eq!(out["backend"]["eval_count"], 8);
        assert_eq!(out["verification"]["verified"], false);
        assert_eq!(out["shield_decision"]["effect"], "allow");
        assert!(audit_path.is_file());

        // Non-loopback URL must fail closed before network/policy bypass.
        let non_loop = run_governor_with_ollama(
            &GovernorRunConfig {
                task: "Explain KV cache quantization briefly",
                hw: &hw,
                profile: "balanced",
                base_output_tokens: 256,
                supports_reasoning_budget: false,
                loaded_model: Some("qwen2.5:0.5b"),
                simulated_hardware: true,
                vex_db: None,
                verifier: None,
                opencode: None,
            },
            Some(&OllamaBackend {
                base_url: "https://api.openai.com",
                model: "qwen2.5:0.5b",
                num_ctx: None,
                num_predict: None,
                timeout_ms: 2000,
                policy: None,
                audit_path: None,
                actor: "governor-test",
            }),
        );
        assert!(non_loop.is_err());

        // Shield deny policy must block loopback Ollama execution.
        let deny_pol = shield::Policy {
            version: 1,
            default_effect: shield::Effect::Deny,
            rules: vec![shield::Rule {
                id: "deny-net".into(),
                action: "net.request".into(),
                resource: "*".into(),
                effect: shield::Effect::Deny,
                reason: Some("blocked by test".into()),
            }],
        };
        let denied = run_governor_with_ollama(
            &GovernorRunConfig {
                task: "Explain KV cache quantization briefly",
                hw: &hw,
                profile: "balanced",
                base_output_tokens: 256,
                supports_reasoning_budget: false,
                loaded_model: Some("qwen2.5:0.5b"),
                simulated_hardware: true,
                vex_db: None,
                verifier: None,
                opencode: None,
            },
            Some(&OllamaBackend {
                base_url: "http://127.0.0.1:11434",
                model: "qwen2.5:0.5b",
                num_ctx: None,
                num_predict: None,
                timeout_ms: 2000,
                policy: Some(&deny_pol),
                audit_path: None,
                actor: "governor-test",
            }),
        )
        .unwrap();
        assert_eq!(denied["status"], "shield_denied");
        assert_eq!(denied["executed"], false);

        // Deterministic zero-LLM fast path must NOT touch Ollama even when configured.
        let det = run_governor_with_ollama(
            &GovernorRunConfig {
                task: "Compute 42 * 13",
                hw: &hw,
                profile: "balanced",
                base_output_tokens: 256,
                supports_reasoning_budget: false,
                loaded_model: None,
                simulated_hardware: true,
                vex_db: None,
                verifier: None,
                opencode: None,
            },
            Some(&OllamaBackend {
                base_url: "http://127.0.0.1:1",
                model: "qwen2.5:0.5b",
                num_ctx: None,
                num_predict: None,
                timeout_ms: 500,
                policy: None,
                audit_path: None,
                actor: "governor-test",
            }),
        )
        .unwrap();
        assert_eq!(det["status"], "completed");
        assert_eq!(det["answer"], "546");
        assert_eq!(det["verification"]["verified"], true);

        let _ = fs::remove_dir_all(&dir);
    }
}
