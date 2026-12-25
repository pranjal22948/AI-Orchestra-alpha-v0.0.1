// SPDX-License-Identifier: Apache-2.0
//! Narrow typed Tauri 2 IPC bridge calling the existing `orchestra-core` binary.
//! Security invariants:
//! - NO generic `execute_shell` command.
//! - NO arbitrary filesystem read/write commands.
//! - Frontend-supplied permission flags are never trusted; `permissions_granted` is forced false.
//! - Local Ollama endpoints are strictly restricted to loopback addresses.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::Emitter;

struct ActiveRequests(Arc<Mutex<HashMap<String, u32>>>);
struct CpuSample(Arc<Mutex<Option<(u64, u64)>>>);

static NEXT_REQUEST_SEQ: AtomicU64 = AtomicU64::new(1);
static CHAT_HISTORY_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HardwareSummary {
    total_ram_mib: u64,
    available_ram_mib: u64,
    swap_used_mib: u64,
    disk_free_gib: Option<f64>,
    cpu_threads: Option<u64>,
    cpu_usage_pct: Option<f64>,
    gpu_name: Option<String>,
    vram_free_mib: Option<u64>,
    temp_c: Option<u64>,
    measured: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ChatResponse {
    status: String,
    answer: String,
    backend: String,
    duration_ms: u64,
    tokens_used: Option<u64>,
    verification: String,
    shield_effect: Option<String>,
    request_id: String,
    conversation_id: Option<String>,
}

#[derive(Deserialize, Serialize)]
struct WorkflowRunResult {
    ok: bool,
    ai_tokens_used: u64,
    records: serde_json::Value,
    errors: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DiscoveredModel {
    name: String,
    size_bytes: u64,
    available: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AuditEntry {
    ts: String,
    action: String,
    effect: String,
    resource: String,
    actor: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ForgeGitStatus {
    available: bool,
    workspace_root: Option<String>,
    branch: String,
    changed_files: Vec<String>,
    note: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ForgeFilePreview {
    path: String,
    content: String,
    line_count: usize,
    truncated: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VexExperience {
    id: String,
    task: String,
    model: String,
    outcome: String,
    verifier: String,
    created_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ChronicleSnapshot {
    available: bool,
    decisions: String,
    completed: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MemoryTierStatus {
    tier: String,
    label: String,
    owner: String,
    status: String,
    bytes_used: Option<u64>,
    detail: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GgufMetadata {
    model_name: String,
    gguf_version: u32,
    architecture: Option<String>,
    name: Option<String>,
    tensor_count: u64,
    block_count: Option<u64>,
    context_length: Option<u64>,
    embedding_length: Option<u64>,
    kv_heads: Option<u64>,
    expert_count: Option<u64>,
    expert_used_count: Option<u64>,
    tokenizer_model: Option<String>,
    blob_bytes: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SentinelDiagnostics {
    running_as_root: bool,
    sentinel_mode: String,
    strict_sandbox_mode: bool,
    bwrap_installed: bool,
    bwrap_version: Option<String>,
    bwrap_probe_ok: bool,
    podman_installed: bool,
    polkit_present: bool,
    audit_chain_present: bool,
    note: String,
}

fn read_proc_cpu_totals() -> Option<(u64, u64)> {
    let stat = std::fs::read_to_string("/proc/stat").ok()?;
    let first = stat.lines().next()?;
    let mut parts = first.split_whitespace();
    if parts.next()? != "cpu" {
        return None;
    }
    let vals: Vec<u64> = parts.filter_map(|p| p.parse::<u64>().ok()).collect();
    if vals.len() < 4 {
        return None;
    }
    let idle = vals[3].saturating_add(vals.get(4).copied().unwrap_or(0));
    let total: u64 = vals.iter().copied().sum();
    let active = total.saturating_sub(idle);
    Some((active, total))
}

fn compute_cpu_pct(prev: Option<(u64, u64)>, curr: (u64, u64)) -> Option<f64> {
    let (pa, pt) = prev?;
    let da = curr.0.saturating_sub(pa);
    let dt = curr.1.saturating_sub(pt);
    if dt == 0 {
        return None;
    }
    Some(((da as f64 / dt as f64) * 100.0).clamp(0.0, 100.0))
}

fn resolve_core_bin() -> PathBuf {
    if let Some(p) = std::env::var_os("ORCHESTRA_CORE_BIN") {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return pb;
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join("orchestra-core");
            if sibling.is_file() {
                return sibling;
            }
        }
    }
    PathBuf::from("orchestra-core")
}

fn sanitize_loopback_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    let normalized = if trimmed.starts_with("http://") {
        trimmed.to_string()
    } else if !trimmed.contains("://") {
        format!("http://{trimmed}")
    } else {
        return None;
    };
    let rest = normalized.strip_prefix("http://")?;
    let host_port = rest.split('/').next()?;
    let is_loopback = host_port.starts_with("127.0.0.1:")
        || host_port == "127.0.0.1"
        || host_port.starts_with("localhost:")
        || host_port == "localhost"
        || host_port.starts_with("[::1]:")
        || host_port == "[::1]";
    if is_loopback {
        Some(format!("http://{host_port}"))
    } else {
        None
    }
}

fn resolve_loopback_ollama_url() -> String {
    for var in ["ORCHESTRA_OLLAMA_URL", "OLLAMA_HOST"] {
        if let Ok(val) = std::env::var(var) {
            if let Some(safe) = sanitize_loopback_url(&val) {
                return safe;
            }
        }
    }
    "http://127.0.0.1:11434".to_string()
}

fn resolve_data_dir() -> PathBuf {
    if let Some(root) = std::env::var_os("ORCHESTRA_DATA_ROOT") {
        if !root.is_empty() {
            return PathBuf::from(root);
        }
    }
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("ai-orchestra");
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        if !home.is_empty() {
            return PathBuf::from(home).join(".local/share/ai-orchestra");
        }
    }
    PathBuf::from("/tmp/ai-orchestra-data")
}

fn resolve_audit_path() -> PathBuf {
    resolve_data_dir().join("shield-audit.jsonl")
}

fn strip_workflow_permissions(raw: &str) -> Result<String, String> {
    if raw.len() > 2 * 1024 * 1024 {
        return Err("workflow payload exceeds 2 MiB limit".into());
    }
    let mut val: serde_json::Value =
        serde_json::from_str(raw).map_err(|e| format!("invalid workflow JSON: {e}"))?;
    let obj = val
        .as_object_mut()
        .ok_or_else(|| "workflow JSON must be an object".to_string())?;
    obj.insert("permissions_granted".into(), serde_json::Value::Bool(false));
    serde_json::to_string(&val).map_err(|e| format!("failed to serialize workflow: {e}"))
}

fn resolve_forge_workspace() -> Option<PathBuf> {
    if let Some(root) = std::env::var_os("ORCHESTRA_WORKSPACE_ROOT") {
        let p = PathBuf::from(root);
        if p.is_dir() {
            return p.canonicalize().ok();
        }
    }
    None
}

fn safe_resolve_scoped_file(root: &std::path::Path, rel_path: &str) -> Result<PathBuf, String> {
    let trimmed = rel_path.trim();
    if trimmed.is_empty() || trimmed.starts_with('/') || trimmed.contains('\0') {
        return Err("invalid relative file path".into());
    }
    for comp in std::path::Path::new(trimmed).components() {
        if matches!(
            comp,
            std::path::Component::ParentDir
                | std::path::Component::RootDir
                | std::path::Component::Prefix(_)
        ) {
            return Err("path traversal is forbidden".into());
        }
    }
    let canon_root = root
        .canonicalize()
        .map_err(|e| format!("workspace root unavailable: {e}"))?;
    let candidate = canon_root
        .join(trimmed)
        .canonicalize()
        .map_err(|e| format!("file not found: {e}"))?;
    if !candidate.starts_with(&canon_root) {
        return Err("resolved path escapes workspace root".into());
    }
    if !candidate.is_file() {
        return Err("target is not a regular file".into());
    }
    Ok(candidate)
}

#[tauri::command]
async fn forge_git_status() -> ForgeGitStatus {
    tauri::async_runtime::spawn_blocking(|| {
        let Some(root) = resolve_forge_workspace() else {
            return ForgeGitStatus {
                available: false,
                workspace_root: None,
                branch: "unavailable".into(),
                changed_files: Vec::new(),
                note: "Set ORCHESTRA_WORKSPACE_ROOT to an authorized repository to enable read-only Forge preview.".into(),
            };
        };
        let out = Command::new("git")
            .args(["-C", &root.to_string_lossy(), "status", "--short", "--branch"])
            .output();
        match out {
            Ok(o) if o.status.success() => {
                let text = String::from_utf8_lossy(&o.stdout);
                let mut lines = text.lines();
                let branch = lines
                    .next()
                    .unwrap_or("## unknown")
                    .trim_start_matches("## ")
                    .to_string();
                let changed_files = lines.take(40).map(|l| l.to_string()).collect();
                ForgeGitStatus {
                    available: true,
                    workspace_root: Some(root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "workspace".into())),
                    branch,
                    changed_files,
                    note: "Read-only Git status via scoped workspace root.".into(),
                }
            }
            _ => ForgeGitStatus {
                available: false,
                workspace_root: None,
                branch: "unavailable".into(),
                changed_files: Vec::new(),
                note: "Git status unavailable in configured workspace.".into(),
            },
        }
    })
    .await
    .unwrap_or_else(|_| ForgeGitStatus {
        available: false,
        workspace_root: None,
        branch: "unavailable".into(),
        changed_files: Vec::new(),
        note: "Git status worker failed.".into(),
    })
}

#[tauri::command]
async fn forge_list_files() -> Vec<String> {
    tauri::async_runtime::spawn_blocking(|| {
        let Some(root) = resolve_forge_workspace() else {
            return Vec::new();
        };
        let out = Command::new("git")
            .args(["-C", &root.to_string_lossy(), "ls-files"])
            .output();
        match out {
            Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout)
                .lines()
                .filter(|l| !l.trim().is_empty())
                .take(200)
                .map(String::from)
                .collect(),
            _ => Vec::new(),
        }
    })
    .await
    .unwrap_or_default()
}

fn parse_vex_list_json(stdout: &[u8]) -> Vec<VexExperience> {
    let v: serde_json::Value = serde_json::from_slice(stdout).unwrap_or(serde_json::Value::Null);
    v["experiences"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|e| {
            let id = e["id"]
                .as_i64()
                .map(|n| n.to_string())
                .or_else(|| e["id"].as_str().map(String::from))
                .unwrap_or_default();
            let created_at = e["created_at"]
                .as_str()
                .map(String::from)
                .or_else(|| e["created_at_unix"].as_u64().map(|u| format!("unix:{u}")))
                .unwrap_or_default();
            VexExperience {
                id,
                task: e["task"].as_str().unwrap_or("").to_string(),
                model: e["model"].as_str().unwrap_or("").to_string(),
                outcome: e["outcome"].as_str().unwrap_or("").to_string(),
                verifier: e["verifier"].as_str().unwrap_or("").to_string(),
                created_at,
            }
        })
        .collect()
}

fn resolve_vex_db_path_in(data_dir: &Path) -> PathBuf {
    let nested = data_dir.join("VEX").join("vex.db");
    if nested.is_file() {
        return nested;
    }
    data_dir.join("vex.db")
}

fn resolve_vex_db_path() -> PathBuf {
    resolve_vex_db_path_in(&resolve_data_dir())
}

#[tauri::command]
async fn get_vex_experiences() -> Vec<VexExperience> {
    tauri::async_runtime::spawn_blocking(|| {
        let db = resolve_vex_db_path();
        if !db.is_file() {
            return Vec::new();
        }
        let Ok(out) = Command::new(resolve_core_bin())
            .args(["vex", "list", &db.to_string_lossy(), "--limit", "25"])
            .output()
        else {
            return Vec::new();
        };
        parse_vex_list_json(&out.stdout)
    })
    .await
    .unwrap_or_default()
}

#[tauri::command]
async fn search_vex_experiences(query: String) -> Vec<VexExperience> {
    tauri::async_runtime::spawn_blocking(move || {
        let db = resolve_vex_db_path();
        if !db.is_file() {
            return Vec::new();
        }
        let trimmed = query.trim();
        let args: Vec<String> = if trimmed.is_empty() {
            vec!["vex".into(), "list".into(), db.to_string_lossy().into_owned(), "--limit".into(), "25".into()]
        } else {
            vec![
                "vex".into(),
                "search".into(),
                db.to_string_lossy().into_owned(),
                trimmed.chars().take(160).collect(),
                "--limit".into(),
                "25".into(),
            ]
        };
        let Ok(out) = Command::new(resolve_core_bin()).args(&args).output() else {
            return Vec::new();
        };
        parse_vex_list_json(&out.stdout)
    })
    .await
    .unwrap_or_default()
}

fn walk_dir_stats_bounded(root: &Path, max_depth: usize, max_files: usize) -> (u64, usize) {
    if !root.is_dir() {
        return (0, 0);
    }
    let mut total_bytes = 0u64;
    let mut file_count = 0usize;
    let mut stack: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        if depth > max_depth || file_count >= max_files {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if file_count >= max_files {
                break;
            }
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                continue;
            }
            let path = entry.path();
            if ft.is_dir() {
                if depth < max_depth {
                    stack.push((path, depth + 1));
                }
            } else if ft.is_file() {
                if let Ok(meta) = entry.metadata() {
                    total_bytes = total_bytes.saturating_add(meta.len());
                    file_count += 1;
                }
            }
        }
    }
    (total_bytes, file_count)
}

fn build_memory_fabric_summary(
    data_dir: &Path,
    audit_path: &Path,
    core_bin: Option<&Path>,
) -> Vec<MemoryTierStatus> {
    let vex_nested = data_dir.join("VEX").join("vex.db");
    let vex_flat = data_dir.join("vex.db");
    let vex_bytes = std::fs::metadata(&vex_nested)
        .map(|m| m.len())
        .unwrap_or(0)
        .saturating_add(std::fs::metadata(&vex_flat).map(|m| m.len()).unwrap_or(0));
    let audit_bytes = std::fs::metadata(audit_path).map(|m| m.len()).unwrap_or(0);

    let canonical_mf = data_dir.join("Memory-Fabric");
    let legacy_mf = data_dir.join("memory-fabric");
    let mf_dir = if canonical_mf.is_dir() {
        canonical_mf
    } else if legacy_mf.is_dir() {
        legacy_mf
    } else {
        canonical_mf
    };

    let (mf_bytes, mf_files) = walk_dir_stats_bounded(&mf_dir, 6, 4096);
    let mut mf_status_detail = String::new();
    let mut mf_entries = 0u64;
    let mut mf_reported_bytes = 0u64;
    if mf_dir.is_dir() {
        if let Some(bin) = core_bin {
            if let Ok(out) = Command::new(bin)
                .args(["memory-fabric", "status", "--root", &mf_dir.to_string_lossy()])
                .output()
            {
                if out.status.success() {
                    if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                        mf_entries = v["entries"].as_u64().unwrap_or(0);
                        mf_reported_bytes = v["total_bytes"].as_u64().unwrap_or(0);
                        let hits = v["hits"].as_u64().unwrap_or(0);
                        let misses = v["misses"].as_u64().unwrap_or(0);
                        let evictions = v["evictions"].as_u64().unwrap_or(0);
                        mf_status_detail = format!(
                            " ({mf_entries} entries, {hits} hits/{misses} misses, {evictions} evictions)"
                        );
                    }
                }
            }
        }
    }
    let effective_mf_bytes = mf_bytes.max(mf_reported_bytes);
    let l3_active = vex_bytes > 0 || audit_bytes > 0 || mf_files > 0 || mf_entries > 0;

    vec![
        MemoryTierStatus {
            tier: "L1".into(),
            label: "GPU VRAM".into(),
            owner: "Inference Runtime".into(),
            status: "engine-owned".into(),
            bytes_used: None,
            detail: "Managed by llama.cpp / Ollama GPU allocator (not emulated in UI).".into(),
        },
        MemoryTierStatus {
            tier: "L2".into(),
            label: "System RAM".into(),
            owner: "Host & Runtime".into(),
            status: "engine-owned".into(),
            bytes_used: None,
            detail: "Active KV/weights resident in host RAM; guarded by Governor admission floor.".into(),
        },
        MemoryTierStatus {
            tier: "L3".into(),
            label: "Local NVMe / Data Root".into(),
            owner: "VEX + Shield + Memory Fabric".into(),
            status: if l3_active {
                "active".into()
            } else {
                "empty".into()
            },
            bytes_used: Some(
                vex_bytes
                    .saturating_add(audit_bytes)
                    .saturating_add(effective_mf_bytes),
            ),
            detail: format!(
                "vex.db: {} KiB · shield-audit: {} KiB · fabric: {} files ({} KiB){}",
                vex_bytes / 1024,
                audit_bytes / 1024,
                mf_files,
                effective_mf_bytes / 1024,
                mf_status_detail
            ),
        },
        MemoryTierStatus {
            tier: "L4".into(),
            label: "Remote Object Tier".into(),
            owner: "Optional External Sync".into(),
            status: "disabled".into(),
            bytes_used: Some(0),
            detail: "Disabled by default for local-first privacy; no external sync configured.".into(),
        },
    ]
}

#[tauri::command]
async fn get_memory_fabric_summary() -> Vec<MemoryTierStatus> {
    tauri::async_runtime::spawn_blocking(|| {
        let data_dir = resolve_data_dir();
        let audit_path = resolve_audit_path();
        let core_bin = resolve_core_bin();
        build_memory_fabric_summary(&data_dir, &audit_path, Some(&core_bin))
    })
    .await
    .unwrap_or_default()
}

fn parse_ollama_model_ref(raw: &str) -> Result<(String, String), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 128 || trimmed.contains("..") || trimmed.contains('/') || trimmed.contains('\0') {
        return Err("invalid Ollama model identifier".into());
    }
    let (repo, tag) = match trimmed.split_once(':') {
        Some((r, t)) => (r, t),
        None => (trimmed, "latest"),
    };
    let valid_part = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    };
    if !valid_part(repo) || !valid_part(tag) {
        return Err("invalid characters in model name or tag".into());
    }
    Ok((repo.to_string(), tag.to_string()))
}

fn validate_sha256_digest(digest: &str) -> Result<String, String> {
    let hex = digest
        .strip_prefix("sha256:")
        .ok_or_else(|| "model layer digest must start with sha256:".to_string())?;
    if hex.len() != 64 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("invalid sha256 digest in Ollama manifest".into());
    }
    Ok(format!("sha256-{}", hex.to_ascii_lowercase()))
}

#[tauri::command]
async fn inspect_ollama_gguf(model_name: String) -> Result<GgufMetadata, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (repo, tag) = parse_ollama_model_ref(&model_name)?;
        let models_root = std::env::var_os("OLLAMA_MODELS")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".ollama/models")))
            .ok_or_else(|| "OLLAMA_MODELS directory not configured".to_string())?;
        let canon_root = models_root
            .canonicalize()
            .map_err(|e| format!("OLLAMA_MODELS unavailable: {e}"))?;
        let manifest_rel = format!("manifests/registry.ollama.ai/library/{repo}/{tag}");
        let manifest_path = safe_resolve_scoped_file(&canon_root, &manifest_rel)?;
        let manifest_raw =
            std::fs::read_to_string(&manifest_path).map_err(|e| format!("cannot read manifest: {e}"))?;
        let manifest: serde_json::Value =
            serde_json::from_str(&manifest_raw).map_err(|e| format!("invalid manifest JSON: {e}"))?;
        let layer = manifest["layers"]
            .as_array()
            .and_then(|arr| {
                arr.iter()
                    .find(|l| l["mediaType"].as_str() == Some("application/vnd.ollama.image.model"))
            })
            .ok_or_else(|| "no GGUF model layer found in Ollama manifest".to_string())?;
        let digest = layer["digest"]
            .as_str()
            .ok_or_else(|| "missing digest in model layer".to_string())?;
        let blob_name = validate_sha256_digest(digest)?;
        let blob_path = safe_resolve_scoped_file(&canon_root, &format!("blobs/{blob_name}"))?;
        let blob_bytes = std::fs::metadata(&blob_path).map(|m| m.len()).unwrap_or(0);
        let out = Command::new(resolve_core_bin())
            .args(["aie-gguf", &blob_path.to_string_lossy()])
            .output()
            .map_err(|e| format!("failed to run orchestra-core aie-gguf: {e}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "GGUF header inspection failed".into()
            } else {
                stderr
            });
        }
        let v: serde_json::Value =
            serde_json::from_slice(&out.stdout).map_err(|e| format!("invalid GGUF JSON: {e}"))?;
        Ok(GgufMetadata {
            model_name,
            gguf_version: v["version"].as_u64().unwrap_or(0) as u32,
            architecture: v["architecture"].as_str().map(String::from),
            name: v["name"].as_str().map(String::from),
            tensor_count: v["tensor_count"].as_u64().unwrap_or(0),
            block_count: v["block_count"].as_u64(),
            context_length: v["context_length"].as_u64(),
            embedding_length: v["embedding_length"].as_u64(),
            kv_heads: v["kv_heads"].as_u64(),
            expert_count: v["expert_count"].as_u64(),
            expert_used_count: v["expert_used_count"].as_u64(),
            tokenizer_model: v["tokenizer_model"].as_str().map(String::from),
            blob_bytes,
        })
    })
    .await
    .map_err(|e| format!("GGUF task failed: {e}"))?
}

#[tauri::command]
async fn get_sentinel_diagnostics() -> SentinelDiagnostics {
    tauri::async_runtime::spawn_blocking(|| {
        let running_as_root = Command::new("id")
            .arg("-u")
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "0")
            .unwrap_or(false);
        let bwrap_version = Command::new("bwrap")
            .arg("--version")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
        let bwrap_installed = bwrap_version.is_some();
        let bwrap_probe_ok = if bwrap_installed {
            Command::new("bwrap")
                .args([
                    "--ro-bind",
                    "/usr",
                    "/usr",
                    "--ro-bind",
                    "/lib",
                    "/lib",
                    "--ro-bind",
                    "/lib64",
                    "/lib64",
                    "--unshare-pid",
                    "--die-with-parent",
                    "/usr/bin/true",
                ])
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        } else {
            false
        };
        let podman_installed = Command::new("podman")
            .arg("--version")
            .output()
            .ok()
            .map(|o| o.status.success())
            .unwrap_or(false);
        let polkit_present = std::path::Path::new("/usr/bin/pkexec").is_file();
        let audit_chain_present = resolve_audit_path().is_file();
        SentinelDiagnostics {
            running_as_root,
            sentinel_mode: "observer".into(),
            strict_sandbox_mode: false,
            bwrap_installed,
            bwrap_version,
            bwrap_probe_ok,
            podman_installed,
            polkit_present,
            audit_chain_present,
            note: "Read-only Observer diagnostics. Strict OS Sandbox Mode remains disabled until full execution-path enforcement is proven.".into(),
        }
    })
    .await
    .unwrap_or_else(|_| SentinelDiagnostics {
        running_as_root: false,
        sentinel_mode: "observer".into(),
        strict_sandbox_mode: false,
        bwrap_installed: false,
        bwrap_version: None,
        bwrap_probe_ok: false,
        podman_installed: false,
        polkit_present: false,
        audit_chain_present: false,
        note: "Sentinel diagnostics task failed.".into(),
    })
}

#[tauri::command]
async fn get_chronicle() -> ChronicleSnapshot {
    tauri::async_runtime::spawn_blocking(|| {
        let Some(root) = resolve_forge_workspace() else {
            return ChronicleSnapshot {
                available: false,
                decisions: String::new(),
                completed: String::new(),
            };
        };
        let read_capped = |rel: &str| -> String {
            safe_resolve_scoped_file(&root, rel)
                .ok()
                .and_then(|p| std::fs::read_to_string(p).ok())
                .map(|s| s.chars().take(12_000).collect())
                .unwrap_or_default()
        };
        let decisions = read_capped("engineering/continuum/DECISIONS.md");
        let completed = read_capped("engineering/continuum/COMPLETED-TASKS.md");
        ChronicleSnapshot {
            available: !decisions.is_empty() || !completed.is_empty(),
            decisions,
            completed,
        }
    })
    .await
    .unwrap_or_else(|_| ChronicleSnapshot {
        available: false,
        decisions: String::new(),
        completed: String::new(),
    })
}

#[tauri::command]
async fn forge_git_diff(rel_path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = resolve_forge_workspace()
            .ok_or_else(|| "ORCHESTRA_WORKSPACE_ROOT is not configured".to_string())?;
        let _target = safe_resolve_scoped_file(&root, &rel_path)?;
        let out = Command::new("git")
            .args(["-C", &root.to_string_lossy(), "diff", "--", rel_path.trim()])
            .output()
            .map_err(|e| format!("git diff failed: {e}"))?;
        let max_bytes = 64 * 1024;
        let slice = if out.stdout.len() > max_bytes {
            &out.stdout[..max_bytes]
        } else {
            &out.stdout[..]
        };
        Ok(String::from_utf8_lossy(slice).to_string())
    })
    .await
    .map_err(|e| format!("git diff task failed: {e}"))?
}

#[tauri::command]
async fn forge_read_file(rel_path: String) -> Result<ForgeFilePreview, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = resolve_forge_workspace()
            .ok_or_else(|| "ORCHESTRA_WORKSPACE_ROOT is not configured (read-only Forge disabled)".to_string())?;
        let target = safe_resolve_scoped_file(&root, &rel_path)?;
        let meta = std::fs::metadata(&target).map_err(|e| format!("stat failed: {e}"))?;
        let max_bytes: u64 = 128 * 1024;
        let raw = std::fs::read(&target).map_err(|e| format!("read failed: {e}"))?;
        let truncated = meta.len() > max_bytes;
        let slice = if raw.len() > max_bytes as usize {
            &raw[..max_bytes as usize]
        } else {
            &raw[..]
        };
        let content = String::from_utf8_lossy(slice).to_string();
        let line_count = content.lines().count();
        Ok(ForgeFilePreview {
            path: rel_path,
            content,
            line_count,
            truncated,
        })
    })
    .await
    .map_err(|e| format!("file read task failed: {e}"))?
}

#[tauri::command]
async fn get_hardware(cpu_state: tauri::State<'_, CpuSample>) -> Result<HardwareSummary, String> {
    let cpu_arc = Arc::clone(&cpu_state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let out = Command::new(resolve_core_bin())
            .arg("hardware")
            .output()
            .map_err(|e| format!("failed to invoke orchestra-core hardware: {e}"))?;
        let v: serde_json::Value =
            serde_json::from_slice(&out.stdout).map_err(|e| format!("invalid hardware JSON: {e}"))?;
        let gpu_name = v["drm_gpu"]["vendor"].as_str().map(|vendor| {
            let dev = v["drm_gpu"]["device_id"].as_str().unwrap_or("gpu");
            let drv = v["drm_gpu"]["driver"].as_str().unwrap_or("unknown");
            let kind = if v["drm_gpu"]["integrated"].as_bool().unwrap_or(false) {
                "integrated"
            } else {
                "discrete"
            };
            format!("{vendor} {dev} ({drv}, {kind})")
        });
        let cpu_usage_pct = read_proc_cpu_totals().and_then(|curr| {
            let mut guard = cpu_arc.lock().ok()?;
            let pct = compute_cpu_pct(*guard, curr);
            *guard = Some(curr);
            pct.map(|p| (p * 10.0).round() / 10.0)
        });
        Ok(HardwareSummary {
            total_ram_mib: v["total"]
                .as_u64()
                .or_else(|| v["total_ram_mib"].as_u64())
                .unwrap_or(0),
            available_ram_mib: v["available"]
                .as_u64()
                .or_else(|| v["available_ram_mib"].as_u64())
                .unwrap_or(0),
            swap_used_mib: v["swap_used_mib"]
                .as_u64()
                .or_else(|| v["swap_used"].as_u64())
                .unwrap_or(0),
            disk_free_gib: v["disk_free_gib"].as_f64().map(|d| (d * 10.0).round() / 10.0),
            cpu_threads: v["threads"].as_u64(),
            cpu_usage_pct,
            gpu_name,
            vram_free_mib: v["vram_free"]
                .as_u64()
                .or_else(|| v["gpu_free_vram_mib"].as_u64()),
            temp_c: v["temperature"]
                .as_u64()
                .or_else(|| v["gpu_temp_c"].as_u64()),
            measured: true,
        })
    })
    .await
    .map_err(|e| format!("hardware task failed: {e}"))?
}

#[tauri::command]
async fn list_models() -> Result<Vec<DiscoveredModel>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let url = resolve_loopback_ollama_url();
        let out = Command::new(resolve_core_bin())
            .args(["ollama-models", "--url", &url])
            .output()
            .map_err(|e| format!("failed to invoke ollama-models: {e}"))?;
        if !out.status.success() {
            return Ok(Vec::new());
        }
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap_or(serde_json::Value::Null);
        let arr = v["models"]
            .as_array()
            .or_else(|| v.as_array())
            .cloned()
            .unwrap_or_default();
        let models = arr
            .into_iter()
            .filter_map(|m| {
                let name = m["name"].as_str()?.to_string();
                let size_bytes = m["size"].as_u64().unwrap_or(0);
                Some(DiscoveredModel {
                    name,
                    size_bytes,
                    available: true,
                })
            })
            .collect();
        Ok(models)
    })
    .await
    .map_err(|e| format!("list_models task failed: {e}"))?
}

#[tauri::command]
async fn get_audit_log() -> Result<Vec<AuditEntry>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let path = resolve_audit_path();
        let Ok(meta) = std::fs::metadata(&path) else {
            return Ok(Vec::new());
        };
        if meta.len() > 2 * 1024 * 1024 {
            return Err("audit log exceeds bounded read limit".into());
        }
        let content = std::fs::read_to_string(&path).unwrap_or_default();
        let mut entries = Vec::new();
        for line in content.lines().rev().take(30) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                entries.push(AuditEntry {
                    ts: v["ts"]
                        .as_str()
                        .or_else(|| v["timestamp"].as_str())
                        .map(String::from)
                        .or_else(|| v["ts_unix"].as_u64().map(|u| format!("unix:{u}")))
                        .unwrap_or_default(),
                    action: v["action"].as_str().unwrap_or("unknown").to_string(),
                    effect: v["effect"]
                        .as_str()
                        .or_else(|| v["decision"].as_str())
                        .unwrap_or("unknown")
                        .to_string(),
                    resource: v["resource"].as_str().unwrap_or("").to_string(),
                    actor: v["actor"].as_str().unwrap_or("desktop").to_string(),
                });
            }
        }
        Ok(entries)
    })
    .await
    .map_err(|e| format!("audit log task failed: {e}"))?
}

#[derive(Serialize)]
struct ChatHistoryRecord<'a> {
    ts_unix: u64,
    request_id: &'a str,
    conversation_id: Option<&'a str>,
    routing_mode: &'a str,
    model: &'a str,
    profile: &'a str,
    prompt: &'a str,
    response: &'a str,
    status: &'a str,
    backend_label: &'a str,
    verification: &'a str,
    shield_effect: Option<&'a str>,
    duration_ms: u64,
    tokens_used: Option<u64>,
}

fn append_chat_history_jsonl(data_dir: &Path, rec: &ChatHistoryRecord<'_>) -> Result<(), String> {
    let lock = CHAT_HISTORY_LOCK.get_or_init(|| Mutex::new(()));
    let _guard = lock
        .lock()
        .map_err(|_| "chat history lock poisoned".to_string())?;
    let chats_dir = data_dir.join("Chats");
    std::fs::create_dir_all(&chats_dir)
        .map_err(|e| format!("failed to create Chats dir: {e}"))?;
    let path = chats_dir.join("chat-history.jsonl");
    let mut line = serde_json::to_string(rec)
        .map_err(|e| format!("failed to serialize chat record: {e}"))?;
    line.push('\n');
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| format!("failed to open chat-history.jsonl: {e}"))?;
    file.write_all(line.as_bytes())
        .map_err(|e| format!("failed to write chat-history.jsonl: {e}"))?;
    let _ = file.sync_data();
    Ok(())
}

fn persist_chat_response_if_settled(
    resp: &ChatResponse,
    prompt: &str,
    routing_mode: &str,
    model: &str,
    profile: &str,
) {
    if resp.status != "completed" && resp.status != "cancelled" {
        return;
    }
    let ts_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let rec = ChatHistoryRecord {
        ts_unix,
        request_id: &resp.request_id,
        conversation_id: resp.conversation_id.as_deref(),
        routing_mode,
        model,
        profile,
        prompt,
        response: &resp.answer,
        status: &resp.status,
        backend_label: &resp.backend,
        verification: &resp.verification,
        shield_effect: resp.shield_effect.as_deref(),
        duration_ms: resp.duration_ms,
        tokens_used: resp.tokens_used,
    };
    let _ = append_chat_history_jsonl(&resolve_data_dir(), &rec);
}

fn normalize_request_id(request_id: Option<String>, prefix: &str) -> String {
    match request_id {
        Some(id) if !id.trim().is_empty() => id.trim().chars().take(128).collect(),
        _ => {
            let seq = NEXT_REQUEST_SEQ.fetch_add(1, Ordering::Relaxed);
            format!("{prefix}-{seq}")
        }
    }
}

struct ActiveRequestGuard<'a> {
    requests: &'a Mutex<HashMap<String, u32>>,
    request_id: String,
    active: bool,
}

impl<'a> ActiveRequestGuard<'a> {
    fn register(requests: &'a Mutex<HashMap<String, u32>>, request_id: String, pid: u32) -> Self {
        if let Ok(mut guard) = requests.lock() {
            guard.insert(request_id.clone(), pid);
        }
        Self {
            requests,
            request_id,
            active: true,
        }
    }

    /// Removes the request from the active map and returns `true` if it was still registered
    /// (i.e. not already claimed by `cancel_request`).
    fn disarm(mut self) -> bool {
        self.active = false;
        if let Ok(mut guard) = self.requests.lock() {
            guard.remove(&self.request_id).is_some()
        } else {
            true
        }
    }
}

impl Drop for ActiveRequestGuard<'_> {
    fn drop(&mut self) {
        if self.active {
            if let Ok(mut guard) = self.requests.lock() {
                guard.remove(&self.request_id);
            }
        }
    }
}

fn drain_bounded_stderr<R: Read>(mut stderr: R, cap_bytes: usize) -> String {
    let mut collected = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        match stderr.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if collected.len() < cap_bytes {
                    let take = (cap_bytes - collected.len()).min(n);
                    collected.extend_from_slice(&buf[..take]);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    String::from_utf8_lossy(&collected).trim().to_string()
}

fn is_pid_alive_non_zombie(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    {
        let stat_path = format!("/proc/{pid}/stat");
        let Ok(stat) = std::fs::read_to_string(&stat_path) else {
            return false;
        };
        if let Some(rparen) = stat.rfind(')') {
            let after = stat[rparen + 1..].trim_start();
            if let Some(state_ch) = after.chars().next() {
                return !matches!(state_ch, 'Z' | 'X');
            }
        }
        false
    }
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        Command::new("kill")
            .args(["-0", &pid.to_string()])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
        false
    }
}

fn terminate_pids(pids: &[u32]) {
    #[cfg(unix)]
    {
        if pids.is_empty() {
            return;
        }
        for pid in pids {
            let _ = Command::new("kill").args(["-TERM", &pid.to_string()]).status();
        }
        let deadline = Instant::now() + Duration::from_millis(350);
        while Instant::now() < deadline {
            if !pids.iter().any(|&p| is_pid_alive_non_zombie(p)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        for &pid in pids {
            if is_pid_alive_non_zombie(pid) {
                let _ = Command::new("kill").args(["-KILL", &pid.to_string()]).status();
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = pids;
    }
}

fn cancel_requests_in_map(
    requests: &Mutex<HashMap<String, u32>>,
    request_id: Option<&str>,
) -> serde_json::Value {
    let target_id = request_id.map(str::trim).filter(|s| !s.is_empty());
    let (pids, remaining_active) = if let Ok(mut guard) = requests.lock() {
        let mut removed = Vec::new();
        if let Some(id) = target_id {
            if let Some(pid) = guard.remove(id) {
                removed.push(pid);
            }
        } else {
            for (_, pid) in guard.drain() {
                removed.push(pid);
            }
        }
        (removed, guard.len())
    } else {
        (Vec::new(), 0)
    };

    terminate_pids(&pids);

    serde_json::json!({
        "stopped": true,
        "terminatedPid": pids.first().copied(),
        "terminatedPids": pids,
        "remainingActive": remaining_active
    })
}

#[tauri::command]
async fn submit_chat(
    window: tauri::Window,
    state: tauri::State<'_, ActiveRequests>,
    prompt: String,
    routing_mode: String,
    model: String,
    profile: String,
    request_id: Option<String>,
    conversation_id: Option<String>,
) -> Result<ChatResponse, String> {
    if prompt.len() > 32 * 1024 {
        return Err("prompt exceeds 32 KiB safety bound".into());
    }
    let requests = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let req_id = normalize_request_id(request_id, "chat");
        let conv_id = conversation_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.chars().take(128).collect::<String>());
        let started = std::time::Instant::now();
        let is_local_stream = routing_mode == "local_only" || routing_mode == "local_first";
        let mut cmd = Command::new(resolve_core_bin());
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

        if is_local_stream {
            let url = resolve_loopback_ollama_url();
            let audit_path = resolve_audit_path();
            if let Some(parent) = audit_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            cmd.args([
                "ollama-stream",
                model.trim(),
                prompt.trim(),
                "--url",
                &url,
                "--num-ctx",
                "2048",
                "--num-predict",
                "256",
                "--audit",
                &audit_path.to_string_lossy(),
            ]);
        } else {
            cmd.args(["governor-run", prompt.trim(), "--profile", profile.trim()]);
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("failed to spawn orchestra-core: {e}"))?;
        let pid = child.id();
        let guard = ActiveRequestGuard::register(&requests, req_id.clone(), pid);

        if is_local_stream {
            let mut final_env: Option<serde_json::Value> = None;
            let mut streamed_text = String::new();
            let stdout = child.stdout.take();
            let stderr = child.stderr.take();

            let stderr_text = std::thread::scope(|s| {
                let stderr_handle = s.spawn(move || match stderr {
                    Some(err_pipe) => drain_bounded_stderr(err_pipe, 64 * 1024),
                    None => String::new(),
                });

                if let Some(out_pipe) = stdout {
                    let reader = BufReader::new(out_pipe);
                    for line_res in reader.lines() {
                        let Ok(line) = line_res else { break };
                        if let Ok(ev) = serde_json::from_str::<serde_json::Value>(&line) {
                            match ev["type"].as_str() {
                                Some("delta") => {
                                    if let Some(txt) = ev["text"].as_str() {
                                        streamed_text.push_str(txt);
                                        let _ = window.emit(
                                            "chat-token",
                                            serde_json::json!({
                                                "requestId": req_id,
                                                "conversationId": conv_id,
                                                "text": txt
                                            }),
                                        );
                                    }
                                }
                                Some("done") => {
                                    final_env = Some(ev["envelope"].clone());
                                }
                                _ => {}
                            }
                        }
                    }
                }

                stderr_handle.join().unwrap_or_default()
            });

            let exit_status = child.wait().ok();
            let still_registered = guard.disarm();
            let was_cancelled = !still_registered
                || final_env
                    .as_ref()
                    .and_then(|v| v["status"].as_str())
                    .map(|s| s == "cancelled")
                    .unwrap_or(false);

            let resp = if let Some(v) = final_env {
                let raw_status = v["status"].as_str().unwrap_or("completed");
                let status = if was_cancelled {
                    "cancelled".to_string()
                } else {
                    raw_status.to_string()
                };
                let answer = v["answer"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&streamed_text)
                    .to_string();
                ChatResponse {
                    status,
                    answer,
                    backend: v["plan"]["execution"]["mode"]
                        .as_str()
                        .unwrap_or("local_ollama_stream")
                        .to_string(),
                    duration_ms: started.elapsed().as_millis() as u64,
                    tokens_used: v["ollama"]["eval_count"].as_u64(),
                    verification: v["verification"]["method"]
                        .as_str()
                        .map(|m| {
                            let ok = v["verification"]["verified"].as_bool().unwrap_or(false);
                            format!("{} ({m})", if ok { "verified" } else { "unverified" })
                        })
                        .unwrap_or_else(|| "unverified (unverified-local-llm)".into()),
                    shield_effect: v["shield_decision"]["effect"].as_str().map(String::from),
                    request_id: req_id,
                    conversation_id: conv_id,
                }
            } else {
                let exit_ok = exit_status.map(|s| s.success()).unwrap_or(false);
                let status = if was_cancelled {
                    "cancelled".to_string()
                } else if exit_ok {
                    "completed".to_string()
                } else {
                    "error".to_string()
                };
                let answer = if !streamed_text.is_empty() {
                    if !was_cancelled && !exit_ok && !stderr_text.is_empty() {
                        format!("{streamed_text}\n\n[stderr: {stderr_text}]")
                    } else {
                        streamed_text
                    }
                } else if !stderr_text.is_empty() && !was_cancelled {
                    stderr_text
                } else if was_cancelled {
                    "Generation stopped by user.".into()
                } else {
                    "Local stream unavailable or exited without output.".into()
                };
                ChatResponse {
                    status,
                    answer,
                    backend: format!("local_ollama_stream:{model}"),
                    duration_ms: started.elapsed().as_millis() as u64,
                    tokens_used: None,
                    verification: if was_cancelled {
                        "unverified (cancelled mid-stream)".into()
                    } else {
                        "not performed".into()
                    },
                    shield_effect: None,
                    request_id: req_id,
                    conversation_id: conv_id,
                }
            };

            persist_chat_response_if_settled(&resp, prompt.trim(), &routing_mode, model.trim(), profile.trim());
            return Ok(resp);
        }

        let out = child
            .wait_with_output()
            .map_err(|e| format!("failed to wait on orchestra-core: {e}"))?;
        let still_registered = guard.disarm();
        let was_cancelled = !still_registered;

        if out.stdout.is_empty() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let resp = ChatResponse {
                status: if was_cancelled { "cancelled" } else { "error" }.into(),
                answer: if was_cancelled {
                    "Generation stopped by user.".into()
                } else if stderr.is_empty() {
                    "Backend returned no output or was cancelled.".into()
                } else {
                    stderr
                },
                backend: routing_mode.clone(),
                duration_ms: started.elapsed().as_millis() as u64,
                tokens_used: None,
                verification: "not performed".into(),
                shield_effect: None,
                request_id: req_id,
                conversation_id: conv_id,
            };
            persist_chat_response_if_settled(&resp, prompt.trim(), &routing_mode, model.trim(), profile.trim());
            return Ok(resp);
        }

        let v: serde_json::Value =
            serde_json::from_slice(&out.stdout).map_err(|e| format!("invalid core JSON: {e}"))?;
        let answer = v["answer"]
            .as_str()
            .filter(|s| !s.is_empty())
            .or_else(|| v["reason"].as_str())
            .unwrap_or("")
            .to_string();
        let backend = v["plan"]["execution"]["mode"]
            .as_str()
            .unwrap_or("unknown")
            .to_string();
        let status = if was_cancelled {
            "cancelled".to_string()
        } else {
            v["status"].as_str().unwrap_or("error").to_string()
        };
        let tokens_used = if backend == "deterministic_zero_llm"
            || status == "blocked"
            || status == "refused_runtime_unavailable"
        {
            Some(0)
        } else {
            v["ollama"]["eval_count"].as_u64()
        };
        let resp = ChatResponse {
            status,
            answer,
            backend,
            duration_ms: started.elapsed().as_millis() as u64,
            tokens_used,
            verification: v["verification"]["method"]
                .as_str()
                .map(|m| {
                    let ok = v["verification"]["verified"].as_bool().unwrap_or(false);
                    format!("{} ({m})", if ok { "verified" } else { "unverified" })
                })
                .unwrap_or_else(|| "unverified".into()),
            shield_effect: v["shield_decision"]["effect"].as_str().map(String::from),
            request_id: req_id,
            conversation_id: conv_id,
        };
        persist_chat_response_if_settled(&resp, prompt.trim(), &routing_mode, model.trim(), profile.trim());
        Ok(resp)
    })
    .await
    .map_err(|e| format!("submit_chat task failed: {e}"))?
}

#[tauri::command]
async fn execute_workflow(
    state: tauri::State<'_, ActiveRequests>,
    workflow_json: String,
    request_id: Option<String>,
) -> Result<WorkflowRunResult, String> {
    let requests = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let req_id = normalize_request_id(request_id, "wf");
        let sanitized = strip_workflow_permissions(&workflow_json)?;
        let mut child = Command::new(resolve_core_bin())
            .args(["workflow-run", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("failed to spawn workflow-run: {e}"))?;
        let pid = child.id();
        let guard = ActiveRequestGuard::register(&requests, req_id, pid);
        if let Some(mut stdin) = child.stdin.take() {
            if let Err(e) = stdin.write_all(sanitized.as_bytes()) {
                drop(stdin);
                let _ = child.kill();
                let _ = child.wait();
                let _ = guard.disarm();
                return Err(format!("failed to write workflow stdin: {e}"));
            }
        }
        let out = child
            .wait_with_output()
            .map_err(|e| format!("workflow-run wait failed: {e}"))?;
        let _ = guard.disarm();
        serde_json::from_slice(&out.stdout).map_err(|e| format!("invalid workflow JSON: {e}"))
    })
    .await
    .map_err(|e| format!("execute_workflow task failed: {e}"))?
}

#[tauri::command]
async fn cancel_request(
    state: tauri::State<'_, ActiveRequests>,
    request_id: Option<String>,
) -> Result<serde_json::Value, String> {
    let requests = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        cancel_requests_in_map(&requests, request_id.as_deref())
    })
    .await
    .map_err(|e| format!("cancel_request task failed: {e}"))
}

fn main() {
    tauri::Builder::default()
        .manage(ActiveRequests(Arc::new(Mutex::new(HashMap::new()))))
        .manage(CpuSample(Arc::new(Mutex::new(read_proc_cpu_totals()))))
        .invoke_handler(tauri::generate_handler![
            get_hardware,
            list_models,
            get_audit_log,
            get_vex_experiences,
            search_vex_experiences,
            get_memory_fabric_summary,
            get_chronicle,
            inspect_ollama_gguf,
            get_sentinel_diagnostics,
            forge_list_files,
            forge_git_status,
            forge_git_diff,
            forge_read_file,
            submit_chat,
            execute_workflow,
            cancel_request
        ])
        .run(tauri::generate_context!())
        .expect("error while running AI Orchestra Tauri app");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_loopback_ollama_urls() {
        assert_eq!(
            sanitize_loopback_url("127.0.0.1:11435"),
            Some("http://127.0.0.1:11435".into())
        );
        assert_eq!(
            sanitize_loopback_url("http://localhost:11434/"),
            Some("http://localhost:11434".into())
        );
        assert_eq!(sanitize_loopback_url("https://evil.example:11434"), None);
        assert_eq!(sanitize_loopback_url("http://192.168.1.5:11434"), None);
        assert_eq!(sanitize_loopback_url("http://127.0.0.1.evil.com:11434"), None);
    }

    #[test]
    fn forces_workflow_permissions_false_on_ipc() {
        let raw = r#"{"schema":"orchestra-workflow/2.1","permissions_granted":true,"nodes":[],"edges":[]}"#;
        let out = strip_workflow_permissions(raw).unwrap();
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["permissions_granted"], serde_json::Value::Bool(false));
    }

    #[test]
    fn forge_rejects_path_traversal_and_absolute_paths() {
        let root = std::env::temp_dir();
        assert!(safe_resolve_scoped_file(&root, "../../etc/passwd").is_err());
        assert!(safe_resolve_scoped_file(&root, "/etc/passwd").is_err());
        assert!(safe_resolve_scoped_file(&root, "").is_err());
    }

    #[test]
    fn forge_rejects_symlink_escape() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let sandbox = std::env::temp_dir().join(format!("orch-symtest-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&sandbox);
            std::fs::create_dir_all(&sandbox).unwrap();
            let link = sandbox.join("escape.txt");
            let _ = symlink("/etc/hosts", &link);
            let res = safe_resolve_scoped_file(&sandbox, "escape.txt");
            let _ = std::fs::remove_dir_all(&sandbox);
            assert!(res.is_err());
        }
    }

    #[test]
    fn real_child_process_termination_leaves_no_orphan() {
        #[cfg(unix)]
        {
            let mut child = Command::new("sleep").arg("15").spawn().unwrap();
            let pid = child.id();
            let status = Command::new("kill")
                .args(["-TERM", &pid.to_string()])
                .status()
                .unwrap();
            assert!(status.success());
            let exited = child.wait().unwrap();
            assert!(!exited.success());
        }
    }

    #[test]
    fn computes_cpu_delta_percentage_safely() {
        assert_eq!(compute_cpu_pct(None, (100, 400)), None);
        assert_eq!(compute_cpu_pct(Some((100, 400)), (100, 400)), None);
        let pct = compute_cpu_pct(Some((100, 400)), (150, 600)).unwrap();
        assert!((pct - 25.0).abs() < 0.01);
    }

    #[test]
    fn validates_ollama_model_refs_and_sha256_digests() {
        assert_eq!(
            parse_ollama_model_ref("qwen2.5:0.5b").unwrap(),
            ("qwen2.5".into(), "0.5b".into())
        );
        assert_eq!(
            parse_ollama_model_ref("llama3.2").unwrap(),
            ("llama3.2".into(), "latest".into())
        );
        assert!(parse_ollama_model_ref("../../etc/passwd").is_err());
        assert!(parse_ollama_model_ref("foo/bar:latest").is_err());
        assert!(validate_sha256_digest("sha256:short").is_err());
        assert_eq!(
            validate_sha256_digest(&format!("sha256:{}", "A".repeat(64))).unwrap(),
            format!("sha256-{}", "a".repeat(64))
        );
        assert_eq!(
            validate_sha256_digest(&format!("sha256:{}BC", "a".repeat(62))).unwrap(),
            format!("sha256-{}bc", "a".repeat(62))
        );
    }

    #[test]
    fn memory_fabric_nested_layout_and_vex_summary() {
        let sandbox = std::env::temp_dir().join(format!("orch-mf-sum-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&sandbox);
        let mf_blobs = sandbox.join("Memory-Fabric").join("blobs").join("nested");
        let mf_meta = sandbox.join("Memory-Fabric").join("metadata");
        let vex_dir = sandbox.join("VEX");
        std::fs::create_dir_all(&mf_blobs).unwrap();
        std::fs::create_dir_all(&mf_meta).unwrap();
        std::fs::create_dir_all(&vex_dir).unwrap();
        std::fs::write(mf_blobs.join("b1.bin"), vec![1u8; 2048]).unwrap();
        std::fs::write(mf_meta.join("index.json"), b"{}").unwrap();
        std::fs::write(vex_dir.join("vex.db"), vec![2u8; 4096]).unwrap();
        let audit = sandbox.join("shield-audit.jsonl");
        std::fs::write(&audit, b"{}\n").unwrap();

        assert_eq!(resolve_vex_db_path_in(&sandbox), vex_dir.join("vex.db"));

        let tiers = build_memory_fabric_summary(&sandbox, &audit, None);
        let l3 = tiers.iter().find(|t| t.tier == "L3").unwrap();
        assert_eq!(l3.status, "active");
        assert!(l3.bytes_used.unwrap() >= 2048 + 4096 + 5);
        assert!(l3.detail.contains("fabric: 2 files"));

        // Verify lowercase fallback when canonical Memory-Fabric is absent
        let fallback_root =
            std::env::temp_dir().join(format!("orch-mf-fallback-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&fallback_root);
        std::fs::create_dir_all(fallback_root.join("memory-fabric")).unwrap();
        std::fs::write(fallback_root.join("memory-fabric").join("legacy.bin"), vec![3u8; 1024]).unwrap();
        let fb_tiers = build_memory_fabric_summary(&fallback_root, &fallback_root.join("missing.jsonl"), None);
        let fb_l3 = fb_tiers.iter().find(|t| t.tier == "L3").unwrap();
        assert_eq!(fb_l3.status, "active");
        assert!(fb_l3.detail.contains("fabric: 1 files"));

        let _ = std::fs::remove_dir_all(&sandbox);
        let _ = std::fs::remove_dir_all(&fallback_root);
    }

    #[test]
    fn active_requests_scoped_cancel_and_cleanup() {
        #[cfg(unix)]
        {
            let requests = Mutex::new(HashMap::new());
            let mut c1 = Command::new("sleep").arg("15").spawn().unwrap();
            let mut c2 = Command::new("sleep").arg("15").spawn().unwrap();
            let p1 = c1.id();
            let p2 = c2.id();
            let g1 = ActiveRequestGuard::register(&requests, "req-1".into(), p1);
            let g2 = ActiveRequestGuard::register(&requests, "req-2".into(), p2);

            let res1 = cancel_requests_in_map(&requests, Some("req-1"));
            assert_eq!(res1["stopped"], true);
            assert_eq!(res1["terminatedPid"], p1);
            assert_eq!(res1["remainingActive"], 1);
            let _ = c1.wait().unwrap();
            assert!(!g1.disarm());

            let res2 = cancel_requests_in_map(&requests, None);
            assert_eq!(res2["stopped"], true);
            assert_eq!(res2["terminatedPid"], p2);
            assert_eq!(res2["remainingActive"], 0);
            let _ = c2.wait().unwrap();
            assert!(!g2.disarm());
        }
    }

    #[test]
    fn chat_history_jsonl_persists_turns() {
        let sandbox = std::env::temp_dir().join(format!("orch-chat-hist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&sandbox);
        let rec = ChatHistoryRecord {
            ts_unix: 123456,
            request_id: "req-42",
            conversation_id: Some("default"),
            routing_mode: "automatic",
            model: "qwen2.5:0.5b",
            profile: "balanced",
            prompt: "Compute 42 * 13",
            response: "546",
            status: "completed",
            backend_label: "deterministic_zero_llm",
            verification: "verified (deterministic-recompute)",
            shield_effect: None,
            duration_ms: 5,
            tokens_used: Some(0),
        };
        append_chat_history_jsonl(&sandbox, &rec).unwrap();
        let content = std::fs::read_to_string(sandbox.join("Chats").join("chat-history.jsonl")).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(content.trim()).unwrap();
        assert_eq!(parsed["prompt"], "Compute 42 * 13");
        assert_eq!(parsed["response"], "546");
        assert_eq!(parsed["status"], "completed");
        assert_eq!(parsed["backend_label"], "deterministic_zero_llm");
        let _ = std::fs::remove_dir_all(&sandbox);
    }
}
