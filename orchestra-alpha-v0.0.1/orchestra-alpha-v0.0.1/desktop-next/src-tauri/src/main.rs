// SPDX-License-Identifier: Apache-2.0
//! Narrow typed Tauri 2 IPC bridge calling the existing `orchestra-core` binary.
//! Security invariants:
//! - NO generic `execute_shell` command.
//! - NO arbitrary filesystem read/write commands.
//! - Frontend-supplied permission flags are never trusted; `permissions_granted` is forced false.
//! - Local Ollama endpoints are strictly restricted to loopback addresses.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use tauri::Emitter;

struct ActiveChild(Mutex<Option<u32>>);
struct CpuSample(Mutex<Option<(u64, u64)>>);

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
    tokens_used: u64,
    verification: String,
    shield_effect: Option<String>,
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

fn resolve_audit_path() -> PathBuf {
    if let Some(root) = std::env::var_os("ORCHESTRA_DATA_ROOT") {
        return PathBuf::from(root).join("shield-audit.jsonl");
    }
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(xdg)
            .join("ai-orchestra")
            .join("shield-audit.jsonl");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home)
            .join(".local/share/ai-orchestra/shield-audit.jsonl");
    }
    PathBuf::from("/tmp/ai-orchestra-shield-audit.jsonl")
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
fn forge_git_status() -> ForgeGitStatus {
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
}

#[tauri::command]
fn forge_list_files() -> Vec<String> {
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
}

#[tauri::command]
fn get_vex_experiences() -> Vec<VexExperience> {
    let db = resolve_audit_path()
        .parent()
        .map(|p| p.join("vex.db"))
        .unwrap_or_else(|| PathBuf::from("/tmp/vex.db"));
    if !db.is_file() {
        return Vec::new();
    }
    let Ok(out) = Command::new(resolve_core_bin())
        .args(["vex", "list", &db.to_string_lossy(), "--limit", "25"])
        .output()
    else {
        return Vec::new();
    };
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap_or(serde_json::Value::Null);
    v["experiences"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|e| VexExperience {
            id: e["id"].as_str().or_else(|| e["id"].as_i64().map(|_| "")).unwrap_or("").to_string(),
            task: e["task"].as_str().unwrap_or("").to_string(),
            model: e["model"].as_str().unwrap_or("").to_string(),
            outcome: e["outcome"].as_str().unwrap_or("").to_string(),
            verifier: e["verifier"].as_str().unwrap_or("").to_string(),
            created_at: e["created_at"].as_str().unwrap_or("").to_string(),
        })
        .collect()
}

#[tauri::command]
fn get_chronicle() -> ChronicleSnapshot {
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
}

#[tauri::command]
fn forge_git_diff(rel_path: String) -> Result<String, String> {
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
}

#[tauri::command]
fn forge_read_file(rel_path: String) -> Result<ForgeFilePreview, String> {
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
}

#[tauri::command]
fn get_hardware(cpu_state: tauri::State<'_, CpuSample>) -> Result<HardwareSummary, String> {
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
        let mut guard = cpu_state.0.lock().ok()?;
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
}

#[tauri::command]
fn list_models() -> Result<Vec<DiscoveredModel>, String> {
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
}

#[tauri::command]
fn get_audit_log() -> Result<Vec<AuditEntry>, String> {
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
}

#[tauri::command]
fn submit_chat(
    window: tauri::Window,
    state: tauri::State<'_, ActiveChild>,
    prompt: String,
    routing_mode: String,
    model: String,
    profile: String,
) -> Result<ChatResponse, String> {
    if prompt.len() > 32 * 1024 {
        return Err("prompt exceeds 32 KiB safety bound".into());
    }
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
    if let Ok(mut guard) = state.0.lock() {
        *guard = Some(pid);
    }

    if is_local_stream {
        let mut final_env: Option<serde_json::Value> = None;
        let mut streamed_text = String::new();
        if let Some(stdout) = child.stdout.take() {
            let reader = BufReader::new(stdout);
            for line_res in reader.lines() {
                let Ok(line) = line_res else { break };
                if let Ok(ev) = serde_json::from_str::<serde_json::Value>(&line) {
                    match ev["type"].as_str() {
                        Some("delta") => {
                            if let Some(txt) = ev["text"].as_str() {
                                streamed_text.push_str(txt);
                                let _ = window.emit(
                                    "chat-token",
                                    serde_json::json!({ "text": txt }),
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
        let status = child.wait().ok();
        if let Ok(mut guard) = state.0.lock() {
            if *guard == Some(pid) {
                *guard = None;
            }
        }
        if let Some(v) = final_env {
            let answer = v["answer"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(&streamed_text)
                .to_string();
            return Ok(ChatResponse {
                status: v["status"].as_str().unwrap_or("completed").to_string(),
                answer,
                backend: v["plan"]["execution"]["mode"]
                    .as_str()
                    .unwrap_or("local_ollama_stream")
                    .to_string(),
                duration_ms: started.elapsed().as_millis() as u64,
                tokens_used: v["ollama"]["eval_count"].as_u64().unwrap_or(0),
                verification: v["verification"]["method"]
                    .as_str()
                    .map(|m| {
                        let ok = v["verification"]["verified"].as_bool().unwrap_or(false);
                        format!("{} ({m})", if ok { "verified" } else { "unverified" })
                    })
                    .unwrap_or_else(|| "unverified (unverified-local-llm)".into()),
                shield_effect: v["shield_decision"]["effect"].as_str().map(String::from),
            });
        }
        return Ok(ChatResponse {
            status: if status.map(|s| s.success()).unwrap_or(false) {
                "completed".into()
            } else {
                "error".into()
            },
            answer: if streamed_text.is_empty() {
                "Local stream cancelled or backend unavailable.".into()
            } else {
                streamed_text
            },
            backend: format!("local_ollama_stream:{model}"),
            duration_ms: started.elapsed().as_millis() as u64,
            tokens_used: 0,
            verification: "not performed".into(),
            shield_effect: None,
        });
    }

    let out = child
        .wait_with_output()
        .map_err(|e| format!("failed to wait on orchestra-core: {e}"))?;

    if let Ok(mut guard) = state.0.lock() {
        if *guard == Some(pid) {
            *guard = None;
        }
    }

    if out.stdout.is_empty() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Ok(ChatResponse {
            status: "error".into(),
            answer: if stderr.is_empty() {
                "Backend returned no output or was cancelled.".into()
            } else {
                stderr
            },
            backend: routing_mode,
            duration_ms: started.elapsed().as_millis() as u64,
            tokens_used: 0,
            verification: "not performed".into(),
            shield_effect: None,
        });
    }

    let v: serde_json::Value =
        serde_json::from_slice(&out.stdout).map_err(|e| format!("invalid core JSON: {e}"))?;
    let answer = v["answer"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| v["reason"].as_str())
        .unwrap_or("")
        .to_string();
    Ok(ChatResponse {
        status: v["status"].as_str().unwrap_or("error").to_string(),
        answer,
        backend: v["plan"]["execution"]["mode"]
            .as_str()
            .unwrap_or("unknown")
            .to_string(),
        duration_ms: started.elapsed().as_millis() as u64,
        tokens_used: v["ollama"]["eval_count"].as_u64().unwrap_or(0),
        verification: v["verification"]["method"]
            .as_str()
            .map(|m| {
                let ok = v["verification"]["verified"].as_bool().unwrap_or(false);
                format!("{} ({m})", if ok { "verified" } else { "unverified" })
            })
            .unwrap_or_else(|| "unverified".into()),
        shield_effect: v["shield_decision"]["effect"].as_str().map(String::from),
    })
}

#[tauri::command]
fn execute_workflow(
    state: tauri::State<'_, ActiveChild>,
    workflow_json: String,
) -> Result<WorkflowRunResult, String> {
    let sanitized = strip_workflow_permissions(&workflow_json)?;
    let mut child = Command::new(resolve_core_bin())
        .args(["workflow-run", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("failed to spawn workflow-run: {e}"))?;
    let pid = child.id();
    if let Ok(mut guard) = state.0.lock() {
        *guard = Some(pid);
    }
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(sanitized.as_bytes())
            .map_err(|e| format!("failed to write workflow stdin: {e}"))?;
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("workflow-run wait failed: {e}"))?;
    if let Ok(mut guard) = state.0.lock() {
        if *guard == Some(pid) {
            *guard = None;
        }
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("invalid workflow JSON: {e}"))
}

#[tauri::command]
fn cancel_request(state: tauri::State<'_, ActiveChild>) -> serde_json::Value {
    let mut killed_pid: Option<u32> = None;
    if let Ok(mut guard) = state.0.lock() {
        if let Some(pid) = guard.take() {
            #[cfg(unix)]
            {
                let _ = Command::new("kill").args(["-TERM", &pid.to_string()]).status();
            }
            killed_pid = Some(pid);
        }
    }
    serde_json::json!({ "stopped": true, "terminatedPid": killed_pid })
}

fn main() {
    tauri::Builder::default()
        .manage(ActiveChild(Mutex::new(None)))
        .manage(CpuSample(Mutex::new(read_proc_cpu_totals())))
        .invoke_handler(tauri::generate_handler![
            get_hardware,
            list_models,
            get_audit_log,
            get_vex_experiences,
            get_chronicle,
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
}
