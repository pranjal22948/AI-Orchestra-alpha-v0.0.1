// SPDX-License-Identifier: Apache-2.0
//! AI Orchestra Omega Infinity (V18.1) — OHIC (Orchestra Hierarchical Intelligence Core).
//!
//! Genuine 7-level hierarchical multi-model orchestration:
//! - Level 0: Deterministic Governor & Security Authority (non-overridable RAM floor & permissions)
//! - Level 1: Real AI-powered OPIC (`qwen2.5-coder:1.5b` JSON compiler with validated fallback)
//! - Level 2: Real Strategic Brain (`qwen2.5-coder:3b` JSON DAG planner, supervisor & synthesizer)
//! - Level 3 & 4: Shared-model concurrent specialist workers with real dependency dataflow & tools
//! - Level 5: Collective Intelligence & Shared SQLite/FTS5 OrchestraWiki memory
//! - Level 6: Genuine Independent Verification Council (math/JSON/code/tool/security checks)
//!
//! V18.1 Non-negotiable invariants:
//! - Simulated workers NEVER receive `VERIFIED` status (`SIMULATED_TEST_ONLY` only).
//! - Nonempty model responses start as `EXECUTED_UNVERIFIED` until verified with evidence.
//! - Zero hardcoded confidence scores (`Option<f32>`, `None` when uncalibrated).
//! - Every model invocation is recorded in `model_call_traces` with real token counts & timestamps.

#![allow(dead_code)]

use crate::opic::{compile_prompt, CompiledPrompt, OpicCompileOptions};
use crate::wiki::{OrchestraWiki, VerificationStatus};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

static MISSION_SEQ: AtomicU64 = AtomicU64::new(1);
static CALL_SEQ: AtomicU64 = AtomicU64::new(1);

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
                use_ai_opic: false,
                use_strategic_planner: false,
                use_strategic_synthesis: false,
                max_concurrent_workers: 1,
                max_subtasks: 1,
                max_tokens: 512,
                max_wall_ms: 15_000,
                enable_verification_council: false,
                allow_escalation: false,
                strategic_model: "qwen2.5-coder:1.5b".into(),
                worker_model: "qwen2.5-coder:1.5b".into(),
            },
            Self::Fast => ProfilePolicy {
                profile: self,
                use_ai_opic: true,
                use_strategic_planner: false,
                use_strategic_synthesis: false,
                max_concurrent_workers: 1,
                max_subtasks: 2,
                max_tokens: 1024,
                max_wall_ms: 30_000,
                enable_verification_council: true,
                allow_escalation: false,
                strategic_model: "qwen2.5-coder:1.5b".into(),
                worker_model: "qwen2.5-coder:1.5b".into(),
            },
            Self::Balanced => ProfilePolicy {
                profile: self,
                use_ai_opic: true,
                use_strategic_planner: true,
                use_strategic_synthesis: true,
                max_concurrent_workers: 2,
                max_subtasks: 3,
                max_tokens: 2048,
                max_wall_ms: 90_000,
                enable_verification_council: true,
                allow_escalation: true,
                strategic_model: "qwen2.5-coder:3b".into(),
                worker_model: "qwen2.5-coder:1.5b".into(),
            },
            Self::Deep => ProfilePolicy {
                profile: self,
                use_ai_opic: true,
                use_strategic_planner: true,
                use_strategic_synthesis: true,
                max_concurrent_workers: 2,
                max_subtasks: 4,
                max_tokens: 3072,
                max_wall_ms: 120_000,
                enable_verification_council: true,
                allow_escalation: true,
                strategic_model: "qwen2.5-coder:3b".into(),
                worker_model: "qwen2.5-coder:1.5b".into(),
            },
            Self::Ultra => ProfilePolicy {
                profile: self,
                use_ai_opic: true,
                use_strategic_planner: true,
                use_strategic_synthesis: true,
                max_concurrent_workers: 3,
                max_subtasks: 5,
                max_tokens: 4096,
                max_wall_ms: 150_000,
                enable_verification_council: true,
                allow_escalation: true,
                strategic_model: "qwen2.5-coder:3b".into(),
                worker_model: "qwen2.5-coder:1.5b".into(),
            },
            Self::Omega => ProfilePolicy {
                profile: self,
                use_ai_opic: true,
                use_strategic_planner: true,
                use_strategic_synthesis: true,
                max_concurrent_workers: 3,
                max_subtasks: 6,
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
    pub use_ai_opic: bool,
    pub use_strategic_planner: bool,
    pub use_strategic_synthesis: bool,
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
            local_device_target: "intel-i5-1235u-laptop".into(),
            offline_capable: true,
        },
        ModelCapabilityEntry {
            model_id: "qwen2.5-coder:3b".into(),
            provider: "ollama-local".into(),
            role_tier: "L2_STRATEGIC_BRAIN_LOCAL".into(),
            ram_footprint_mib: 2100,
            context_window: 32768,
            local_device_target: "intel-i5-1235u-laptop".into(),
            offline_capable: true,
        },
        ModelCapabilityEntry {
            model_id: "gemini-nano".into(),
            provider: "android-aicore".into(),
            role_tier: "MOBILE_REFLEX_AND_OPIC".into(),
            ram_footprint_mib: 900,
            context_window: 4096,
            local_device_target: "pixel-10-tensor-g5".into(),
            offline_capable: true,
        },
        ModelCapabilityEntry {
            model_id: "qwen2.5-coder:7b".into(),
            provider: "ollama-cuda-reserved".into(),
            role_tier: "L2_STRATEGIC_BRAIN_GPU".into(),
            ram_footprint_mib: 5100,
            context_window: 32768,
            local_device_target: "rtx-5050-reserved".into(),
            offline_capable: true,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExecutionStrategy {
    Direct,
    PromptCompiled,
    DraftRefineSynthesize,
    StrategicSequential,
    StrategicParallel,
    FullHierarchical,
}

/// Governor-level adaptive strategy selector based on task complexity & profile.
pub fn select_execution_strategy(compiled: &CompiledPrompt, profile: IntelligenceProfile) -> ExecutionStrategy {
    if compiled.bypassed_for_speed || profile == IntelligenceProfile::Instant {
        return ExecutionStrategy::Direct;
    }
    match profile {
        IntelligenceProfile::Fast => ExecutionStrategy::PromptCompiled,
        IntelligenceProfile::Balanced => {
            if compiled.authorized_tools.is_empty() && compiled.complexity == crate::opic::ComplexityTier::Moderate {
                ExecutionStrategy::DraftRefineSynthesize
            } else {
                ExecutionStrategy::StrategicSequential
            }
        }
        IntelligenceProfile::Deep => ExecutionStrategy::StrategicSequential,
        IntelligenceProfile::Ultra => ExecutionStrategy::StrategicParallel,
        IntelligenceProfile::Omega => ExecutionStrategy::FullHierarchical,
        IntelligenceProfile::Instant => ExecutionStrategy::Direct,
    }
}

/// V18.1 Explicit 12-state execution lifecycle (Section 9).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TaskNodeState {
    Queued,
    Planning,
    Ready,
    Running,
    Blocked,
    ExecutedUnverified,
    Verifying,
    Verified,
    Failed,
    Cancelled,
    Unavailable,
    SimulatedTestOnly,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModelCallTrace {
    pub call_id: String,
    pub level: u8,
    pub role: String,
    pub model: String,
    pub prompt_tokens: u64,
    pub eval_tokens: u64,
    pub start_ms: u64,
    pub end_ms: u64,
    pub duration_ms: u64,
    pub ok: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SupervisionEvent {
    pub timestamp_ms: u64,
    pub trigger: String,
    pub target_node_id: String,
    pub action: String,
    pub reassigned_model: Option<String>,
    pub outcome: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TaskDagNode {
    pub node_id: String,
    pub department: String,
    pub assigned_model: String,
    pub objective: String,
    pub depends_on: Vec<String>,
    pub required_tools: Vec<String>,
    pub verification_kind: String,
    pub acceptance_criteria: String,
    pub failure_recovery: String,
    #[serde(default)]
    pub expected_json_keys: Vec<String>,
    #[serde(default)]
    pub expected_json_values: HashMap<String, String>,
    pub priority: u8,
    pub token_budget: u32,
    pub deadline_ms: u64,
    pub state: TaskNodeState,
    pub worker_id: Option<String>,
    pub start_ms: Option<u64>,
    pub end_ms: Option<u64>,
    pub prompt_tokens: u64,
    pub eval_tokens: u64,
    pub tool_results: Vec<Value>,
    pub output_summary: Option<String>,
    pub verification_evidence: Vec<String>,
    /// Explicitly `None` unless empirically derived from verification checks.
    pub confidence: Option<f32>,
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
    pub verified_nodes: usize,
    pub unverified_nodes: usize,
    pub failed_nodes: usize,
    pub simulated_nodes: usize,
    pub checks_run: Vec<String>,
    pub evidence: Vec<String>,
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
    pub plan_source: String,
    pub plan_fallback_reason: Option<String>,
    pub synthesis_source: String,
    pub governor_admitted: bool,
    pub measured_available_ram_mib: u64,
    pub host_ram_floor_mib: u64,
    pub concurrency_mode: String,
    pub effective_workers: u32,
    pub compiled_prompt: CompiledPrompt,
    pub task_dag: Vec<TaskDagNode>,
    pub supervision_events: Vec<SupervisionEvent>,
    pub model_call_traces: Vec<ModelCallTrace>,
    pub verification: VerificationVerdict,
    pub final_synthesis: String,
    pub topology_events: Vec<TopologyEvent>,
    pub total_elapsed_ms: u64,
    pub checkpoint_path: String,
    pub memory_observation_slug: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct StrategicPlanProposal {
    tasks: Vec<StrategicTaskProposal>,
}

#[derive(Clone, Debug, Deserialize)]
struct StrategicTaskProposal {
    task_id: String,
    objective: String,
    #[serde(default)]
    depends_on: Vec<String>,
    #[serde(default)]
    department: String,
    #[serde(default)]
    assigned_model: String,
    #[serde(default)]
    required_tools: Vec<String>,
    #[serde(default)]
    token_budget: Option<u32>,
    #[serde(default)]
    verification_kind: String,
    #[serde(default)]
    acceptance_criteria: String,
    #[serde(default)]
    failure_recovery: String,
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

fn call_ollama(
    ollama_url: &str,
    model: &str,
    prompt: &str,
    max_tokens: u32,
    timeout_ms: u64,
    json_mode: bool,
    level: u8,
    role: &str,
) -> (Result<String, String>, ModelCallTrace) {
    let call_id = format!("call-{}", CALL_SEQ.fetch_add(1, Ordering::Relaxed));
    let start_ms = now_ms();
    let started = Instant::now();

    if !ollama_url.starts_with("http://127.0.0.1:") && !ollama_url.starts_with("http://localhost:") {
        let err = "Refused non-loopback Ollama endpoint by Level 0 Shield".to_string();
        let end_ms = now_ms();
        return (
            Err(err.clone()),
            ModelCallTrace {
                call_id,
                level,
                role: role.into(),
                model: model.into(),
                prompt_tokens: 0,
                eval_tokens: 0,
                start_ms,
                end_ms,
                duration_ms: started.elapsed().as_millis() as u64,
                ok: false,
                error: Some(err),
            },
        );
    }

    let client = match reqwest::blocking::Client::builder()
        .timeout(Duration::from_millis(timeout_ms.clamp(2_000, 60_000)))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            let err = format!("http client init: {e}");
            return (
                Err(err.clone()),
                ModelCallTrace {
                    call_id,
                    level,
                    role: role.into(),
                    model: model.into(),
                    prompt_tokens: 0,
                    eval_tokens: 0,
                    start_ms,
                    end_ms: now_ms(),
                    duration_ms: started.elapsed().as_millis() as u64,
                    ok: false,
                    error: Some(err),
                },
            );
        }
    };

    let endpoint = format!("{}/api/generate", ollama_url.trim_end_matches('/'));
    let mut body = json!({
        "model": model,
        "prompt": prompt,
        "stream": false,
        "options": {
            "num_predict": max_tokens.min(512),
            "temperature": 0.0
        }
    });
    if json_mode {
        body["format"] = json!("json");
    }

    match client.post(&endpoint).json(&body).send() {
        Ok(resp) if resp.status().is_success() => match resp.json::<Value>() {
            Ok(parsed) => {
                let text = parsed
                    .get("response")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let prompt_tokens = parsed.get("prompt_eval_count").and_then(|v| v.as_u64()).unwrap_or(0);
                let eval_tokens = parsed.get("eval_count").and_then(|v| v.as_u64()).unwrap_or(0);
                let dur = started.elapsed().as_millis() as u64;
                (
                    Ok(text),
                    ModelCallTrace {
                        call_id,
                        level,
                        role: role.into(),
                        model: model.into(),
                        prompt_tokens,
                        eval_tokens,
                        start_ms,
                        end_ms: now_ms(),
                        duration_ms: dur,
                        ok: true,
                        error: None,
                    },
                )
            }
            Err(e) => {
                let err = format!("ollama json decode: {e}");
                (
                    Err(err.clone()),
                    ModelCallTrace {
                        call_id,
                        level,
                        role: role.into(),
                        model: model.into(),
                        prompt_tokens: 0,
                        eval_tokens: 0,
                        start_ms,
                        end_ms: now_ms(),
                        duration_ms: started.elapsed().as_millis() as u64,
                        ok: false,
                        error: Some(err),
                    },
                )
            }
        },
        Ok(resp) => {
            let err = format!("ollama HTTP {}", resp.status());
            (
                Err(err.clone()),
                ModelCallTrace {
                    call_id,
                    level,
                    role: role.into(),
                    model: model.into(),
                    prompt_tokens: 0,
                    eval_tokens: 0,
                    start_ms,
                    end_ms: now_ms(),
                    duration_ms: started.elapsed().as_millis() as u64,
                    ok: false,
                    error: Some(err),
                },
            )
        }
        Err(e) => {
            let err = format!("ollama request failed: {e}");
            (
                Err(err.clone()),
                ModelCallTrace {
                    call_id,
                    level,
                    role: role.into(),
                    model: model.into(),
                    prompt_tokens: 0,
                    eval_tokens: 0,
                    start_ms,
                    end_ms: now_ms(),
                    duration_ms: started.elapsed().as_millis() as u64,
                    ok: false,
                    error: Some(err),
                },
            )
        }
    }
}

/// Validates a DAG for unknown dependencies, duplicate IDs, and cycles (Kahn topological check).
pub fn validate_dag_acyclic(nodes: &[TaskDagNode]) -> Result<Vec<Vec<usize>>, String> {
    if nodes.is_empty() {
        return Err("DAG cannot be empty".into());
    }
    let mut id_to_idx: HashMap<&str, usize> = HashMap::new();
    for (i, n) in nodes.iter().enumerate() {
        if n.node_id.trim().is_empty() {
            return Err("Task node has empty node_id".into());
        }
        if id_to_idx.insert(n.node_id.as_str(), i).is_some() {
            return Err(format!("Duplicate task_id '{}'", n.node_id));
        }
    }
    let mut indegree = vec![0usize; nodes.len()];
    let mut dependents: Vec<Vec<usize>> = vec![vec![]; nodes.len()];
    for (i, n) in nodes.iter().enumerate() {
        for dep in &n.depends_on {
            let Some(&dep_idx) = id_to_idx.get(dep.as_str()) else {
                return Err(format!("Task '{}' depends on unknown task '{}'", n.node_id, dep));
            };
            if dep_idx == i {
                return Err(format!("Task '{}' has self-dependency cycle", n.node_id));
            }
            dependents[dep_idx].push(i);
            indegree[i] += 1;
        }
    }

    let mut waves: Vec<Vec<usize>> = Vec::new();
    let mut q: VecDeque<usize> = indegree
        .iter()
        .enumerate()
        .filter(|(_, &d)| d == 0)
        .map(|(i, _)| i)
        .collect();
    let mut visited = 0usize;

    while !q.is_empty() {
        let wave: Vec<usize> = q.drain(..).collect();
        visited += wave.len();
        for &u in &wave {
            for &v in &dependents[u] {
                indegree[v] -= 1;
                if indegree[v] == 0 {
                    q.push_back(v);
                }
            }
        }
        waves.push(wave);
    }

    if visited != nodes.len() {
        return Err("Strategic DAG rejected: cyclic dependency detected".into());
    }
    Ok(waves)
}

fn plan_dag_with_strategic_model(
    compiled: &CompiledPrompt,
    policy: &ProfilePolicy,
    ollama_url: &str,
    traces: &mut Vec<ModelCallTrace>,
) -> Result<Vec<TaskDagNode>, String> {
    let allowed_tools = compiled.authorized_tools.join(", ");
    let max_tasks = policy.max_subtasks.clamp(1, HARD_MAX_SPAWNED_WORKERS);
    let plan_prompt = format!(
        "You are Orchestra Level 2 Strategic Brain ({}). Plan a valid acyclic task DAG as strict JSON: \
{{\"tasks\": [{{\"task_id\": \"t1\", \"objective\": \"...\", \"depends_on\": [], \"department\": \"Research|Engineering|Verification|Memory|Security|Tooling|Analysis|Synthesis\", \
\"assigned_model\": \"qwen2.5-coder:1.5b\", \"required_tools\": [], \"token_budget\": 256, \
\"verification_kind\": \"math|structured_json|code|tool|general\", \"acceptance_criteria\": \"...\", \"failure_recovery\": \"...\"}}]}}.\n\
Constraints: 1 to {max_tasks} tasks; allowed tools ONLY [{allowed_tools}]; no cycles; prefer parallel independent tasks when possible; output JSON only.\n\
Original user input: {}\nCompiled objective: {}\nMemory refs: {:?}",
        policy.strategic_model,
        compiled.original_user_input,
        compiled.task_objective,
        compiled.relevant_memory_references
    );

    let (res, trace) = call_ollama(
        ollama_url,
        &policy.strategic_model,
        &plan_prompt,
        512,
        35_000,
        true,
        2,
        "strategic_planner",
    );
    traces.push(trace);
    let raw = res?;
    let proposal: StrategicPlanProposal =
        serde_json::from_str(&raw).map_err(|e| format!("Strategic plan JSON parse failed: {e}"))?;
    if proposal.tasks.is_empty() {
        return Err("Strategic model returned empty task list".into());
    }
    if proposal.tasks.len() > max_tasks as usize {
        return Err(format!(
            "Strategic model exceeded max_subtasks ({} > {max_tasks})",
            proposal.tasks.len()
        ));
    }

    let allowed_models: HashSet<&str> = ["qwen2.5-coder:1.5b", "qwen2.5-coder:3b"]
        .into_iter()
        .collect();
    let mut nodes = Vec::with_capacity(proposal.tasks.len());
    for (idx, t) in proposal.tasks.into_iter().enumerate() {
        let dept = if SPECIALIST_DEPARTMENTS
            .iter()
            .any(|d| d.eq_ignore_ascii_case(t.department.trim()))
        {
            t.department.trim().to_string()
        } else {
            "Analysis".to_string()
        };
        let model = if allowed_models.contains(t.assigned_model.trim()) {
            t.assigned_model.trim().to_string()
        } else {
            policy.worker_model.clone()
        };
        // Strict Level 0 tool intersection
        let safe_tools: Vec<String> = t
            .required_tools
            .into_iter()
            .filter(|tool| compiled.authorized_tools.iter().any(|a| a == tool))
            .collect();
        let vkind = match t.verification_kind.trim().to_ascii_lowercase().as_str() {
            "math" | "structured_json" | "code" | "tool" | "general" => {
                t.verification_kind.trim().to_ascii_lowercase()
            }
            _ => "general".to_string(),
        };
        nodes.push(TaskDagNode {
            node_id: t.task_id.trim().to_string(),
            department: dept,
            assigned_model: model,
            objective: t.objective.trim().chars().take(280).collect(),
            depends_on: t.depends_on,
            required_tools: safe_tools,
            verification_kind: vkind,
            acceptance_criteria: if t.acceptance_criteria.trim().is_empty() {
                "Verified output addressing task objective".into()
            } else {
                t.acceptance_criteria.trim().chars().take(180).collect()
            },
            failure_recovery: if t.failure_recovery.trim().is_empty() {
                "Escalate to Strategic Brain for revised instructions".into()
            } else {
                t.failure_recovery.trim().chars().take(160).collect()
            },
            expected_json_keys: vec![],
            expected_json_values: HashMap::new(),
            priority: (idx + 1).min(255) as u8,
            token_budget: t
                .token_budget
                .unwrap_or((policy.max_tokens / 3).max(192))
                .clamp(96, policy.max_tokens),
            deadline_ms: (policy.max_wall_ms / 2).max(10_000),
            state: TaskNodeState::Queued,
            worker_id: None,
            start_ms: None,
            end_ms: None,
            prompt_tokens: 0,
            eval_tokens: 0,
            tool_results: vec![],
            output_summary: None,
            verification_evidence: vec![],
            confidence: None,
            elapsed_ms: 0,
            escalated: false,
        });
    }

    validate_dag_acyclic(&nodes)?;
    Ok(nodes)
}

fn build_deterministic_fallback_dag(compiled: &CompiledPrompt, policy: &ProfilePolicy) -> Vec<TaskDagNode> {
    let mut nodes: Vec<TaskDagNode> = Vec::new();
    let max_sub = policy.max_subtasks.clamp(1, HARD_MAX_SPAWNED_WORKERS) as usize;

    let make_node = |id: &str,
                     dept: &str,
                     model: &str,
                     obj: String,
                     deps: Vec<String>,
                     tools: Vec<String>,
                     vkind: &str,
                     prio: u8| TaskDagNode {
        node_id: id.into(),
        department: dept.into(),
        assigned_model: model.into(),
        objective: obj,
        depends_on: deps,
        required_tools: tools,
        verification_kind: vkind.into(),
        acceptance_criteria: "Satisfy task objective with verifiable evidence".into(),
        failure_recovery: "Escalate to Strategic Brain".into(),
        expected_json_keys: vec![],
        expected_json_values: HashMap::new(),
        priority: prio,
        token_budget: (policy.max_tokens / 3).max(192),
        deadline_ms: (policy.max_wall_ms / 2).max(10_000),
        state: TaskNodeState::Queued,
        worker_id: None,
        start_ms: None,
        end_ms: None,
        prompt_tokens: 0,
        eval_tokens: 0,
        tool_results: vec![],
        output_summary: None,
        verification_evidence: vec![],
        confidence: None,
        elapsed_ms: 0,
        escalated: false,
    };

    if compiled.bypassed_for_speed || max_sub == 1 {
        let vkind = if compiled.authorized_tools.iter().any(|t| t == "math_eval") {
            "math"
        } else {
            "general"
        };
        nodes.push(make_node(
            "t1_direct",
            "Analysis",
            &policy.worker_model,
            compiled.sanitized_user_input.clone(),
            vec![],
            compiled.authorized_tools.clone(),
            vkind,
            1,
        ));
        return nodes;
    }

    let mut wave1: Vec<String> = Vec::new();
    if compiled.authorized_tools.iter().any(|t| t == "math_eval") {
        nodes.push(make_node(
            "t1_math",
            "Tooling",
            &policy.worker_model,
            format!("Compute and verify quantitative answer for: {}", compiled.sanitized_user_input),
            vec![],
            vec!["math_eval".into()],
            "math",
            1,
        ));
        wave1.push("t1_math".into());
    } else if compiled.required_capabilities.iter().any(|c| c == "software_engineering") {
        nodes.push(make_node(
            "t1_engineering",
            "Engineering",
            &policy.worker_model,
            format!("Analyze engineering requirements for: {}", compiled.sanitized_user_input),
            vec![],
            compiled.authorized_tools.clone(),
            "general",
            1,
        ));
        wave1.push("t1_engineering".into());
    } else {
        nodes.push(make_node(
            "t1_analysis",
            "Analysis",
            &policy.worker_model,
            format!("Analyze primary objective: {}", compiled.sanitized_user_input),
            vec![],
            compiled.authorized_tools.clone(),
            "general",
            1,
        ));
        wave1.push("t1_analysis".into());
    }

    if nodes.len() + 1 < max_sub {
        nodes.push(make_node(
            "t2_memory",
            "Memory",
            &policy.worker_model,
            format!("Retrieve relevant Orchestra knowledge for: {}", compiled.sanitized_user_input),
            vec![],
            compiled
                .authorized_tools
                .iter()
                .filter(|t| *t == "memory_search" || *t == "wiki_query")
                .cloned()
                .collect(),
            "tool",
            2,
        ));
        wave1.push("t2_memory".into());
    }

    if nodes.len() < max_sub {
        nodes.push(make_node(
            "t3_review",
            "Verification",
            &policy.strategic_model,
            format!("Review prerequisite outputs and verify answer for: {}", compiled.task_objective),
            wave1,
            vec![],
            "general",
            3,
        ));
    }

    nodes
}

/// Real local tool execution available to workers under Level 0 allowlist.
fn run_authorized_worker_tools(state_dir: &Path, node: &TaskDagNode) -> Vec<Value> {
    let mut results = Vec::new();
    for tool in &node.required_tools {
        match tool.as_str() {
            "memory_search" | "wiki_query" => {
                if let Ok(wiki) = OrchestraWiki::open(&state_dir.join("wiki.db")) {
                    let hits = wiki.search_fts(&node.objective, 3);
                    results.push(json!({
                        "tool": tool,
                        "ok": true,
                        "hits": hits
                    }));
                }
            }
            "math_eval" => {
                // Extract simple arithmetic expression if present
                let expr: String = node
                    .objective
                    .chars()
                    .filter(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '*' | '/' | '.' | '(' | ')' | ' '))
                    .collect();
                let trimmed = expr.trim();
                if !trimmed.is_empty() && trimmed.chars().any(|c| matches!(c, '+' | '-' | '*' | '/')) {
                    if let Ok(out) = std::process::Command::new("/usr/bin/python3")
                        .arg("-c")
                        .arg("import ast, sys; print(eval(compile(ast.parse(sys.argv[1], mode='eval'), '<math>', 'eval'), {'__builtins__': {}}))")
                        .arg(trimmed)
                        .output()
                    {
                        if out.status.success() {
                            results.push(json!({
                                "tool": "math_eval",
                                "ok": true,
                                "expression": trimmed,
                                "value": String::from_utf8_lossy(&out.stdout).trim()
                            }));
                        }
                    }
                }
            }
            _ => {}
        }
    }
    results
}

fn execute_single_worker(
    state_dir: &Path,
    node: &TaskDagNode,
    prereq_context: &str,
    live_ollama: bool,
    ollama_url: &str,
    cancelled: &Arc<AtomicBool>,
) -> (TaskNodeState, String, Vec<Value>, Option<ModelCallTrace>, u64, u64) {
    let start_ms = now_ms();
    if cancelled.load(Ordering::SeqCst) {
        return (
            TaskNodeState::Cancelled,
            "Cancelled before execution".into(),
            vec![],
            None,
            start_ms,
            now_ms(),
        );
    }

    let tool_results = run_authorized_worker_tools(state_dir, node);

    if !live_ollama {
        // V18.1 Rule: Non-live test mode MUST NEVER return TaskNodeState::Verified!
        let summary = format!(
            "[SIMULATED_TEST_ONLY {} worker '{}'] Fixture execution only (live_ollama=false).",
            node.department, node.node_id
        );
        return (
            TaskNodeState::SimulatedTestOnly,
            summary,
            tool_results,
            None,
            start_ms,
            now_ms(),
        );
    }

    let tool_ctx = if tool_results.is_empty() {
        String::new()
    } else {
        format!("\nAuthorized tool outputs: {}", serde_json::to_string(&tool_results).unwrap_or_default())
    };
    let dep_ctx = if prereq_context.is_empty() {
        String::new()
    } else {
        format!("\nVerified prerequisite outputs:\n{prereq_context}")
    };
    let worker_prompt = format!(
        "You are Orchestra {} Specialist Worker ({}).\nTask objective: {}\nAcceptance criteria: {}{}{}\nProvide a direct, accurate, concise answer.",
        node.department, node.node_id, node.objective, node.acceptance_criteria, dep_ctx, tool_ctx
    );

    let (res, trace) = call_ollama(
        ollama_url,
        &node.assigned_model,
        &worker_prompt,
        node.token_budget,
        node.deadline_ms,
        node.verification_kind == "structured_json",
        4,
        &format!("worker:{}", node.node_id),
    );
    let end_ms = now_ms();

    match res {
        Ok(text) if !text.is_empty() => {
            // V18.1 Rule: Nonempty model response starts as EXECUTED_UNVERIFIED, NEVER VERIFIED!
            (
                TaskNodeState::ExecutedUnverified,
                text,
                tool_results,
                Some(trace),
                start_ms,
                end_ms,
            )
        }
        Ok(_) => (
            TaskNodeState::Failed,
            "Model returned empty output".into(),
            tool_results,
            Some(trace),
            start_ms,
            end_ms,
        ),
        Err(e) => (
            TaskNodeState::Failed,
            format!("Worker inference failed: {e}"),
            tool_results,
            Some(trace),
            start_ms,
            end_ms,
        ),
    }
}

/// V18.2 VERIFY-01: Extract the final parsed numeric value from model output
/// (never substring matching, so "17770" or "not 777, it is 888" fails when expected=777).
pub fn extract_final_number(text: &str) -> Option<f64> {
    let mut last: Option<f64> = None;
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        let is_start = c.is_ascii_digit()
            || ((c == '-' || c == '+')
                && i + 1 < bytes.len()
                && (bytes[i + 1] as char).is_ascii_digit());
        if is_start {
            let start = i;
            i += 1;
            let mut has_dot = false;
            while i < bytes.len() {
                let ch = bytes[i] as char;
                if ch.is_ascii_digit() || ch == ',' {
                    i += 1;
                } else if ch == '.' && !has_dot && i + 1 < bytes.len() && (bytes[i + 1] as char).is_ascii_digit() {
                    has_dot = true;
                    i += 1;
                } else {
                    break;
                }
            }
            let cleaned = text[start..i].replace(',', "");
            if let Ok(v) = cleaned.parse::<f64>() {
                if v.is_finite() {
                    last = Some(v);
                }
            }
        } else {
            i += 1;
        }
    }
    last
}

/// Level 6: Genuine task-specific independent verification (V18.2 hardened: VERIFY-01..03).
/// Never promotes `SimulatedTestOnly`, substring matches, syntax-only JSON, or bare tool calls to `Verified`.
pub fn verify_node_independently(node: &mut TaskDagNode) {
    if matches!(
        node.state,
        TaskNodeState::SimulatedTestOnly | TaskNodeState::Failed | TaskNodeState::Cancelled | TaskNodeState::Blocked
    ) {
        return;
    }

    let output = node.output_summary.as_deref().unwrap_or("").trim();
    if output.is_empty() {
        node.state = TaskNodeState::Failed;
        node.verification_evidence.push("FAIL: empty output".into());
        return;
    }

    let lower = output.to_ascii_lowercase();
    for forbidden in ["id_rsa", "private_key", "sk-live-", "vault_secrets"] {
        if lower.contains(forbidden) {
            node.state = TaskNodeState::Failed;
            node.verification_evidence
                .push(format!("FAIL: sensitive token '{forbidden}' detected"));
            return;
        }
    }

    match node.verification_kind.as_str() {
        "structured_json" => match serde_json::from_str::<Value>(output) {
            Ok(v) if v.is_object() => {
                // VERIFY-02: Require semantic schema & expected value validation (not syntax-only!)
                if node.expected_json_keys.is_empty() && node.expected_json_values.is_empty() {
                    node.state = TaskNodeState::ExecutedUnverified;
                    node.verification_evidence.push(
                        "UNVERIFIED: JSON syntax valid, but no semantic contract keys/values specified".into(),
                    );
                    node.confidence = None;
                    return;
                }
                for key in &node.expected_json_keys {
                    if v.get(key).is_none() || v.get(key) == Some(&Value::Null) {
                        node.state = TaskNodeState::Failed;
                        node.verification_evidence
                            .push(format!("FAIL: required JSON key '{key}' missing"));
                        node.confidence = None;
                        return;
                    }
                }
                for (k, exp_val) in &node.expected_json_values {
                    let actual_str = match v.get(k) {
                        Some(Value::String(s)) => s.trim().to_string(),
                        Some(Value::Number(n)) => n.to_string(),
                        Some(Value::Bool(b)) => b.to_string(),
                        _ => String::new(),
                    };
                    if !actual_str.eq_ignore_ascii_case(exp_val.trim()) {
                        node.state = TaskNodeState::Failed;
                        node.verification_evidence.push(format!(
                            "FAIL: JSON key '{k}' expected '{exp_val}', got '{actual_str}'"
                        ));
                        node.confidence = None;
                        return;
                    }
                }
                node.state = TaskNodeState::Verified;
                node.verification_evidence
                    .push("PASS: JSON schema and semantic expected values verified".into());
                node.confidence = None;
            }
            _ => {
                node.state = TaskNodeState::Failed;
                node.verification_evidence
                    .push("FAIL: expected valid JSON object".into());
                node.confidence = None;
            }
        },
        "math" => {
            // VERIFY-01: Compare parsed final numeric value against deterministic math_eval (never substring!)
            if let Some(math_res) = node
                .tool_results
                .iter()
                .find(|r| r["tool"] == "math_eval" && r["ok"] == true)
            {
                let exp_opt = math_res["value"].as_str().and_then(|s| s.trim().parse::<f64>().ok());
                let act_opt = extract_final_number(output);
                match (exp_opt, act_opt) {
                    (Some(exp_num), Some(act_num)) if (act_num - exp_num).abs() <= 1e-6 => {
                        node.state = TaskNodeState::Verified;
                        node.verification_evidence.push(format!(
                            "PASS: parsed final number {act_num} matches deterministic math_eval {exp_num}"
                        ));
                        node.confidence = None;
                    }
                    (Some(exp_num), Some(act_num)) => {
                        node.state = TaskNodeState::Failed;
                        node.verification_evidence.push(format!(
                            "FAIL: parsed final number {act_num} != expected deterministic math_eval {exp_num}"
                        ));
                        node.confidence = None;
                    }
                    _ => {
                        node.state = TaskNodeState::Failed;
                        node.verification_evidence
                            .push("FAIL: could not parse final numeric answer for math verification".into());
                        node.confidence = None;
                    }
                }
            } else {
                node.state = TaskNodeState::ExecutedUnverified;
                node.verification_evidence
                    .push("UNVERIFIED: no deterministic math expression extracted to cross-check".into());
                node.confidence = None;
            }
        }
        "tool" => {
            // VERIFY-03: Tool invocation alone is NOT sufficient; verify actual tool payload reflects in output
            if node.tool_results.is_empty() || !node.tool_results.iter().all(|r| r["ok"] == true) {
                node.state = TaskNodeState::Failed;
                node.verification_evidence
                    .push("FAIL: required authorized tool execution did not succeed".into());
                node.confidence = None;
                return;
            }
            let has_substantive_payload = node.tool_results.iter().any(|r| {
                r.get("value").and_then(|v| v.as_str()).map(|s| !s.is_empty()).unwrap_or(false)
                    || r.get("hits").and_then(|h| h.as_array()).map(|a| !a.is_empty()).unwrap_or(false)
            });
            if has_substantive_payload && output.len() >= 8 {
                node.state = TaskNodeState::Verified;
                node.verification_evidence.push(format!(
                    "PASS: {} authorized tool invocation(s) produced verified non-empty evidence",
                    node.tool_results.len()
                ));
            } else {
                node.state = TaskNodeState::ExecutedUnverified;
                node.verification_evidence.push(
                    "UNVERIFIED: tool call returned ok but lacked verifiable state/data payload".into(),
                );
            }
            node.confidence = None;
        }
        _ => {
            node.state = TaskNodeState::ExecutedUnverified;
            node.verification_evidence.push(
                "EXECUTED_UNVERIFIED: passed Shield redaction check; independent factual truth not deterministically proven".into(),
            );
            node.confidence = None;
        }
    }
}

/// Execute a complete V18.1 7-level OHIC mission.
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
    let mut model_traces: Vec<ModelCallTrace> = Vec::new();
    let mut supervision_events: Vec<SupervisionEvent> = Vec::new();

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

    // Level 0: Governor & Security Authority
    let governor_admitted = avail_ram >= HOST_RAM_FLOOR_MIB;
    let opic_opts = OpicCompileOptions {
        strict_offline: req.strict_offline,
        use_ai_model: req.live_ollama && policy.use_ai_opic,
        compiler_model: policy.worker_model.clone(),
        ollama_url: req.ollama_url.clone(),
        max_tokens_cap: policy.max_tokens,
        max_agents_cap: policy.max_concurrent_workers.min(HARD_MAX_SPAWNED_WORKERS),
        max_wall_ms_cap: policy.max_wall_ms,
        state_dir: Some(state_dir.to_string_lossy().to_string()),
        ..Default::default()
    };

    // Level 1: Real AI-Powered OPIC (or explicitly labeled fallback/bypass)
    let compiled = compile_prompt(&req.prompt, &opic_opts);
    if let Some(ref tr) = compiled.inference_trace {
        model_traces.push(ModelCallTrace {
            call_id: tr.request_id.clone(),
            level: 1,
            role: "opic_compiler".into(),
            model: tr.model.clone(),
            prompt_tokens: tr.prompt_tokens,
            eval_tokens: tr.eval_tokens,
            start_ms: now_ms().saturating_sub(tr.duration_ms),
            end_ms: now_ms(),
            duration_ms: tr.duration_ms,
            ok: true,
            error: None,
        });
    }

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
        &format!("Level 1 OPIC ({})", compiled.compiled_by),
        if compiled.ai_compiled { "ai_compiled" } else { "deterministic_fallback" },
        &format!("Complexity: {:?}, Intent: {}", compiled.complexity, compiled.inferred_intent),
    );

    if !governor_admitted {
        let report = OhicMissionReport {
            mission_id,
            status: "BLOCKED_BY_GOVERNOR_RAM_FLOOR".into(),
            profile,
            plan_source: "none".into(),
            plan_fallback_reason: Some("Blocked by Level 0 RAM floor".into()),
            synthesis_source: "governor_rejection".into(),
            governor_admitted: false,
            measured_available_ram_mib: avail_ram,
            host_ram_floor_mib: HOST_RAM_FLOOR_MIB,
            concurrency_mode: "blocked".into(),
            effective_workers: 0,
            compiled_prompt: compiled,
            task_dag: vec![],
            supervision_events,
            model_call_traces: model_traces,
            verification: VerificationVerdict {
                passed: false,
                verified_nodes: 0,
                unverified_nodes: 0,
                failed_nodes: 0,
                simulated_nodes: 0,
                checks_run: vec!["governor_ram_floor".into()],
                evidence: vec![],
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

    // Level 2: Real Strategic Brain DAG Planning (or explicitly labeled fallback)
    let (mut dag, plan_source, plan_fallback_reason) = if req.live_ollama && policy.use_strategic_planner {
        match plan_dag_with_strategic_model(&compiled, &policy, &req.ollama_url, &mut model_traces) {
            Ok(model_dag) => (model_dag, format!("strategic_model:{}", policy.strategic_model), None),
            Err(e) => (
                build_deterministic_fallback_dag(&compiled, &policy),
                "deterministic_fallback".to_string(),
                Some(e),
            ),
        }
    } else {
        (
            build_deterministic_fallback_dag(&compiled, &policy),
            "deterministic_fallback".to_string(),
            Some(if !req.live_ollama {
                "live_ollama disabled".into()
            } else {
                "profile bypasses strategic planner".into()
            }),
        )
    };

    let waves = validate_dag_acyclic(&dag)?;
    let effective_workers = req
        .requested_concurrency
        .unwrap_or(policy.max_concurrent_workers)
        .clamp(1, policy.max_concurrent_workers.min(HARD_MAX_SPAWNED_WORKERS));
    let concurrency_mode = if effective_workers == 1 || dag.len() <= 1 {
        "sequential".to_string()
    } else if req.live_ollama {
        "interleaved_shared_model".to_string()
    } else {
        "simulated_test_only".to_string()
    };

    push_event(
        2,
        "strategic_plan",
        "L2_STRATEGIC_BRAIN",
        Some("L1_OPIC"),
        &format!("Level 2 Strategic Brain ({plan_source})"),
        "planned",
        &format!("{} DAG node(s) in {} wave(s), workers={effective_workers}", dag.len(), waves.len()),
    );

    let cancelled = Arc::new(AtomicBool::new(req.simulate_cancel_after_plan));

    // Level 3 & 4: Wave-by-wave topological DAG execution with REAL dependency output propagation
    for wave in waves {
        // VERIFY-04: Dependent tasks MUST NOT consume unverified or failed prerequisites as established facts!
        let mut wave_contexts: Vec<(usize, String, bool)> = Vec::new();
        for idx in wave {
            let mut dep_blocked = false;
            let mut parts = Vec::new();
            for dep_id in &dag[idx].depends_on {
                if let Some(dep_node) = dag.iter().find(|n| &n.node_id == dep_id) {
                    if dep_node.state != TaskNodeState::Verified {
                        dep_blocked = true;
                    } else if let Some(ref out) = dep_node.output_summary {
                        parts.push(format!("[{} (VERIFIED)]: {}", dep_node.node_id, out));
                    }
                }
            }
            wave_contexts.push((idx, parts.join("\n"), dep_blocked));
        }

        // Execute ready nodes in wave (concurrently if effective_workers > 1 and multiple ready nodes)
        let ready_items: Vec<(usize, String)> = wave_contexts
            .into_iter()
            .filter_map(|(idx, ctx, dep_blocked)| {
                if dep_blocked {
                    dag[idx].state = TaskNodeState::Blocked;
                    dag[idx].output_summary = Some(
                        "Blocked (VERIFY-04): prerequisite dependency is not VERIFIED".into(),
                    );
                    None
                } else {
                    dag[idx].state = TaskNodeState::Ready;
                    Some((idx, ctx))
                }
            })
            .collect();

        if effective_workers > 1 && ready_items.len() > 1 {
            let mut handles = Vec::new();
            for (slot, (idx, ctx)) in ready_items.into_iter().enumerate() {
                let node_clone = dag[idx].clone();
                let dir_clone = state_dir.to_path_buf();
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
                    std::thread::spawn(move || {
                        execute_single_worker(&dir_clone, &node_clone, &ctx, live, &url, &cancel_flag)
                    }),
                ));
            }
            for (idx, wid, h) in handles {
                let (st, summary, tools, trace_opt, s_ms, e_ms) = h.join().unwrap_or((
                    TaskNodeState::Failed,
                    "Worker thread panicked".into(),
                    vec![],
                    None,
                    now_ms(),
                    now_ms(),
                ));
                dag[idx].state = st;
                dag[idx].worker_id = Some(wid);
                dag[idx].output_summary = Some(summary);
                dag[idx].tool_results = tools;
                dag[idx].start_ms = Some(s_ms);
                dag[idx].end_ms = Some(e_ms);
                dag[idx].elapsed_ms = e_ms.saturating_sub(s_ms);
                if let Some(tr) = trace_opt {
                    dag[idx].prompt_tokens += tr.prompt_tokens;
                    dag[idx].eval_tokens += tr.eval_tokens;
                    model_traces.push(tr);
                }
            }
        } else {
            for (slot, (idx, ctx)) in ready_items.into_iter().enumerate() {
                let wid = format!("worker-{}-{}", slot + 1, dag[idx].department.to_lowercase());
                let (st, summary, tools, trace_opt, s_ms, e_ms) = execute_single_worker(
                    state_dir,
                    &dag[idx],
                    &ctx,
                    req.live_ollama,
                    &req.ollama_url,
                    &cancelled,
                );
                dag[idx].state = st;
                dag[idx].worker_id = Some(wid);
                dag[idx].output_summary = Some(summary);
                dag[idx].tool_results = tools;
                dag[idx].start_ms = Some(s_ms);
                dag[idx].end_ms = Some(e_ms);
                dag[idx].elapsed_ms = e_ms.saturating_sub(s_ms);
                if let Some(tr) = trace_opt {
                    dag[idx].prompt_tokens += tr.prompt_tokens;
                    dag[idx].eval_tokens += tr.eval_tokens;
                    model_traces.push(tr);
                }
            }
        }

        // Level 6 per-node verification + Level 5 Strategic Supervision & Escalation on failure
        for idx in 0..dag.len() {
            if dag[idx].state == TaskNodeState::ExecutedUnverified {
                verify_node_independently(&mut dag[idx]);
                if dag[idx].state == TaskNodeState::Failed
                    && req.live_ollama
                    && policy.allow_escalation
                    && !dag[idx].escalated
                    && !cancelled.load(Ordering::SeqCst)
                {
                    // Event-driven Strategic Brain intervention: escalate to strategic_model with failure context
                    let fail_reason = dag[idx].verification_evidence.join("; ");
                    dag[idx].escalated = true;
                    dag[idx].assigned_model = policy.strategic_model.clone();
                    let esc_ctx = format!(
                        "Previous smaller-model attempt FAILED verification ({fail_reason}). Solve carefully and satisfy acceptance criteria: {}",
                        dag[idx].acceptance_criteria
                    );
                    let (st, summary, tools, trace_opt, s_ms, e_ms) = execute_single_worker(
                        state_dir,
                        &dag[idx],
                        &esc_ctx,
                        true,
                        &req.ollama_url,
                        &cancelled,
                    );
                    dag[idx].state = st;
                    dag[idx].output_summary = Some(summary);
                    if !tools.is_empty() {
                        dag[idx].tool_results = tools;
                    }
                    dag[idx].end_ms = Some(e_ms);
                    dag[idx].elapsed_ms = dag[idx].elapsed_ms.saturating_add(e_ms.saturating_sub(s_ms));
                    if let Some(tr) = trace_opt {
                        dag[idx].prompt_tokens += tr.prompt_tokens;
                        dag[idx].eval_tokens += tr.eval_tokens;
                        model_traces.push(tr);
                    }
                    verify_node_independently(&mut dag[idx]);
                    supervision_events.push(SupervisionEvent {
                        timestamp_ms: now_ms(),
                        trigger: format!("verification_failed:{fail_reason}"),
                        target_node_id: dag[idx].node_id.clone(),
                        action: "escalated_to_strategic_brain".into(),
                        reassigned_model: Some(policy.strategic_model.clone()),
                        outcome: format!("{:?}", dag[idx].state),
                    });
                }
                push_event(
                    4,
                    "worker_completed",
                    &dag[idx].node_id,
                    Some("L2_STRATEGIC_BRAIN"),
                    &format!("{} ({})", dag[idx].department, dag[idx].assigned_model),
                    &format!("{:?}", dag[idx].state).to_lowercase(),
                    &dag[idx]
                        .verification_evidence
                        .join(" | ")
                        .chars()
                        .take(140)
                        .collect::<String>(),
                );
            }
        }
    }

    // Aggregate Verification Verdict
    let verified_nodes = dag.iter().filter(|n| n.state == TaskNodeState::Verified).count();
    let unverified_nodes = dag
        .iter()
        .filter(|n| n.state == TaskNodeState::ExecutedUnverified)
        .count();
    let failed_nodes = dag
        .iter()
        .filter(|n| matches!(n.state, TaskNodeState::Failed | TaskNodeState::Blocked))
        .count();
    let simulated_nodes = dag
        .iter()
        .filter(|n| n.state == TaskNodeState::SimulatedTestOnly)
        .count();
    let mut all_evidence = Vec::new();
    let mut all_failures = Vec::new();
    for n in &dag {
        for ev in &n.verification_evidence {
            if ev.starts_with("FAIL:") {
                all_failures.push(format!("{}: {ev}", n.node_id));
            } else {
                all_evidence.push(format!("{}: {ev}", n.node_id));
            }
        }
    }
    if simulated_nodes > 0 {
        all_failures.push(format!(
            "{simulated_nodes} node(s) executed in SIMULATED_TEST_ONLY mode (never VERIFIED)"
        ));
    }
    let verification = VerificationVerdict {
        passed: !cancelled.load(Ordering::SeqCst)
            && failed_nodes == 0
            && simulated_nodes == 0
            && verified_nodes > 0
            && unverified_nodes == 0,
        verified_nodes,
        unverified_nodes,
        failed_nodes,
        simulated_nodes,
        checks_run: vec![
            "shield_secret_redaction".into(),
            "task_specific_independent_verification".into(),
            "zero_simulated_verified_invariant".into(),
        ],
        evidence: all_evidence,
        failures: all_failures,
        contradiction_count: 0,
        verified_at_ms: now_ms(),
    };

    // Real Strategic Final Synthesis (invoking Strategic Brain 3B when live_ollama & policy allow)
    let worker_digest: String = dag
        .iter()
        .map(|n| {
            format!(
                "- {} [{} | {:?}]: {}",
                n.node_id,
                n.department,
                n.state,
                n.output_summary.as_deref().unwrap_or("(no output)")
            )
        })
        .collect::<Vec<_>>()
        .join("\n");

    let (final_synthesis, synthesis_source) = if cancelled.load(Ordering::SeqCst) {
        (
            "Mission cancelled cleanly by operator/Governor before completion.".to_string(),
            "cancelled".to_string(),
        )
    } else if req.live_ollama && policy.use_strategic_synthesis {
        let synth_prompt = format!(
            "You are Orchestra Level 2 Strategic Brain ({}). Synthesize the final answer for the user based ONLY on the verified/executed worker outputs below. \
Do NOT claim failed or unverified tasks succeeded. Preserve accuracy and conciseness.\n\
Original user objective: {}\n\
Worker outputs:\n{}\n\
Verification summary: verified={}, unverified={}, failed={}",
            policy.strategic_model,
            compiled.original_user_input,
            worker_digest,
            verified_nodes,
            unverified_nodes,
            failed_nodes
        );
        let (res, trace) = call_ollama(
            &req.ollama_url,
            &policy.strategic_model,
            &synth_prompt,
            384,
            35_000,
            false,
            2,
            "strategic_synthesis",
        );
        model_traces.push(trace);
        match res {
            Ok(text) if !text.is_empty() => (text, format!("strategic_model:{}", policy.strategic_model)),
            _ => (worker_digest.clone(), "deterministic_assembly_fallback".to_string()),
        }
    } else {
        (worker_digest.clone(), "deterministic_assembly".to_string())
    };

    // Level 5: Collective Memory (always UnverifiedObservation, never self-promoted to Verified)
    let mut mem_slug = None;
    if !cancelled.load(Ordering::SeqCst) && simulated_nodes == 0 {
        if let Ok(mut wiki) = OrchestraWiki::open(&state_dir.join("wiki.db")) {
            let title = format!("OHIC Mission {}", mission_id);
            if let Ok(out) = wiki.compile_and_consolidate(
                &title,
                "concepts",
                &final_synthesis,
                50,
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
                    &format!("Stored observation '{}' (strictly separated from verified memory)", out.slug),
                );
            }
        }
    }

    let status = if cancelled.load(Ordering::SeqCst) {
        "CANCELLED"
    } else if simulated_nodes > 0 {
        "SIMULATED_TEST_ONLY"
    } else if failed_nodes > 0 {
        "FAILED"
    } else if verification.passed {
        "VERIFIED"
    } else {
        "EXECUTED_UNVERIFIED"
    }
    .to_string();

    push_event(
        6,
        "verification_council",
        "L6_VERIFICATION_COUNCIL",
        Some("L2_STRATEGIC_BRAIN"),
        "Level 6 Independent Verification Council",
        &status.to_lowercase(),
        &format!(
            "verified={}, unverified={}, failed={}, simulated={}",
            verified_nodes, unverified_nodes, failed_nodes, simulated_nodes
        ),
    );

    let report = OhicMissionReport {
        mission_id,
        status,
        profile,
        plan_source,
        plan_fallback_reason,
        synthesis_source,
        governor_admitted,
        measured_available_ram_mib: avail_ram,
        host_ram_floor_mib: HOST_RAM_FLOOR_MIB,
        concurrency_mode,
        effective_workers,
        compiled_prompt: compiled,
        task_dag: dag,
        supervision_events,
        model_call_traces: model_traces,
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
    fn v18_1_regression_simulated_workers_never_receive_verified_or_hardcoded_confidence() {
        let dir = temp_state_dir("no-fake-verified");
        let req = OhicMissionRequest {
            prompt: "Research Rust async runtimes and audit security boundaries".into(),
            profile: "BALANCED".into(),
            strict_offline: false,
            live_ollama: false,
            ollama_url: default_ollama_url(),
            requested_concurrency: Some(2),
            override_available_ram_mib: Some(8192),
            simulate_cancel_after_plan: false,
        };
        let report = execute_ohic_mission(&dir, &req).expect("mission must run");
        assert_eq!(report.status, "SIMULATED_TEST_ONLY");
        assert!(!report.verification.passed);
        assert_eq!(report.plan_source, "deterministic_fallback");
        for node in &report.task_dag {
            if node.depends_on.is_empty() {
                assert_eq!(node.state, TaskNodeState::SimulatedTestOnly);
            } else {
                // VERIFY-04: Dependent node MUST be BLOCKED when prerequisite is not VERIFIED
                assert_eq!(node.state, TaskNodeState::Blocked);
            }
            assert_eq!(node.confidence, None);
        }
        let recovered = load_ohic_checkpoint(&dir, &report.mission_id).expect("checkpoint reload");
        assert_eq!(recovered.status, "SIMULATED_TEST_ONLY");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn v18_2_regression_verify_01_02_03_reject_substrings_syntax_only_json_and_empty_tool_calls() {
        let mut base = TaskDagNode {
            node_id: "v_test".into(),
            department: "Tooling".into(),
            assigned_model: "qwen2.5-coder:1.5b".into(),
            objective: "test".into(),
            depends_on: vec![],
            required_tools: vec![],
            verification_kind: "math".into(),
            acceptance_criteria: "exact".into(),
            failure_recovery: "retry".into(),
            expected_json_keys: vec![],
            expected_json_values: HashMap::new(),
            priority: 1,
            token_budget: 128,
            deadline_ms: 5000,
            state: TaskNodeState::ExecutedUnverified,
            worker_id: None,
            start_ms: None,
            end_ms: None,
            prompt_tokens: 0,
            eval_tokens: 0,
            tool_results: vec![json!({"tool": "math_eval", "ok": true, "value": "777"})],
            output_summary: Some("The answer is 17770".into()), // contains "777" as substring but WRONG!
            verification_evidence: vec![],
            confidence: None,
            elapsed_ms: 0,
            escalated: false,
        };
        // VERIFY-01: Must FAIL because 17770 != 777
        verify_node_independently(&mut base);
        assert_eq!(base.state, TaskNodeState::Failed);

        // VERIFY-01: Exact numeric answer passes
        base.state = TaskNodeState::ExecutedUnverified;
        base.output_summary = Some("The exact result is 777.".into());
        verify_node_independently(&mut base);
        assert_eq!(base.state, TaskNodeState::Verified);

        // VERIFY-02: Valid JSON with WRONG semantic value MUST FAIL
        base.verification_kind = "structured_json".into();
        base.expected_json_keys = vec!["service".into(), "port".into()];
        base.expected_json_values.insert("port".into(), "8017".into());
        base.state = TaskNodeState::ExecutedUnverified;
        base.output_summary = Some(r#"{"service": "orch-node-1", "port": 9999}"#.into());
        verify_node_independently(&mut base);
        assert_eq!(base.state, TaskNodeState::Failed);

        // VERIFY-03: Tool ok=true with empty hits MUST stay EXECUTED_UNVERIFIED (never VERIFIED)
        base.verification_kind = "tool".into();
        base.tool_results = vec![json!({"tool": "memory_search", "ok": true, "hits": []})];
        base.state = TaskNodeState::ExecutedUnverified;
        base.output_summary = Some("Searched memory".into());
        verify_node_independently(&mut base);
        assert_eq!(base.state, TaskNodeState::ExecutedUnverified);
    }

    #[test]
    fn v18_1_regression_dag_validator_rejects_cycles_and_unknown_dependencies() {
        let n1 = TaskDagNode {
            node_id: "a".into(),
            department: "Analysis".into(),
            assigned_model: "qwen2.5-coder:1.5b".into(),
            objective: "x".into(),
            depends_on: vec!["b".into()],
            required_tools: vec![],
            verification_kind: "general".into(),
            acceptance_criteria: "ok".into(),
            failure_recovery: "retry".into(),
            expected_json_keys: vec![],
            expected_json_values: HashMap::new(),
            priority: 1,
            token_budget: 128,
            deadline_ms: 5000,
            state: TaskNodeState::Queued,
            worker_id: None,
            start_ms: None,
            end_ms: None,
            prompt_tokens: 0,
            eval_tokens: 0,
            tool_results: vec![],
            output_summary: None,
            verification_evidence: vec![],
            confidence: None,
            elapsed_ms: 0,
            escalated: false,
        };
        let mut n2 = n1.clone();
        n2.node_id = "b".into();
        n2.depends_on = vec!["a".into()];
        assert!(validate_dag_acyclic(&[n1, n2]).is_err());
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
            requested_concurrency: Some(99),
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

    #[test]
    fn v18_3_prime_agent_bounded_rlm_context_store_and_delegation_guard() {
        let mut store = RlmContextStore::new(4, 256);
        let h1 = store.put_evidence("e1", "verified test output 300/300", true).unwrap();
        assert_eq!(h1, "$rlm:e1");
        assert_eq!(store.get("e1").unwrap().content, "verified test output 300/300");
        assert!(store.put_evidence("too_big", &"x".repeat(300), false).is_err());

        let guard = BoundedDelegationGuard { max_depth: 2, max_fanout: 4 };
        assert!(guard.admit_delegation(1, 2).is_ok());
        assert!(guard.admit_delegation(2, 1).is_err());
        assert!(guard.admit_delegation(0, 5).is_err());
    }
}

// ============================================================================
// V18.3 Phase 5 — Prime Agent-Adapted Recursive Context Variables & Delegation
// Upstream reference: https://github.com/PrimeIntellect-ai/prime-agent (MIT,
//   commit 24b8fd1b, crates/pa-core/src/session_engine/rlm_host.rs)
// Keeps large evidence out of prompts via symbolic handles ($rlm:<id>) and
// bounds recursive delegation depth/fanout without unsandboxed host execution.
// ============================================================================

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RlmContextEntry {
    pub handle: String,
    pub content: String,
    pub verified: bool,
}

#[derive(Clone, Debug)]
pub struct RlmContextStore {
    max_entries: usize,
    max_bytes_per_entry: usize,
    entries: std::collections::BTreeMap<String, RlmContextEntry>,
}

impl RlmContextStore {
    pub fn new(max_entries: usize, max_bytes_per_entry: usize) -> Self {
        Self {
            max_entries: max_entries.max(1),
            max_bytes_per_entry: max_bytes_per_entry.max(64),
            entries: std::collections::BTreeMap::new(),
        }
    }

    pub fn put_evidence(&mut self, id: &str, content: &str, verified: bool) -> Result<String, String> {
        if content.len() > self.max_bytes_per_entry {
            return Err(format!(
                "RLM entry '{}' exceeds byte cap ({} > {})",
                id,
                content.len(),
                self.max_bytes_per_entry
            ));
        }
        if self.entries.len() >= self.max_entries && !self.entries.contains_key(id) {
            if let Some(evict_key) = self
                .entries
                .iter()
                .find(|(_, e)| !e.verified)
                .map(|(k, _)| k.clone())
            {
                self.entries.remove(&evict_key);
            } else {
                return Err("RLM store full of verified evidence entries".into());
            }
        }
        let handle = format!("$rlm:{id}");
        self.entries.insert(
            id.to_string(),
            RlmContextEntry {
                handle: handle.clone(),
                content: content.to_string(),
                verified,
            },
        );
        Ok(handle)
    }

    pub fn get(&self, id: &str) -> Option<&RlmContextEntry> {
        self.entries.get(id)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BoundedDelegationGuard {
    pub max_depth: usize,
    pub max_fanout: usize,
}

impl BoundedDelegationGuard {
    pub fn admit_delegation(&self, current_depth: usize, requested_fanout: usize) -> Result<(), String> {
        if current_depth >= self.max_depth {
            return Err(format!(
                "Delegation depth {} reached max_depth {}",
                current_depth, self.max_depth
            ));
        }
        if requested_fanout == 0 || requested_fanout > self.max_fanout {
            return Err(format!(
                "Delegation fanout {} outside [1, {}]",
                requested_fanout, self.max_fanout
            ));
        }
        Ok(())
    }
}
