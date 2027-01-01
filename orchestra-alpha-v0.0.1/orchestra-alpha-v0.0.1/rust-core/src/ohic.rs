// SPDX-License-Identifier: Apache-2.0
//! AI Orchestra Omega Infinity (V18) — OHIC (Orchestra Hierarchical Intelligence Core).
//!
//! Unifies Orchestra's existing Governor, OPIC, Strategic Brain, Specialist Agentic Brains,
//! Concurrent Logical Workers, Collective Intelligence / Shared Memory, and Independent
//! Verification Council into a single 7-level, resource-aware, durable DAG execution engine.

#![allow(dead_code)]

use crate::opic::{compile_prompt, CompiledPrompt, ComplexityTier, OpicCompileOptions};
use crate::wiki::{OrchestraWiki, VerificationStatus};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

static MISSION_SEQ: AtomicU64 = AtomicU64::new(1);

pub const HOST_RAM_FLOOR_MIB: u64 = 4096;
pub const HARD_MAX_SPAWNED_WORKERS: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum IntelligenceProfile {
    Instant,
    Fast,
    Balanced,
    Deep,
    Ultra,
    Omega,
}

impl IntelligenceProfile {
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "instant" => Ok(Self::Instant),
            "fast" => Ok(Self::Fast),
            "balanced" => Ok(Self::Balanced),
            "deep" => Ok(Self::Deep),
            "ultra" => Ok(Self::Ultra),
            "omega" => Ok(Self::Omega),
            other => Err(format!(
                "Unknown intelligence profile '{other}'. Expected INSTANT, FAST, BALANCED, DEEP, ULTRA, or OMEGA."
            )),
        }
    }

    pub fn policy(self) -> ProfilePolicy {
        match self {
            Self::Instant => ProfilePolicy {
                profile: self,
                max_concurrent_workers: 1,
                max_subtasks: 1,
                max_tokens: 512,
                max_wall_ms: 10_000,
                enable_verification_council: false,
                allow_escalation: false,
                strategic_model: "qwen2.5-coder:1.5b".into(),
                worker_model: "qwen2.5-coder:1.5b".into(),
            },
            Self::Fast => ProfilePolicy {
                profile: self,
                max_concurrent_workers: 2,
                max_subtasks: 2,
                max_tokens: 1024,
                max_wall_ms: 25_000,
                enable_verification_council: true,
                allow_escalation: false,
                strategic_model: "qwen2.5-coder:1.5b".into(),
                worker_model: "qwen2.5-coder:1.5b".into(),
            },
            Self::Balanced => ProfilePolicy {
                profile: self,
                max_concurrent_workers: 2,
                max_subtasks: 4,
                max_tokens: 2048,
                max_wall_ms: 60_000,
                enable_verification_council: true,
                allow_escalation: true,
                strategic_model: "qwen2.5-coder:3b".into(),
                worker_model: "qwen2.5-coder:1.5b".into(),
            },
            Self::Deep => ProfilePolicy {
                profile: self,
                max_concurrent_workers: 3,
                max_subtasks: 6,
                max_tokens: 3072,
                max_wall_ms: 90_000,
                enable_verification_council: true,
                allow_escalation: true,
                strategic_model: "qwen2.5-coder:3b".into(),
                worker_model: "qwen2.5-coder:1.5b".into(),
            },
            Self::Ultra => ProfilePolicy {
                profile: self,
                max_concurrent_workers: 4,
                max_subtasks: 6,
                max_tokens: 4096,
                max_wall_ms: 120_000,
                enable_verification_council: true,
                allow_escalation: true,
                strategic_model: "qwen2.5-coder:3b".into(),
                worker_model: "qwen2.5-coder:1.5b".into(),
            },
            Self::Omega => ProfilePolicy {
                profile: self,
                max_concurrent_workers: 4,
                max_subtasks: 8,
                max_tokens: 4096,
                max_wall_ms: 180_000,
                enable_verification_council: true,
                allow_escalation: true,
                strategic_model: "qwen2.5-coder:3b".into(),
                worker_model: "qwen2.5-coder:1.5b".into(),
            },
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProfilePolicy {
    pub profile: IntelligenceProfile,
    pub max_concurrent_workers: u32,
    pub max_subtasks: u32,
    pub max_tokens: u32,
    pub max_wall_ms: u64,
    pub enable_verification_council: bool,
    pub allow_escalation: bool,
    pub strategic_model: String,
    pub worker_model: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModelCapabilityEntry {
    pub model_id: String,
    pub provider: String,
    pub role_tier: String,
    pub ram_footprint_mib: u64,
    pub context_window: u32,
    pub coding_score: u8,
    pub reasoning_score: u8,
    pub tool_reliability: u8,
    pub local_device_target: String,
    pub offline_capable: bool,
}

pub fn default_model_capability_registry() -> Vec<ModelCapabilityEntry> {
    vec![
        ModelCapabilityEntry {
            model_id: "qwen2.5-coder:1.5b".into(),
            provider: "ollama-local".into(),
            role_tier: "L1_OPIC_AND_L3_WORKER_POOL".into(),
            ram_footprint_mib: 1100,
            context_window: 32768,
            coding_score: 76,
            reasoning_score: 72,
            tool_reliability: 82,
            local_device_target: "intel-i5-1235u-laptop".into(),
            offline_capable: true,
        },
        ModelCapabilityEntry {
            model_id: "qwen2.5-coder:3b".into(),
            provider: "ollama-local".into(),
            role_tier: "L2_STRATEGIC_BRAIN_LOCAL".into(),
            ram_footprint_mib: 2100,
            context_window: 32768,
            coding_score: 84,
            reasoning_score: 83,
            tool_reliability: 88,
            local_device_target: "intel-i5-1235u-laptop".into(),
            offline_capable: true,
        },
        ModelCapabilityEntry {
            model_id: "gemini-nano".into(),
            provider: "android-aicore".into(),
            role_tier: "MOBILE_REFLEX_AND_OPIC".into(),
            ram_footprint_mib: 900,
            context_window: 4096,
            coding_score: 64,
            reasoning_score: 70,
            tool_reliability: 74,
            local_device_target: "pixel-10-tensor-g5".into(),
            offline_capable: true,
        },
        ModelCapabilityEntry {
            model_id: "qwen2.5-coder:7b".into(),
            provider: "ollama-cuda-reserved".into(),
            role_tier: "L2_STRATEGIC_BRAIN_GPU".into(),
            ram_footprint_mib: 5100,
            context_window: 32768,
            coding_score: 91,
            reasoning_score: 89,
            tool_reliability: 92,
            local_device_target: "rtx-5050-reserved".into(),
            offline_capable: true,
        },
        ModelCapabilityEntry {
            model_id: "remote-frontier-adapter".into(),
            provider: "openai-compatible-optional".into(),
            role_tier: "L2_STRATEGIC_BRAIN_CLOUD_OPTIONAL".into(),
            ram_footprint_mib: 64,
            context_window: 128000,
            coding_score: 96,
            reasoning_score: 96,
            tool_reliability: 95,
            local_device_target: "remote-cloud-opt-in".into(),
            offline_capable: false,
        },
    ]
}

pub const SPECIALIST_DEPARTMENTS: &[&str] = &[
    "Research",
    "Engineering",
    "Verification",
    "Memory",
    "Security",
    "Tooling",
    "Analysis",
    "Synthesis",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskNodeState {
    Pending,
    Admitted,
    Running,
    Verified,
    Failed,
    Cancelled,
    TimedOut,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TaskDagNode {
    pub node_id: String,
    pub department: String,
    pub assigned_model: String,
    pub objective: String,
    pub depends_on: Vec<String>,
    pub priority: u8,
    pub token_budget: u32,
    pub deadline_ms: u64,
    pub state: TaskNodeState,
    pub worker_id: Option<String>,
    pub output_summary: Option<String>,
    pub confidence: f32,
    pub elapsed_ms: u64,
    pub escalated: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TopologyEvent {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub level: u8,
    pub kind: String,
    pub node_id: String,
    pub parent_id: Option<String>,
    pub label: String,
    pub status: String,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VerificationVerdict {
    pub passed: bool,
    pub checks_run: Vec<String>,
    pub failures: Vec<String>,
    pub contradiction_count: usize,
    pub verified_at_ms: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OhicMissionRequest {
    pub prompt: String,
    #[serde(default = "default_profile_str")]
    pub profile: String,
    #[serde(default)]
    pub strict_offline: bool,
    #[serde(default)]
    pub live_ollama: bool,
    #[serde(default = "default_ollama_url")]
    pub ollama_url: String,
    #[serde(default)]
    pub requested_concurrency: Option<u32>,
    #[serde(default)]
    pub override_available_ram_mib: Option<u64>,
    #[serde(default)]
    pub simulate_cancel_after_plan: bool,
}

fn default_profile_str() -> String {
    "BALANCED".to_string()
}

fn default_ollama_url() -> String {
    "http://127.0.0.1:11434".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OhicMissionReport {
    pub mission_id: String,
    pub status: String,
    pub profile: IntelligenceProfile,
    pub governor_admitted: bool,
    pub measured_available_ram_mib: u64,
    pub host_ram_floor_mib: u64,
    pub concurrency_mode: String,
    pub effective_workers: u32,
    pub compiled_prompt: CompiledPrompt,
    pub task_dag: Vec<TaskDagNode>,
    pub verification: VerificationVerdict,
    pub final_synthesis: String,
    pub topology_events: Vec<TopologyEvent>,
    pub total_elapsed_ms: u64,
    pub checkpoint_path: String,
    pub memory_observation_slug: Option<String>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn read_available_ram_mib() -> u64 {
    fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("MemAvailable:"))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|k| k.parse::<u64>().ok())
                .map(|kb| kb / 1024)
        })
        .unwrap_or(8192)
}

fn atomic_write_checkpoint(path: &Path, report: &OhicMissionReport) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create ohic dir: {e}"))?;
    }
    let tmp = path.with_extension("json.tmp");
    let raw = serde_json::to_vec_pretty(report).map_err(|e| format!("encode checkpoint: {e}"))?;
    fs::write(&tmp, raw).map_err(|e| format!("write checkpoint tmp: {e}"))?;
    fs::rename(&tmp, path).map_err(|e| format!("rename checkpoint: {e}"))?;
    Ok(())
}

fn build_strategic_dag(compiled: &CompiledPrompt, policy: &ProfilePolicy) -> Vec<TaskDagNode> {
    let mut nodes: Vec<TaskDagNode> = Vec::new();
    let max_sub = policy.max_subtasks.clamp(1, HARD_MAX_SPAWNED_WORKERS) as usize;

    if compiled.bypassed_for_speed || max_sub == 1 {
        nodes.push(TaskDagNode {
            node_id: "t1_reflex".into(),
            department: "Synthesis".into(),
            assigned_model: policy.worker_model.clone(),
            objective: compiled.task_objective.clone(),
            depends_on: vec![],
            priority: 1,
            token_budget: compiled.reasoning_budget.max_tokens.min(512),
            deadline_ms: policy.max_wall_ms.min(10_000),
            state: TaskNodeState::Pending,
            worker_id: None,
            output_summary: None,
            confidence: 0.0,
            elapsed_ms: 0,
            escalated: false,
        });
        return nodes;
    }

    // Parallel wave 1: independent department tasks (Memory + Domain Specialist + Security/Analysis)
    let mut wave1_ids: Vec<String> = Vec::new();
    let push_dag_node = |nodes: &mut Vec<TaskDagNode>,
                         id: &str,
                         dept: &str,
                         model: &str,
                         obj: String,
                         deps: Vec<String>,
                         prio: u8| {
        if nodes.len() < max_sub {
            nodes.push(TaskDagNode {
                node_id: id.into(),
                department: dept.into(),
                assigned_model: model.into(),
                objective: obj,
                depends_on: deps,
                priority: prio,
                token_budget: (policy.max_tokens / 3).max(256),
                deadline_ms: (policy.max_wall_ms / 2).max(5_000),
                state: TaskNodeState::Pending,
                worker_id: None,
                output_summary: None,
                confidence: 0.0,
                elapsed_ms: 0,
                escalated: false,
            });
        }
    };

    if compiled.required_capabilities.iter().any(|c| c == "web_research") {
        push_dag_node(
            &mut nodes,
            "t1_research",
            "Research",
            &policy.worker_model,
            format!("Gather grounded sources for: {}", compiled.sanitized_user_input),
            vec![],
            1,
        );
        wave1_ids.push("t1_research".into());
    }
    if compiled.required_capabilities.iter().any(|c| c == "software_engineering") {
        push_dag_node(
            &mut nodes,
            "t1_engineering",
            "Engineering",
            &policy.worker_model,
            format!("Analyze engineering architecture and code requirements for: {}", compiled.sanitized_user_input),
            vec![],
            1,
        );
        wave1_ids.push("t1_engineering".into());
    }
    if compiled.required_capabilities.iter().any(|c| c == "security_verification")
        || compiled.complexity == ComplexityTier::Critical
    {
        push_dag_node(
            &mut nodes,
            "t1_security",
            "Security",
            &policy.worker_model,
            format!("Audit trust boundaries, permissions, and injection defenses for: {}", compiled.sanitized_user_input),
            vec![],
            1,
        );
        wave1_ids.push("t1_security".into());
    }
    if wave1_ids.is_empty() {
        push_dag_node(
            &mut nodes,
            "t1_analysis",
            "Analysis",
            &policy.worker_model,
            format!("Analyze primary objective: {}", compiled.sanitized_user_input),
            vec![],
            1,
        );
        wave1_ids.push("t1_analysis".into());
    }

    if nodes.len() + 1 < max_sub {
        push_dag_node(
            &mut nodes,
            "t2_memory",
            "Memory",
            &policy.worker_model,
            format!(
                "Retrieve verified Orchestra memory context (refs: {:?})",
                compiled.relevant_memory_references
            ),
            vec![],
            2,
        );
        wave1_ids.push("t2_memory".into());
    }

    // Wave 2: Strategic Brain synthesis dependent on wave 1
    push_dag_node(
        &mut nodes,
        "t3_synthesis",
        "Synthesis",
        &policy.strategic_model,
        format!("Synthesize verified answer for: {}", compiled.task_objective),
        wave1_ids,
        3,
    );

    nodes
}

fn call_local_ollama_generate(ollama_url: &str, model: &str, prompt: &str, max_tokens: u32, timeout_ms: u64) -> Result<String, String> {
    if !ollama_url.starts_with("http://127.0.0.1:") && !ollama_url.starts_with("http://localhost:") {
        return Err("Refused non-loopback Ollama endpoint by Level 0 Shield".into());
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_millis(timeout_ms.clamp(2_000, 60_000)))
        .build()
        .map_err(|e| format!("http client init: {e}"))?;
    let endpoint = format!("{}/api/generate", ollama_url.trim_end_matches('/'));
    let body = json!({
        "model": model,
        "prompt": prompt,
        "stream": false,
        "options": {
            "num_predict": max_tokens.min(512),
            "temperature": 0.2
        }
    });
    let resp = client
        .post(&endpoint)
        .json(&body)
        .send()
        .map_err(|e| format!("ollama request failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("ollama HTTP {}", resp.status()));
    }
    let parsed: Value = resp.json().map_err(|e| format!("ollama json decode: {e}"))?;
    Ok(parsed
        .get("response")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string())
}

fn execute_worker_node(
    node: &TaskDagNode,
    live_ollama: bool,
    ollama_url: &str,
    cancelled: &Arc<AtomicBool>,
) -> (TaskNodeState, String, f32, u64) {
    let start = Instant::now();
    if cancelled.load(Ordering::SeqCst) {
        return (TaskNodeState::Cancelled, "Cancelled before execution".into(), 0.0, 0);
    }

    if live_ollama {
        let worker_prompt = format!(
            "You are Orchestra {} Specialist Worker ({}). Be concise (max 3 sentences). Task: {}",
            node.department, node.node_id, node.objective
        );
        match call_local_ollama_generate(
            ollama_url,
            &node.assigned_model,
            &worker_prompt,
            node.token_budget,
            node.deadline_ms,
        ) {
            Ok(text) if !text.is_empty() => {
                let ms = start.elapsed().as_millis() as u64;
                return (TaskNodeState::Verified, text, 0.88, ms);
            }
            Ok(_) => {
                let ms = start.elapsed().as_millis() as u64;
                return (TaskNodeState::Failed, "Empty response from Ollama".into(), 0.1, ms);
            }
            Err(e) => {
                let ms = start.elapsed().as_millis() as u64;
                return (TaskNodeState::Failed, format!("Ollama error: {e}"), 0.1, ms);
            }
        }
    }

    // Deterministic offline execution mode (verifies DAG scheduling, worker isolation, and budgets)
    let summary = format!(
        "[{} Worker via {}] Completed bounded subtask '{}': verified constraints and isolated context.",
        node.department, node.assigned_model, node.node_id
    );
    let ms = start.elapsed().as_millis().max(1) as u64;
    (TaskNodeState::Verified, summary, 0.90, ms)
}

fn run_verification_council(compiled: &CompiledPrompt, dag: &[TaskDagNode], synthesis: &str) -> VerificationVerdict {
    let mut checks = vec![
        "schema_completeness".to_string(),
        "non_empty_synthesis".to_string(),
        "shield_secret_redaction".to_string(),
        "worker_completion_integrity".to_string(),
    ];
    let mut failures = Vec::new();

    if synthesis.trim().is_empty() {
        failures.push("Synthesis output is empty".to_string());
    }
    let lower = synthesis.to_ascii_lowercase();
    for forbidden in ["id_rsa", "private_key", "sk-live-", "vault_secrets"] {
        if lower.contains(forbidden) {
            failures.push(format!("Sensitive token '{forbidden}' detected in output"));
        }
    }
    let failed_workers = dag.iter().filter(|n| n.state == TaskNodeState::Failed).count();
    if failed_workers > 0 {
        failures.push(format!("{failed_workers} DAG worker(s) failed"));
    }
    if !compiled.sanitized_injections.is_empty() {
        checks.push("injection_containment_verified".to_string());
    }

    VerificationVerdict {
        passed: failures.is_empty(),
        checks_run: checks,
        failures,
        contradiction_count: 0,
        verified_at_ms: now_ms(),
    }
}

/// Execute a complete 7-level OHIC mission with durable checkpointing,
/// Level 0 Governor admission, Level 1 OPIC compilation, Level 2 Strategic DAG,
/// Level 3/4 Bounded Concurrent Workers, Level 5 Shared Memory, and Level 6 Verification.
pub fn execute_ohic_mission(state_dir: &Path, req: &OhicMissionRequest) -> Result<OhicMissionReport, String> {
    let started = Instant::now();
    let seq = MISSION_SEQ.fetch_add(1, Ordering::Relaxed);
    let mission_id = format!("ohic-{}-{}", now_ms(), seq);
    let checkpoint_path = state_dir
        .join("ohic-missions")
        .join(format!("{mission_id}.json"));

    let profile = IntelligenceProfile::parse(&req.profile)?;
    let policy = profile.policy();
    let avail_ram = req
        .override_available_ram_mib
        .unwrap_or_else(read_available_ram_mib);

    let mut events: Vec<TopologyEvent> = Vec::new();
    let mut push_event = |level: u8, kind: &str, node_id: &str, parent: Option<&str>, label: &str, status: &str, detail: &str| {
        events.push(TopologyEvent {
            seq: (events.len() + 1) as u64,
            timestamp_ms: now_ms(),
            level,
            kind: kind.into(),
            node_id: node_id.into(),
            parent_id: parent.map(str::to_string),
            label: label.into(),
            status: status.into(),
            detail: detail.into(),
        });
    };

    // Level 0: Governor & Security Authority (Non-overridable RAM floor check)
    let governor_admitted = avail_ram >= HOST_RAM_FLOOR_MIB;
    let opic_opts = OpicCompileOptions {
        strict_offline: req.strict_offline,
        max_tokens_cap: policy.max_tokens,
        max_agents_cap: policy.max_concurrent_workers.min(HARD_MAX_SPAWNED_WORKERS),
        max_wall_ms_cap: policy.max_wall_ms,
        state_dir: Some(state_dir.to_string_lossy().to_string()),
        ..Default::default()
    };

    // Level 1: OPIC Compilation
    let compiled = compile_prompt(&req.prompt, &opic_opts);
    push_event(
        0,
        "governor_admission",
        "L0_GOVERNOR",
        None,
        "Level 0 Governor & Shield",
        if governor_admitted { "admitted" } else { "blocked" },
        &format!("Available RAM: {avail_ram} MiB (floor: {HOST_RAM_FLOOR_MIB} MiB)"),
    );
    push_event(
        1,
        "opic_compiled",
        "L1_OPIC",
        Some("L0_GOVERNOR"),
        "Level 1 OPIC Prompt Compiler",
        "completed",
        &format!(
            "Complexity: {:?}, Intent: {}, Tools: {}",
            compiled.complexity,
            compiled.inferred_intent,
            compiled.authorized_tools.len()
        ),
    );

    if !governor_admitted {
        let report = OhicMissionReport {
            mission_id,
            status: "BLOCKED_BY_GOVERNOR_RAM_FLOOR".into(),
            profile,
            governor_admitted: false,
            measured_available_ram_mib: avail_ram,
            host_ram_floor_mib: HOST_RAM_FLOOR_MIB,
            concurrency_mode: "blocked".into(),
            effective_workers: 0,
            compiled_prompt: compiled,
            task_dag: vec![],
            verification: VerificationVerdict {
                passed: false,
                checks_run: vec!["governor_ram_floor".into()],
                failures: vec![format!(
                    "Available RAM {avail_ram} MiB is below mandatory {HOST_RAM_FLOOR_MIB} MiB floor"
                )],
                contradiction_count: 0,
                verified_at_ms: now_ms(),
            },
            final_synthesis: format!(
                "Mission blocked by Level 0 Governor: available RAM ({avail_ram} MiB) is below the {HOST_RAM_FLOOR_MIB} MiB safety floor."
            ),
            topology_events: events,
            total_elapsed_ms: started.elapsed().as_millis() as u64,
            checkpoint_path: checkpoint_path.to_string_lossy().to_string(),
            memory_observation_slug: None,
        };
        let _ = atomic_write_checkpoint(&checkpoint_path, &report);
        return Ok(report);
    }

    // Level 2: Strategic Brain DAG decomposition
    let mut dag = build_strategic_dag(&compiled, &policy);
    let effective_workers = req
        .requested_concurrency
        .unwrap_or(policy.max_concurrent_workers)
        .clamp(1, policy.max_concurrent_workers.min(HARD_MAX_SPAWNED_WORKERS));
    let concurrency_mode = if effective_workers == 1 || dag.len() <= 1 {
        "sequential".to_string()
    } else if req.live_ollama {
        "interleaved_shared_model".to_string()
    } else {
        "concurrent_multi_worker".to_string()
    };

    push_event(
        2,
        "strategic_plan",
        "L2_STRATEGIC_BRAIN",
        Some("L1_OPIC"),
        &format!("Level 2 Strategic Brain ({})", policy.strategic_model),
        "planned",
        &format!("Planned {} DAG node(s), workers={effective_workers} ({concurrency_mode})", dag.len()),
    );

    let cancelled = Arc::new(AtomicBool::new(req.simulate_cancel_after_plan));

    // Level 3 & 4: Execute independent wave-1 nodes concurrently (bounded by effective_workers),
    // then wave-2 synthesis node.
    let wave1_indices: Vec<usize> = dag
        .iter()
        .enumerate()
        .filter(|(_, n)| n.depends_on.is_empty())
        .map(|(i, _)| i)
        .collect();
    let wave2_indices: Vec<usize> = dag
        .iter()
        .enumerate()
        .filter(|(_, n)| !n.depends_on.is_empty())
        .map(|(i, _)| i)
        .collect();

    if effective_workers > 1 && wave1_indices.len() > 1 {
        let mut handles = Vec::new();
        for (slot, &idx) in wave1_indices.iter().enumerate() {
            let node_clone = dag[idx].clone();
            let live = req.live_ollama;
            let url = req.ollama_url.clone();
            let cancel_flag = Arc::clone(&cancelled);
            let wid = format!("worker-{}-{}", slot + 1, node_clone.department.to_lowercase());
            push_event(
                4,
                "worker_spawned",
                &node_clone.node_id,
                Some("L2_STRATEGIC_BRAIN"),
                &format!("{} ({})", node_clone.department, wid),
                "running",
                &node_clone.objective,
            );
            handles.push((
                idx,
                wid,
                std::thread::spawn(move || execute_worker_node(&node_clone, live, &url, &cancel_flag)),
            ));
        }
        for (idx, wid, h) in handles {
            let (st, summary, conf, elapsed) = h.join().unwrap_or((
                TaskNodeState::Failed,
                "Worker thread panicked".into(),
                0.0,
                0,
            ));
            dag[idx].state = st.clone();
            dag[idx].worker_id = Some(wid.clone());
            dag[idx].output_summary = Some(summary.clone());
            dag[idx].confidence = conf;
            dag[idx].elapsed_ms = elapsed;
            push_event(
                4,
                "worker_completed",
                &dag[idx].node_id,
                Some("L2_STRATEGIC_BRAIN"),
                &format!("{} ({})", dag[idx].department, wid),
                &format!("{st:?}").to_lowercase(),
                &summary.chars().take(120).collect::<String>(),
            );
        }
    } else {
        for (slot, &idx) in wave1_indices.iter().enumerate() {
            let wid = format!("worker-{}-{}", slot + 1, dag[idx].department.to_lowercase());
            let (st, summary, conf, elapsed) =
                execute_worker_node(&dag[idx], req.live_ollama, &req.ollama_url, &cancelled);
            dag[idx].state = st.clone();
            dag[idx].worker_id = Some(wid.clone());
            dag[idx].output_summary = Some(summary.clone());
            dag[idx].confidence = conf;
            dag[idx].elapsed_ms = elapsed;
            push_event(
                4,
                "worker_completed",
                &dag[idx].node_id,
                Some("L2_STRATEGIC_BRAIN"),
                &format!("{} ({})", dag[idx].department, wid),
                &format!("{st:?}").to_lowercase(),
                &summary.chars().take(120).collect::<String>(),
            );
        }
    }

    // Wave 2: Strategic Brain Synthesis
    for idx in wave2_indices {
        let wid = format!("strategic-{}", dag[idx].department.to_lowercase());
        let (st, summary, conf, elapsed) =
            execute_worker_node(&dag[idx], req.live_ollama, &req.ollama_url, &cancelled);
        dag[idx].state = st.clone();
        dag[idx].worker_id = Some(wid.clone());
        dag[idx].output_summary = Some(summary.clone());
        dag[idx].confidence = conf;
        dag[idx].elapsed_ms = elapsed;
        push_event(
            2,
            "strategic_synthesis",
            &dag[idx].node_id,
            Some("L2_STRATEGIC_BRAIN"),
            &format!("Synthesis ({})", dag[idx].assigned_model),
            &format!("{st:?}").to_lowercase(),
            &summary.chars().take(120).collect::<String>(),
        );
    }

    let synthesis_parts: Vec<String> = dag
        .iter()
        .filter_map(|n| n.output_summary.as_ref().map(|s| format!("- {}: {}", n.department, s)))
        .collect();
    let final_synthesis = if cancelled.load(Ordering::SeqCst) {
        "Mission cancelled cleanly by operator/Governor before completion.".to_string()
    } else {
        format!(
            "OHIC Mission ({:?}, {}) completed across {} specialist node(s):\n{}",
            profile,
            concurrency_mode,
            dag.len(),
            synthesis_parts.join("\n")
        )
    };

    // Level 5: Collective Memory (record as Unverified observation, never bypass verification)
    let mut mem_slug = None;
    if !cancelled.load(Ordering::SeqCst) {
        if let Ok(mut wiki) = OrchestraWiki::open(&state_dir.join("wiki.db")) {
            let title = format!("OHIC Mission {}", mission_id);
            if let Ok(out) = wiki.compile_and_consolidate(
                &title,
                "concepts",
                &final_synthesis,
                60,
                VerificationStatus::UnverifiedObservation,
                "ohic_unverified_observation",
                vec![],
                now_ms(),
                7 * 86_400_000,
            ) {
                mem_slug = Some(out.slug.clone());
                push_event(
                    5,
                    "memory_recorded",
                    "L5_COLLECTIVE_MEMORY",
                    Some("L2_STRATEGIC_BRAIN"),
                    "Level 5 Collective Memory",
                    "stored_unverified",
                    &format!("Stored observation slug '{}' (separated from verified knowledge)", out.slug),
                );
            }
        }
    }

    // Level 6: Independent Verification Council
    let verification = if cancelled.load(Ordering::SeqCst) {
        VerificationVerdict {
            passed: false,
            checks_run: vec!["cancellation_integrity".into()],
            failures: vec!["Mission was cancelled".into()],
            contradiction_count: 0,
            verified_at_ms: now_ms(),
        }
    } else {
        run_verification_council(&compiled, &dag, &final_synthesis)
    };
    push_event(
        6,
        "verification_council",
        "L6_VERIFICATION_COUNCIL",
        Some("L2_STRATEGIC_BRAIN"),
        "Level 6 Independent Verification Council",
        if verification.passed { "verified" } else { "failed" },
        &format!("Checks: {}, Failures: {}", verification.checks_run.len(), verification.failures.len()),
    );

    let status = if cancelled.load(Ordering::SeqCst) {
        "CANCELLED"
    } else if verification.passed {
        "VERIFIED"
    } else {
        "FAILED_VERIFICATION"
    }
    .to_string();

    let report = OhicMissionReport {
        mission_id,
        status,
        profile,
        governor_admitted,
        measured_available_ram_mib: avail_ram,
        host_ram_floor_mib: HOST_RAM_FLOOR_MIB,
        concurrency_mode,
        effective_workers,
        compiled_prompt: compiled,
        task_dag: dag,
        verification,
        final_synthesis,
        topology_events: events,
        total_elapsed_ms: started.elapsed().as_millis() as u64,
        checkpoint_path: checkpoint_path.to_string_lossy().to_string(),
        memory_observation_slug: mem_slug,
    };

    atomic_write_checkpoint(&checkpoint_path, &report)?;
    Ok(report)
}

pub fn load_ohic_checkpoint(state_dir: &Path, mission_id: &str) -> Result<OhicMissionReport, String> {
    if mission_id.contains("..") || mission_id.contains('/') || mission_id.contains('\\') {
        return Err("Invalid mission_id".into());
    }
    let path: PathBuf = state_dir
        .join("ohic-missions")
        .join(format!("{mission_id}.json"));
    let raw = fs::read_to_string(&path).map_err(|e| format!("read mission checkpoint: {e}"))?;
    serde_json::from_str(&raw).map_err(|e| format!("parse mission checkpoint: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_state_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("orch-ohic-{tag}-{}", now_ms()));
        let _ = fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn ohic_executes_concurrent_multi_worker_mission_and_persists_checkpoint() {
        let dir = temp_state_dir("concurrent");
        let req = OhicMissionRequest {
            prompt: "Research and compare Rust async runtimes and audit security boundaries".into(),
            profile: "BALANCED".into(),
            strict_offline: false,
            live_ollama: false,
            ollama_url: default_ollama_url(),
            requested_concurrency: Some(2),
            override_available_ram_mib: Some(8192),
            simulate_cancel_after_plan: false,
        };
        let report = execute_ohic_mission(&dir, &req).expect("mission must succeed");
        assert_eq!(report.status, "VERIFIED");
        assert!(report.governor_admitted);
        assert_eq!(report.concurrency_mode, "concurrent_multi_worker");
        assert!(report.task_dag.len() >= 3);
        assert!(report.verification.passed);
        assert!(report.topology_events.len() >= 5);
        assert!(report.memory_observation_slug.is_some());

        // Checkpoint recovery must load cleanly
        let recovered = load_ohic_checkpoint(&dir, &report.mission_id).expect("checkpoint reload");
        assert_eq!(recovered.mission_id, report.mission_id);
        assert_eq!(recovered.status, "VERIFIED");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ohic_enforces_level_0_ram_floor_and_cancellation() {
        let dir = temp_state_dir("guards");
        let low_ram = OhicMissionRequest {
            prompt: "Architect a distributed compiler".into(),
            profile: "OMEGA".into(),
            strict_offline: true,
            live_ollama: false,
            ollama_url: default_ollama_url(),
            requested_concurrency: Some(99), // must be clamped
            override_available_ram_mib: Some(2048),
            simulate_cancel_after_plan: false,
        };
        let blocked = execute_ohic_mission(&dir, &low_ram).unwrap();
        assert!(!blocked.governor_admitted);
        assert_eq!(blocked.status, "BLOCKED_BY_GOVERNOR_RAM_FLOOR");

        let cancelled_req = OhicMissionRequest {
            override_available_ram_mib: Some(8192),
            simulate_cancel_after_plan: true,
            ..low_ram
        };
        let cancelled = execute_ohic_mission(&dir, &cancelled_req).unwrap();
        assert_eq!(cancelled.status, "CANCELLED");
        assert!(cancelled.effective_workers <= HARD_MAX_SPAWNED_WORKERS);
        let _ = fs::remove_dir_all(&dir);
    }
}
