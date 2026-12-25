// SPDX-License-Identifier: Apache-2.0
//! Narrow typed Tauri 2 IPC bridge calling the existing `orchestra-core` binary.
//! Security invariants:
//! - NO generic `execute_shell` command.
//! - NO arbitrary filesystem read/write commands.
//! - Frontend-supplied permission flags are never trusted; `permissions_granted` is forced false.
//! - Local Ollama endpoints are strictly restricted to loopback addresses.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod forge_fs;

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
struct ApprovalTokens(Arc<Mutex<HashMap<String, (String, String)>>>);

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
    #[serde(default)]
    valid: Option<bool>,
    #[serde(default)]
    cancelled: Option<bool>,
    #[serde(default)]
    timed_out: Option<bool>,
    #[serde(default)]
    workflow_id: Option<String>,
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
    strategy: Option<String>,
    evidence: Option<String>,
    tokens: Option<u64>,
    latency_ms: Option<u64>,
    prev_hash: Option<String>,
    entry_hash: Option<String>,
    status: Option<String>,
    status_reason: Option<String>,
    project_id: Option<String>,
    supersedes_id: Option<serde_json::Value>,
    revision: Option<u64>,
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
    head_dim: Option<u64>,
    expert_count: Option<u64>,
    expert_used_count: Option<u64>,
    tokenizer_model: Option<String>,
    file_type_id: Option<u64>,
    file_type: Option<String>,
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
    matrix: Vec<serde_json::Value>,
    note: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProcessChildTelemetry {
    pid: u32,
    name: String,
    rss_mib: Option<f64>,
    pss_mib: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProcessTelemetry {
    root_pid: u32,
    process_count: usize,
    rss_mib: Option<f64>,
    pss_mib: Option<f64>,
    children: Vec<ProcessChildTelemetry>,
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
    if trimmed.is_empty()
        || trimmed
            .bytes()
            .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
    {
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
    if rest.contains('@') || rest.contains('?') || rest.contains('#') || rest.contains('\\') {
        return None;
    }
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, ""),
    };
    if !path.is_empty() && path != "/" {
        return None;
    }
    let (host, port_opt) = if let Some(after_bracket) = authority.strip_prefix('[') {
        let end_bracket = after_bracket.find(']')?;
        let ipv6_host = &after_bracket[..end_bracket];
        let tail = &after_bracket[end_bracket + 1..];
        let port = if tail.is_empty() {
            None
        } else {
            Some(tail.strip_prefix(':')?)
        };
        (ipv6_host, port)
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (authority, None),
        }
    };
    if let Some(p) = port_opt {
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        if p.parse::<u16>().map_or(true, |n| n == 0) {
            return None;
        }
    }
    if matches!(
        host.to_ascii_lowercase().as_str(),
        "127.0.0.1" | "localhost" | "::1"
    ) {
        Some(format!("http://{authority}"))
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

fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (hv, delta) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *hv = hv.wrapping_add(delta);
        }
    }
    let mut out = String::with_capacity(64);
    for word in h {
        use std::fmt::Write as _;
        let _ = write!(out, "{word:08x}");
    }
    out
}

fn is_forbidden_forge_credential_rel_path(trimmed: &str) -> Option<&'static str> {
    let norm = trimmed.replace('\\', "/");
    let lower = norm.to_ascii_lowercase();
    let parts: Vec<&str> = lower.split('/').filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        return Some("empty path");
    }
    if parts
        .iter()
        .any(|&p| matches!(p, ".ssh" | ".aws" | ".gnupg"))
    {
        return Some("access inside .ssh, .aws, or .gnupg is hard-denied by Shield");
    }
    if let Some(file_name) = parts.last() {
        if file_name.starts_with(".env") {
            return Some(".env* files are hard-denied by Shield");
        }
        if matches!(
            *file_name,
            "id_rsa"
                | "id_ed25519"
                | "id_ecdsa"
                | "id_dsa"
                | ".netrc"
                | ".npmrc"
                | "credentials.json"
                | ".credentials"
                | "secrets.json"
                | "secrets.yml"
                | "secrets.yaml"
        ) || file_name.starts_with("id_rsa.")
            || file_name.starts_with("id_ed25519.")
            || file_name.starts_with("id_ecdsa.")
            || file_name.starts_with("id_dsa.")
            || file_name.ends_with(".pem")
            || file_name.ends_with(".key")
            || file_name.ends_with(".p12")
            || file_name.ends_with(".pfx")
            || file_name.ends_with(".jks")
            || file_name.ends_with(".keystore")
        {
            return Some("key/credential files are hard-denied by Shield");
        }
    }
    None
}

fn is_forbidden_forge_write_rel_path(trimmed: &str) -> Option<&'static str> {
    let norm = trimmed.replace('\\', "/");
    if norm.starts_with('-') {
        return Some("path cannot start with '-'");
    }
    let lower = norm.to_ascii_lowercase();
    let parts: Vec<&str> = lower.split('/').filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        return Some("empty path");
    }
    if parts.contains(&".git") {
        return Some("writes inside .git are hard-denied by Shield");
    }
    if let Some(reason) = is_forbidden_forge_credential_rel_path(trimmed) {
        return Some(reason);
    }
    if lower == "agents.md" || lower.ends_with("/agents.md") {
        return Some("AGENTS.md is strictly excluded from Forge writes");
    }
    if lower == "desktop/data/shield-audit.jsonl"
        || lower.ends_with("/shield-audit.jsonl")
        || lower == "shield-audit.jsonl"
    {
        return Some("shield-audit.jsonl is strictly excluded from Forge writes");
    }
    None
}

fn safe_resolve_scoped_write_path(root: &Path, rel_path: &str) -> Result<PathBuf, String> {
    let trimmed = rel_path.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('/')
        || trimmed.contains('\0')
        || trimmed.contains('\\')
    {
        return Err("invalid relative file path".into());
    }
    for comp in Path::new(trimmed).components() {
        if matches!(
            comp,
            std::path::Component::ParentDir
                | std::path::Component::RootDir
                | std::path::Component::Prefix(_)
        ) {
            return Err("path traversal is forbidden".into());
        }
    }
    if let Some(reason) = is_forbidden_forge_write_rel_path(trimmed) {
        return Err(reason.into());
    }
    let canon_root = root
        .canonicalize()
        .map_err(|e| format!("workspace root unavailable: {e}"))?;

    // Check every existing prefix component for symlinks before descending.
    let mut probe = canon_root.clone();
    let mut rel_parts: Vec<std::ffi::OsString> = Vec::new();
    for comp in Path::new(trimmed).components() {
        if let std::path::Component::Normal(seg) = comp {
            rel_parts.push(seg.to_os_string());
        }
    }
    if rel_parts.is_empty() {
        return Err("invalid relative file path".into());
    }
    for (idx, seg) in rel_parts.iter().enumerate() {
        probe.push(seg);
        match std::fs::symlink_metadata(&probe) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    return Err("symlink components are forbidden in Forge write paths".into());
                }
                if idx + 1 < rel_parts.len() && !meta.is_dir() {
                    return Err("intermediate path component is not a directory".into());
                }
                if idx + 1 == rel_parts.len() && meta.is_dir() {
                    return Err("target path is a directory".into());
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            Err(e) => return Err(format!("cannot inspect target path: {e}")),
        }
    }

    let joined = canon_root.join(trimmed);
    if joined.exists() {
        let canon_target = joined
            .canonicalize()
            .map_err(|e| format!("cannot resolve target path: {e}"))?;
        if !canon_target.starts_with(&canon_root) {
            return Err("resolved write path escapes workspace root".into());
        }
        return Ok(canon_target);
    }

    // New file: canonicalize nearest existing ancestor directory and verify containment.
    let mut ancestor = joined.parent().unwrap_or(&canon_root);
    let mut tail: Vec<std::ffi::OsString> = vec![joined
        .file_name()
        .ok_or_else(|| "missing file name".to_string())?
        .to_os_string()];
    while !ancestor.exists() {
        if let Some(name) = ancestor.file_name() {
            tail.push(name.to_os_string());
        }
        ancestor = ancestor
            .parent()
            .ok_or_else(|| "resolved write path escapes workspace root".to_string())?;
    }
    let canon_anc = ancestor
        .canonicalize()
        .map_err(|e| format!("parent directory unavailable: {e}"))?;
    if !canon_anc.starts_with(&canon_root) {
        return Err("resolved parent directory escapes workspace root".into());
    }
    let mut out = canon_anc;
    for seg in tail.into_iter().rev() {
        out.push(seg);
    }
    if !out.starts_with(&canon_root) {
        return Err("resolved write path escapes workspace root".into());
    }
    Ok(out)
}

fn resolve_shield_store_path() -> PathBuf {
    resolve_data_dir()
        .join("Audit")
        .join("shield-approvals.json")
}

fn resolve_memory_fabric_dir(data_dir: &Path) -> PathBuf {
    let canonical_mf = data_dir.join("Memory-Fabric");
    let legacy_mf = data_dir.join("memory-fabric");
    if canonical_mf.is_dir() {
        canonical_mf
    } else if legacy_mf.is_dir() {
        legacy_mf
    } else {
        canonical_mf
    }
}

fn safe_resolve_scoped_file(root: &std::path::Path, rel_path: &str) -> Result<PathBuf, String> {
    let trimmed = rel_path.trim();
    if trimmed.is_empty() || trimmed.starts_with('/') || trimmed.contains('\0') {
        return Err("invalid relative file path".into());
    }
    // SEC-03: Apply credential-path restrictions consistently to ALL scoped Forge operations
    // (reads, diffs, writes) before touching the filesystem.
    if let Some(reason) = is_forbidden_forge_credential_rel_path(trimmed) {
        return Err(reason.into());
    }
    let canon_root = root
        .canonicalize()
        .map_err(|e| format!("workspace root unavailable: {e}"))?;
    // SEC-03: Walk every component cumulatively from canon_root so nested symlinked parent
    // directories (e.g. `a/b/c.txt` where `a` is a symlink) are caught reliably.
    let mut cur = canon_root.clone();
    for comp in std::path::Path::new(trimmed).components() {
        match comp {
            std::path::Component::Normal(seg) => {
                cur.push(seg);
                if std::fs::symlink_metadata(&cur)
                    .map(|m| m.file_type().is_symlink())
                    .unwrap_or(false)
                {
                    return Err("symlink components are forbidden in Forge paths".into());
                }
            }
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir
            | std::path::Component::RootDir
            | std::path::Component::Prefix(_) => {
                return Err("path traversal is forbidden".into());
            }
        }
    }
    let candidate = cur
        .canonicalize()
        .map_err(|e| format!("file not found: {e}"))?;
    if !candidate.starts_with(&canon_root) {
        return Err("resolved path escapes workspace root".into());
    }
    let rel_stem = Path::new(trimmed)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let cand_stem = candidate
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    if rel_stem != cand_stem {
        return Err("resolved path stem differs from requested path (symlink redirect)".into());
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
                strategy: e["strategy"].as_str().map(String::from),
                evidence: e["evidence"].as_str().map(String::from),
                tokens: e["tokens"].as_u64(),
                latency_ms: e["latency_ms"].as_u64(),
                prev_hash: e["prev_hash"].as_str().map(String::from),
                entry_hash: e["entry_hash"].as_str().map(String::from),
                status: e["status"].as_str().map(String::from),
                status_reason: e["status_reason"].as_str().map(String::from),
                project_id: e["project_id"].as_str().map(String::from),
                supersedes_id: if e["supersedes_id"].is_null() {
                    None
                } else {
                    Some(e["supersedes_id"].clone())
                },
                revision: e["revision"].as_u64(),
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
async fn search_vex_experiences(
    query: String,
    outcome: Option<String>,
    model: Option<String>,
    project_id: Option<String>,
    limit: Option<u32>,
) -> Vec<VexExperience> {
    tauri::async_runtime::spawn_blocking(move || {
        let db = resolve_vex_db_path();
        if !db.is_file() {
            return Vec::new();
        }
        let trimmed = query.trim();
        let lim = limit.unwrap_or(25).clamp(1, 200).to_string();
        let mut args: Vec<String> = if trimmed.is_empty() {
            vec![
                "vex".into(),
                "list".into(),
                db.to_string_lossy().into_owned(),
                "--limit".into(),
                lim,
            ]
        } else {
            vec![
                "vex".into(),
                "search".into(),
                db.to_string_lossy().into_owned(),
                trimmed.chars().take(160).collect(),
                "--limit".into(),
                lim,
            ]
        };
        if let Some(o) = outcome
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "all")
        {
            args.push("--outcome".into());
            args.push(o.into());
        }
        if let Some(m) = model
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "all")
        {
            args.push("--model".into());
            args.push(m.into());
        }
        if let Some(p) = project_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "all")
        {
            args.push("--project".into());
            args.push(p.into());
        }
        let Ok(out) = Command::new(resolve_core_bin()).args(&args).output() else {
            return Vec::new();
        };
        parse_vex_list_json(&out.stdout)
    })
    .await
    .unwrap_or_default()
}

#[tauri::command]
async fn get_vex_stats() -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let db = resolve_vex_db_path();
        if !db.is_file() {
            return Err("VEX database not initialized yet".into());
        }
        let out = Command::new(resolve_core_bin())
            .args(["vex", "stats", &db.to_string_lossy()])
            .output()
            .map_err(|e| format!("failed to run vex stats: {e}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "vex stats failed".into()
            } else {
                stderr
            });
        }
        serde_json::from_slice(&out.stdout).map_err(|e| format!("invalid vex stats JSON: {e}"))
    })
    .await
    .map_err(|e| format!("get_vex_stats task failed: {e}"))?
}

#[tauri::command]
async fn evict_memory_fabric() -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let data_dir = resolve_data_dir();
        let mf_dir = resolve_memory_fabric_dir(&data_dir);
        let out = Command::new(resolve_core_bin())
            .args([
                "memory-fabric",
                "evict",
                "--root",
                &mf_dir.to_string_lossy(),
            ])
            .output()
            .map_err(|e| format!("failed to run memory-fabric evict: {e}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "memory-fabric evict failed".into()
            } else {
                stderr
            });
        }
        serde_json::from_slice(&out.stdout)
            .map_err(|e| format!("invalid memory-fabric evict JSON: {e}"))
    })
    .await
    .map_err(|e| format!("evict_memory_fabric task failed: {e}"))?
}

#[tauri::command]
async fn verify_memory_fabric() -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let data_dir = resolve_data_dir();
        let mf_dir = resolve_memory_fabric_dir(&data_dir);
        let out = Command::new(resolve_core_bin())
            .args([
                "memory-fabric",
                "verify",
                "--root",
                &mf_dir.to_string_lossy(),
            ])
            .output()
            .map_err(|e| format!("failed to run memory-fabric verify: {e}"))?;
        if out.stdout.is_empty() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "memory-fabric verify produced no output".into()
            } else {
                stderr
            });
        }
        serde_json::from_slice(&out.stdout)
            .map_err(|e| format!("invalid memory-fabric verify JSON: {e}"))
    })
    .await
    .map_err(|e| format!("verify_memory_fabric task failed: {e}"))?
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
                .args([
                    "memory-fabric",
                    "status",
                    "--root",
                    &mf_dir.to_string_lossy(),
                ])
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
            detail: "Active KV/weights resident in host RAM; guarded by Governor admission floor."
                .into(),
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
            detail: "Disabled by default for local-first privacy; no external sync configured."
                .into(),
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
    if trimmed.is_empty()
        || trimmed.len() > 128
        || trimmed.contains("..")
        || trimmed.contains('/')
        || trimmed.contains('\0')
    {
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
        let manifest_raw = std::fs::read_to_string(&manifest_path)
            .map_err(|e| format!("cannot read manifest: {e}"))?;
        let manifest: serde_json::Value = serde_json::from_str(&manifest_raw)
            .map_err(|e| format!("invalid manifest JSON: {e}"))?;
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
            head_dim: v["head_dim"].as_u64(),
            expert_count: v["expert_count"].as_u64(),
            expert_used_count: v["expert_used_count"].as_u64(),
            tokenizer_model: v["tokenizer_model"].as_str().map(String::from),
            file_type_id: v["file_type_id"].as_u64(),
            file_type: v["file_type"].as_str().map(String::from),
            blob_bytes,
        })
    })
    .await
    .map_err(|e| format!("GGUF task failed: {e}"))?
}

#[tauri::command]
async fn compute_aie_plan(req: serde_json::Value) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let payload = serde_json::to_string(&req)
            .map_err(|e| format!("failed to serialize aie-plan request: {e}"))?;
        if payload.len() > 256 * 1024 {
            return Err("aie-plan request exceeds 256 KiB limit".into());
        }
        let mut child = Command::new(resolve_core_bin())
            .args(["aie-plan", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("failed to spawn orchestra-core aie-plan: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            if let Err(e) = stdin.write_all(payload.as_bytes()) {
                drop(stdin);
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("failed to write aie-plan stdin: {e}"));
            }
        }
        let out = child
            .wait_with_output()
            .map_err(|e| format!("aie-plan wait failed: {e}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "aie-plan failed".into()
            } else {
                stderr
            });
        }
        serde_json::from_slice(&out.stdout).map_err(|e| format!("invalid aie-plan JSON: {e}"))
    })
    .await
    .map_err(|e| format!("compute_aie_plan task failed: {e}"))?
}

#[tauri::command]
async fn build_relay_handoff(req: serde_json::Value) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let payload = serde_json::to_string(&req)
            .map_err(|e| format!("failed to serialize relay-handoff request: {e}"))?;
        if payload.len() > 256 * 1024 {
            return Err("relay-handoff request exceeds 256 KiB limit".into());
        }
        let mut child = Command::new(resolve_core_bin())
            .args(["relay-handoff", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("failed to spawn orchestra-core relay-handoff: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            if let Err(e) = stdin.write_all(payload.as_bytes()) {
                drop(stdin);
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("failed to write relay-handoff stdin: {e}"));
            }
        }
        let out = child
            .wait_with_output()
            .map_err(|e| format!("relay-handoff wait failed: {e}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "relay-handoff failed".into()
            } else {
                stderr
            });
        }
        serde_json::from_slice(&out.stdout).map_err(|e| format!("invalid relay-handoff JSON: {e}"))
    })
    .await
    .map_err(|e| format!("build_relay_handoff task failed: {e}"))?
}

#[tauri::command]
async fn get_sentinel_diagnostics() -> SentinelDiagnostics {
    tauri::async_runtime::spawn_blocking(|| {
        let audit_path = resolve_audit_path();
        if let Ok(out) = Command::new(resolve_core_bin())
            .args(["sentinel", "diagnostics", "--audit", &audit_path.to_string_lossy()])
            .output()
        {
            if out.status.success() {
                if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                    return SentinelDiagnostics {
                        running_as_root: v["running_as_root"].as_bool().unwrap_or(false),
                        sentinel_mode: v["sentinel_mode"]
                            .as_str()
                            .unwrap_or("observer")
                            .to_string(),
                        strict_sandbox_mode: false,
                        bwrap_installed: v["bwrap_installed"].as_bool().unwrap_or(false),
                        bwrap_version: v["bwrap_version"].as_str().map(String::from),
                        bwrap_probe_ok: v["bwrap_probe_ok"].as_bool().unwrap_or(false),
                        podman_installed: v["podman_installed"].as_bool().unwrap_or(false),
                        polkit_present: v["polkit_present"].as_bool().unwrap_or(false),
                        audit_chain_present: v["audit_chain_present"].as_bool().unwrap_or(false),
                        matrix: v["matrix"].as_array().cloned().unwrap_or_default(),
                        note: v["note"]
                            .as_str()
                            .unwrap_or("Read-only Observer diagnostics.")
                            .to_string(),
                    };
                }
            }
        }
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
        let audit_chain_present = audit_path.is_file();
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
            matrix: Vec::new(),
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
        matrix: Vec::new(),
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

fn read_scoped_forge_file(root: &Path, rel_path: &str) -> Result<ForgeFilePreview, String> {
    let trimmed = rel_path.trim();
    if let Some(reason) = is_forbidden_forge_credential_rel_path(trimmed) {
        return Err(reason.into());
    }
    let max_bytes: u64 = 128 * 1024;
    // SEC-03: Race-resistant descriptor-relative O_NOFOLLOW bounded read.
    let (raw, truncated) = forge_fs::read_file_bounded_no_follow(root, trimmed, max_bytes)?;
    let content = String::from_utf8_lossy(&raw).to_string();
    let line_count = content.lines().count();
    Ok(ForgeFilePreview {
        path: rel_path.to_string(),
        content,
        line_count,
        truncated,
    })
}

#[tauri::command]
async fn forge_read_file(rel_path: String) -> Result<ForgeFilePreview, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = resolve_forge_workspace().ok_or_else(|| {
            "ORCHESTRA_WORKSPACE_ROOT is not configured (read-only Forge disabled)".to_string()
        })?;
        read_scoped_forge_file(&root, &rel_path)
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
        let v: serde_json::Value = serde_json::from_slice(&out.stdout)
            .map_err(|e| format!("invalid hardware JSON: {e}"))?;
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
            disk_free_gib: v["disk_free_gib"]
                .as_f64()
                .map(|d| (d * 10.0).round() / 10.0),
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
        let v: serde_json::Value =
            serde_json::from_slice(&out.stdout).unwrap_or(serde_json::Value::Null);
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
        use std::io::{Read as _, Seek as _, SeekFrom};
        let path = resolve_audit_path();
        let Ok(mut file) = std::fs::File::open(&path) else {
            return Ok(Vec::new());
        };
        // RUN-07: Bounded tail read (last 256 KiB) so large audit logs never cause
        // permanent UI failure or unbounded memory allocation.
        let file_len = file
            .seek(SeekFrom::End(0))
            .map_err(|e| format!("audit log seek failed: {e}"))?;
        let tail_window: u64 = 256 * 1024;
        let start_pos = file_len.saturating_sub(tail_window);
        file.seek(SeekFrom::Start(start_pos))
            .map_err(|e| format!("audit log tail seek failed: {e}"))?;
        let mut buf = Vec::new();
        file.read_to_end(&mut buf)
            .map_err(|e| format!("audit log tail read failed: {e}"))?;
        let raw = String::from_utf8_lossy(&buf);
        let content = if start_pos > 0 {
            raw.find('\n').map(|i| &raw[i + 1..]).unwrap_or("")
        } else {
            raw.as_ref()
        };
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
    std::fs::create_dir_all(&chats_dir).map_err(|e| format!("failed to create Chats dir: {e}"))?;
    let path = chats_dir.join("chat-history.jsonl");
    let mut line =
        serde_json::to_string(rec).map_err(|e| format!("failed to serialize chat record: {e}"))?;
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

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct TerminationSummary {
    supported: bool,
    stopped: bool,
    terminated: Vec<u32>,
    already_exited: Vec<u32>,
    failed: Vec<u32>,
    unsupported: Vec<u32>,
}

/// RUN-06: Terminates tracked PIDs and reports honest per-PID outcomes.
/// Never reports `stopped = true` on unsupported platforms when PIDs remain un-terminated.
fn terminate_pids(pids: &[u32]) -> TerminationSummary {
    #[cfg(unix)]
    {
        let mut summary = TerminationSummary {
            supported: true,
            stopped: true,
            ..Default::default()
        };
        if pids.is_empty() {
            return summary;
        }
        let mut live = Vec::new();
        for &pid in pids {
            if is_pid_alive_non_zombie(pid) {
                live.push(pid);
            } else {
                summary.already_exited.push(pid);
            }
        }
        for &pid in &live {
            let _ = Command::new("kill")
                .args(["-TERM", &pid.to_string()])
                .status();
        }
        let deadline = Instant::now() + Duration::from_millis(350);
        while Instant::now() < deadline {
            if !live.iter().any(|&p| is_pid_alive_non_zombie(p)) {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let mut needed_kill = false;
        for &pid in &live {
            if is_pid_alive_non_zombie(pid) {
                needed_kill = true;
                let _ = Command::new("kill")
                    .args(["-KILL", &pid.to_string()])
                    .status();
            }
        }
        if needed_kill {
            std::thread::sleep(Duration::from_millis(25));
        }
        for &pid in &live {
            if is_pid_alive_non_zombie(pid) {
                summary.failed.push(pid);
            } else {
                summary.terminated.push(pid);
            }
        }
        summary.stopped = summary.failed.is_empty() && summary.unsupported.is_empty();
        summary
    }
    #[cfg(not(unix))]
    {
        TerminationSummary {
            supported: false,
            stopped: pids.is_empty(),
            terminated: Vec::new(),
            already_exited: Vec::new(),
            failed: Vec::new(),
            unsupported: pids.to_vec(),
        }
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

    let summary = terminate_pids(&pids);

    serde_json::json!({
        "stopped": summary.stopped,
        "supported": summary.supported,
        "terminatedPid": summary.terminated.first().copied().or_else(|| pids.first().copied()),
        "terminatedPids": pids,
        "termination": summary,
        "remainingActive": remaining_active
    })
}

#[tauri::command]
#[allow(clippy::too_many_arguments)] // Tauri IPC argument list is part of the JS contract.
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

            persist_chat_response_if_settled(
                &resp,
                prompt.trim(),
                &routing_mode,
                model.trim(),
                profile.trim(),
            );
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
            persist_chat_response_if_settled(
                &resp,
                prompt.trim(),
                &routing_mode,
                model.trim(),
                profile.trim(),
            );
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
        persist_chat_response_if_settled(
            &resp,
            prompt.trim(),
            &routing_mode,
            model.trim(),
            profile.trim(),
        );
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
    deadline_ms: Option<u64>,
    approval_token: Option<String>,
) -> Result<WorkflowRunResult, String> {
    let requests = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let req_id = normalize_request_id(request_id, "wf");
        let sanitized = strip_workflow_permissions(&workflow_json)?;
        let mut args: Vec<String> = vec!["workflow-run".into(), "-".into()];
        if let Some(d) = deadline_ms {
            args.push("--deadline-ms".into());
            args.push(d.to_string());
        }
        if let Some(tok) = approval_token
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            args.push("--approval-token".into());
            args.push(tok.to_string());
        }
        let mut child = Command::new(resolve_core_bin())
            .args(&args)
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
        if out.stdout.is_empty() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "workflow-run produced no output".into()
            } else {
                stderr
            });
        }
        serde_json::from_slice(&out.stdout).map_err(|e| format!("invalid workflow JSON: {e}"))
    })
    .await
    .map_err(|e| format!("execute_workflow task failed: {e}"))?
}

fn read_pid_rss_pss_mib(pid: u32) -> (Option<f64>, Option<f64>) {
    #[cfg(target_os = "linux")]
    {
        let mut pss_kib: Option<u64> = None;
        let mut rss_kib: Option<u64> = None;
        if let Ok(smaps) = std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup")) {
            for line in smaps.lines() {
                if let Some(rest) = line.strip_prefix("Pss:") {
                    if let Some(num) = rest
                        .split_whitespace()
                        .next()
                        .and_then(|s| s.parse::<u64>().ok())
                    {
                        pss_kib = Some(num);
                    }
                } else if let Some(rest) = line.strip_prefix("Rss:") {
                    if let Some(num) = rest
                        .split_whitespace()
                        .next()
                        .and_then(|s| s.parse::<u64>().ok())
                    {
                        rss_kib = Some(num);
                    }
                }
            }
        }
        if rss_kib.is_none() {
            if let Ok(statm) = std::fs::read_to_string(format!("/proc/{pid}/statm")) {
                if let Some(pages) = statm
                    .split_whitespace()
                    .nth(1)
                    .and_then(|s| s.parse::<u64>().ok())
                {
                    // Standard Linux 4 KiB pages fallback when smaps_rollup is unavailable
                    rss_kib = Some(pages.saturating_mul(4));
                }
            }
        }
        let to_mib = |kib: Option<u64>| kib.map(|k| ((k as f64 / 1024.0) * 10.0).round() / 10.0);
        (to_mib(rss_kib), to_mib(pss_kib))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = pid;
        (None, None)
    }
}

fn parse_proc_cmdline_basename(raw: &[u8]) -> Option<String> {
    let first_arg = raw.split(|&b| b == 0).next()?;
    if first_arg.is_empty() {
        return None;
    }
    let arg_str = String::from_utf8_lossy(first_arg);
    let trimmed = arg_str.trim();
    if trimmed.is_empty() {
        return None;
    }
    let base = Path::new(trimmed)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| trimmed.to_string());
    if base.is_empty() {
        None
    } else {
        Some(base)
    }
}

fn read_proc_name_and_ppid(pid: u32) -> Option<(String, Option<u32>)> {
    #[cfg(target_os = "linux")]
    {
        let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
        let mut status_name = String::new();
        let mut ppid: Option<u32> = None;
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("Name:") {
                status_name = rest.trim().to_string();
            } else if let Some(rest) = line.strip_prefix("PPid:") {
                ppid = rest.trim().parse::<u32>().ok();
            }
        }
        let cmdline_name = std::fs::read(format!("/proc/{pid}/cmdline"))
            .ok()
            .and_then(|raw| parse_proc_cmdline_basename(&raw));
        let name = cmdline_name
            .or_else(|| (!status_name.is_empty()).then_some(status_name))
            .or_else(|| {
                std::fs::read_to_string(format!("/proc/{pid}/comm"))
                    .ok()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or_else(|| "unknown".into());
        Some((name, ppid))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = pid;
        None
    }
}

fn collect_process_telemetry_for_root(root_pid: u32, extra_child_pids: &[u32]) -> ProcessTelemetry {
    let mut seen_pids: std::collections::BTreeSet<u32> = std::collections::BTreeSet::new();
    let mut children = Vec::new();
    let (root_rss, root_pss) = read_pid_rss_pss_mib(root_pid);
    let root_name = read_proc_name_and_ppid(root_pid)
        .map(|(n, _)| n)
        .unwrap_or_else(|| "ai-orchestra-tauri".into());
    seen_pids.insert(root_pid);
    children.push(ProcessChildTelemetry {
        pid: root_pid,
        name: root_name,
        rss_mib: root_rss,
        pss_mib: root_pss,
    });

    #[cfg(target_os = "linux")]
    if let Ok(entries) = std::fs::read_dir("/proc") {
        let mut discovered: Vec<(u32, String)> = Vec::new();
        for entry in entries.flatten().take(4096) {
            let fname = entry.file_name();
            let Ok(pid) = fname.to_string_lossy().parse::<u32>() else {
                continue;
            };
            if pid == root_pid || seen_pids.contains(&pid) {
                continue;
            }
            if let Some((name, Some(ppid))) = read_proc_name_and_ppid(pid) {
                if ppid == root_pid {
                    discovered.push((pid, name));
                }
            }
        }
        discovered.sort_by_key(|(p, _)| *p);
        for (pid, name) in discovered {
            seen_pids.insert(pid);
            let (rss_mib, pss_mib) = read_pid_rss_pss_mib(pid);
            children.push(ProcessChildTelemetry {
                pid,
                name,
                rss_mib,
                pss_mib,
            });
        }
    }

    for &pid in extra_child_pids {
        if seen_pids.insert(pid) {
            let name = read_proc_name_and_ppid(pid)
                .map(|(n, _)| n)
                .unwrap_or_else(|| "orchestra-core".into());
            let (rss_mib, pss_mib) = read_pid_rss_pss_mib(pid);
            children.push(ProcessChildTelemetry {
                pid,
                name,
                rss_mib,
                pss_mib,
            });
        }
    }

    let sum_opt = |vals: Vec<Option<f64>>| -> Option<f64> {
        let mut any = false;
        let mut acc = 0.0;
        for v in vals.into_iter().flatten() {
            any = true;
            acc += v;
        }
        if any {
            Some((acc * 10.0).round() / 10.0)
        } else {
            None
        }
    };
    let rss_mib = sum_opt(children.iter().map(|c| c.rss_mib).collect());
    let pss_mib = sum_opt(children.iter().map(|c| c.pss_mib).collect());
    ProcessTelemetry {
        root_pid,
        process_count: children.len(),
        rss_mib,
        pss_mib,
        children,
    }
}

#[tauri::command]
async fn get_process_telemetry(
    state: tauri::State<'_, ActiveRequests>,
) -> Result<ProcessTelemetry, String> {
    let requests = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let extra_pids: Vec<u32> = requests
            .lock()
            .map(|g| g.values().copied().collect())
            .unwrap_or_default();
        Ok(collect_process_telemetry_for_root(
            std::process::id(),
            &extra_pids,
        ))
    })
    .await
    .map_err(|e| format!("process telemetry task failed: {e}"))?
}

fn consume_shield_approval_via_core(
    tokens: &Mutex<HashMap<String, (String, String)>>,
    approval_id: &str,
    action: &str,
    resource: &str,
    scope: &str,
    content_sha256: Option<&str>,
    explicit_nonce: Option<&str>,
) -> Result<(), String> {
    let trimmed_id = approval_id.trim();
    if trimmed_id.is_empty() {
        return Err("approval_id is required".into());
    }
    let stored = tokens.lock().ok().and_then(|mut g| g.remove(trimmed_id));
    let (nonce, token_opt) = match (
        explicit_nonce.map(str::trim).filter(|s| !s.is_empty()),
        stored,
    ) {
        (Some(n), Some((_, tok))) => (n.to_string(), Some(tok)),
        (Some(n), None) => (n.to_string(), None),
        (None, Some((n, tok))) => (n, Some(tok)),
        (None, None) => {
            return Err(
                "approval must be resolved via Shield approval queue before execution".into(),
            )
        }
    };
    let store_path = resolve_shield_store_path();
    let audit_path = resolve_audit_path();
    let mut args = vec![
        "shield".to_string(),
        "approval-consume".to_string(),
        "--store".to_string(),
        store_path.to_string_lossy().into_owned(),
        "--audit".to_string(),
        audit_path.to_string_lossy().into_owned(),
        "--id".to_string(),
        trimmed_id.to_string(),
        "--action".to_string(),
        action.to_string(),
        "--resource".to_string(),
        resource.to_string(),
        "--scope".to_string(),
        scope.to_string(),
        "--nonce".to_string(),
        nonce,
    ];
    if let Some(tok) = token_opt {
        args.push("--token".into());
        args.push(tok);
    }
    if let Some(sha) = content_sha256 {
        args.push("--content-sha256".into());
        args.push(sha.to_string());
    }
    let out = Command::new(resolve_core_bin())
        .args(&args)
        .output()
        .map_err(|e| format!("failed to verify Shield approval: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "Shield approval rejected".into()
        } else {
            stderr
        });
    }
    Ok(())
}

#[tauri::command]
async fn forge_write_file(
    tokens_state: tauri::State<'_, ApprovalTokens>,
    rel_path: String,
    content: String,
    approval_id: String,
    nonce: Option<String>,
) -> Result<serde_json::Value, String> {
    let tokens = Arc::clone(&tokens_state.0);
    tauri::async_runtime::spawn_blocking(move || {
        const MAX_FORGE_WRITE_BYTES: usize = 512 * 1024;
        if content.len() > MAX_FORGE_WRITE_BYTES {
            return Err(format!(
                "file size ({} B) exceeds 512 KiB Shield write cap",
                content.len()
            ));
        }
        let root = resolve_forge_workspace()
            .ok_or_else(|| "ORCHESTRA_WORKSPACE_ROOT is not configured".to_string())?;
        let trimmed = rel_path.trim().to_string();
        let _target = safe_resolve_scoped_write_path(&root, &trimmed)?;
        let content_sha = sha256_hex(content.as_bytes());
        consume_shield_approval_via_core(
            &tokens,
            &approval_id,
            "fs.write",
            &trimmed,
            "workspace:forge",
            Some(&content_sha),
            nonce.as_deref(),
        )?;
        // SEC-03: Race-resistant descriptor-relative O_NOFOLLOW atomic write.
        forge_fs::atomic_write_file_no_follow(&root, &trimmed, content.as_bytes())?;
        Ok(serde_json::json!({
            "written": true,
            "path": trimmed,
            "bytes": content.len(),
            "sha256": content_sha,
        }))
    })
    .await
    .map_err(|e| format!("forge_write_file task failed: {e}"))?
}

#[tauri::command]
async fn forge_git_stage(
    tokens_state: tauri::State<'_, ApprovalTokens>,
    rel_paths: Vec<String>,
    approval_id: String,
    nonce: Option<String>,
) -> Result<serde_json::Value, String> {
    let tokens = Arc::clone(&tokens_state.0);
    tauri::async_runtime::spawn_blocking(move || {
        if rel_paths.is_empty() || rel_paths.len() > 100 {
            return Err("forge_git_stage requires 1..=100 paths".into());
        }
        let root = resolve_forge_workspace()
            .ok_or_else(|| "ORCHESTRA_WORKSPACE_ROOT is not configured".to_string())?;
        let mut normalized = Vec::with_capacity(rel_paths.len());
        for raw in &rel_paths {
            let trimmed = raw.trim();
            let _ = safe_resolve_scoped_write_path(&root, trimmed)?;
            normalized.push(trimmed.to_string());
        }
        let payload_json = serde_json::to_string(&normalized)
            .map_err(|e| format!("failed to serialize stage paths: {e}"))?;
        let content_sha = sha256_hex(payload_json.as_bytes());
        consume_shield_approval_via_core(
            &tokens,
            &approval_id,
            "git.stage",
            &normalized.join(", "),
            "workspace:git-stage",
            Some(&content_sha),
            nonce.as_deref(),
        )?;
        let mut cmd = Command::new("git");
        cmd.env_remove("ORCHESTRA_OPERATOR_APPROVAL_SECRET");
        cmd.arg("-C").arg(&root).arg("add").arg("--");
        for p in &normalized {
            cmd.arg(p);
        }
        let out = cmd
            .output()
            .map_err(|e| format!("failed to run git add: {e}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "git add failed".into()
            } else {
                stderr
            });
        }
        Ok(serde_json::json!({
            "staged": true,
            "paths": normalized,
        }))
    })
    .await
    .map_err(|e| format!("forge_git_stage task failed: {e}"))?
}

#[tauri::command]
async fn forge_git_commit(
    tokens_state: tauri::State<'_, ApprovalTokens>,
    message: String,
    approval_id: String,
    nonce: Option<String>,
) -> Result<serde_json::Value, String> {
    let tokens = Arc::clone(&tokens_state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let msg = message.trim().to_string();
        if msg.is_empty() || msg.len() > 4096 || msg.contains('\0') {
            return Err("commit message must be 1..=4096 chars without NUL".into());
        }
        if msg.contains("--amend") || msg.contains("push --force") {
            return Err("forbidden git flag pattern in commit message".into());
        }
        let root = resolve_forge_workspace()
            .ok_or_else(|| "ORCHESTRA_WORKSPACE_ROOT is not configured".to_string())?;
        let content_sha = sha256_hex(msg.as_bytes());
        let resource_preview: String = msg.chars().take(120).collect();
        consume_shield_approval_via_core(
            &tokens,
            &approval_id,
            "git.commit",
            &resource_preview,
            "workspace:git-commit",
            Some(&content_sha),
            nonce.as_deref(),
        )?;
        let out = Command::new("git")
            .env_remove("ORCHESTRA_OPERATOR_APPROVAL_SECRET")
            .args(["-C", &root.to_string_lossy(), "commit", "-m", &msg])
            .output()
            .map_err(|e| format!("failed to run git commit: {e}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            return Err(if !stderr.is_empty() {
                stderr
            } else if !stdout.is_empty() {
                stdout
            } else {
                "git commit failed".into()
            });
        }
        Ok(serde_json::json!({
            "committed": true,
            "message": msg,
        }))
    })
    .await
    .map_err(|e| format!("forge_git_commit task failed: {e}"))?
}

#[tauri::command]
async fn request_shield_approval(
    action: String,
    resource: String,
    scope: String,
    content_sha256: Option<String>,
    reversible: bool,
    duration_secs: Option<u64>,
    risk: Option<String>,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let store_path = resolve_shield_store_path();
        let audit_path = resolve_audit_path();
        let mut args = vec![
            "shield".to_string(),
            "approval-request".to_string(),
            "--store".to_string(),
            store_path.to_string_lossy().into_owned(),
            "--audit".to_string(),
            audit_path.to_string_lossy().into_owned(),
            "--requester".to_string(),
            "desktop-ui".to_string(),
            "--action".to_string(),
            action,
            "--resource".to_string(),
            resource,
            "--scope".to_string(),
            scope,
            "--reversible".to_string(),
            if reversible { "true" } else { "false" }.to_string(),
        ];
        if let Some(sha) = content_sha256
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            args.push("--content-sha256".into());
            args.push(sha.to_string());
        }
        if let Some(ttl) = duration_secs {
            args.push("--duration-secs".into());
            args.push(ttl.to_string());
        }
        if let Some(r) = risk.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            args.push("--risk".into());
            args.push(r.to_string());
        }
        let out = core_command()
            .args(&args)
            .output()
            .map_err(|e| format!("failed to run shield approval-request: {e}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "approval request rejected".into()
            } else {
                stderr
            });
        }
        serde_json::from_slice(&out.stdout)
            .map_err(|e| format!("invalid approval-request JSON: {e}"))
    })
    .await
    .map_err(|e| format!("request_shield_approval task failed: {e}"))?
}

fn core_command() -> Command {
    let mut cmd = Command::new(resolve_core_bin());
    // SEC-05: Never pass out-of-band operator approval secret to child processes.
    cmd.env_remove("ORCHESTRA_OPERATOR_APPROVAL_SECRET");
    cmd
}

/// SEC-05: Enforces the native approval resolution boundary for WebView IPC calls.
/// Denial/revocation is permitted from WebView; approval fails closed unless an
/// out-of-band host secret matches in constant time, and the secret is NEVER
/// forwarded as `--reason` to `orchestra-core` or audit logs.
fn authorize_webview_approval_resolution(
    decision: &str,
    reason: Option<&str>,
    host_secret: &str,
) -> Result<Option<String>, String> {
    let norm_decision = decision.trim().to_ascii_lowercase();
    if norm_decision == "deny" || norm_decision == "revoke" {
        let cleaned = reason
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| {
                if !host_secret.is_empty() && s.contains(host_secret) {
                    "operator-action".to_string()
                } else {
                    s.to_string()
                }
            });
        return Ok(cleaned);
    }
    let provided = reason.unwrap_or("").trim();
    let authorized = !host_secret.is_empty()
        && host_secret.len() == provided.len()
        && host_secret
            .as_bytes()
            .iter()
            .zip(provided.as_bytes())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0;
    if !authorized {
        return Err(
            "SEC-05 containment: WebView self-approval is disabled; approve privileged actions via the native CLI (`orchestra-core shield approval-resolve`) until an OS-native confirmation dialog is integrated."
                .into(),
        );
    }
    Ok(Some("out-of-band-operator-approved".to_string()))
}

#[tauri::command]
async fn resolve_shield_approval(
    tokens_state: tauri::State<'_, ApprovalTokens>,
    approval_id: String,
    decision: String,
    reason: Option<String>,
) -> Result<serde_json::Value, String> {
    let host_secret = std::env::var("ORCHESTRA_OPERATOR_APPROVAL_SECRET").unwrap_or_default();
    let safe_reason =
        authorize_webview_approval_resolution(&decision, reason.as_deref(), &host_secret)?;
    let tokens = Arc::clone(&tokens_state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let store_path = resolve_shield_store_path();
        let audit_path = resolve_audit_path();
        let mut args = vec![
            "shield".to_string(),
            "approval-resolve".to_string(),
            "--store".to_string(),
            store_path.to_string_lossy().into_owned(),
            "--audit".to_string(),
            audit_path.to_string_lossy().into_owned(),
            "--id".to_string(),
            approval_id.clone(),
            "--decision".to_string(),
            decision,
            "--approver".to_string(),
            "operator".to_string(),
        ];
        if let Some(r) = safe_reason.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            args.push("--reason".into());
            args.push(r.to_string());
        }
        let out = core_command()
            .args(&args)
            .output()
            .map_err(|e| format!("failed to run shield approval-resolve: {e}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "approval resolution failed".into()
            } else {
                stderr
            });
        }
        let v: serde_json::Value = serde_json::from_slice(&out.stdout)
            .map_err(|e| format!("invalid approval-resolve JSON: {e}"))?;
        if let (Some(tok), Some(nonce)) =
            (v["approval_token"].as_str(), v["record"]["nonce"].as_str())
        {
            if let Ok(mut guard) = tokens.lock() {
                if guard.len() >= 256 {
                    guard.clear();
                }
                guard.insert(
                    approval_id.trim().to_string(),
                    (nonce.to_string(), tok.to_string()),
                );
            }
        }
        Ok(v["record"].clone())
    })
    .await
    .map_err(|e| format!("resolve_shield_approval task failed: {e}"))?
}

#[tauri::command]
async fn list_shield_approvals() -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let store_path = resolve_shield_store_path();
        let out = Command::new(resolve_core_bin())
            .args([
                "shield",
                "approval-list",
                "--store",
                &store_path.to_string_lossy(),
            ])
            .output()
            .map_err(|e| format!("failed to run shield approval-list: {e}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "approval-list failed".into()
            } else {
                stderr
            });
        }
        serde_json::from_slice(&out.stdout).map_err(|e| format!("invalid approval-list JSON: {e}"))
    })
    .await
    .map_err(|e| format!("list_shield_approvals task failed: {e}"))?
}

#[tauri::command]
async fn revoke_shield_approval(
    tokens_state: tauri::State<'_, ApprovalTokens>,
    approval_id: String,
    reason: Option<String>,
) -> Result<serde_json::Value, String> {
    let tokens = Arc::clone(&tokens_state.0);
    tauri::async_runtime::spawn_blocking(move || {
        if let Ok(mut guard) = tokens.lock() {
            guard.remove(approval_id.trim());
        }
        let store_path = resolve_shield_store_path();
        let audit_path = resolve_audit_path();
        let mut args = vec![
            "shield".to_string(),
            "approval-revoke".to_string(),
            "--store".to_string(),
            store_path.to_string_lossy().into_owned(),
            "--audit".to_string(),
            audit_path.to_string_lossy().into_owned(),
            "--id".to_string(),
            approval_id,
            "--actor".to_string(),
            "operator".to_string(),
        ];
        if let Some(r) = reason.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            args.push("--reason".into());
            args.push(r.to_string());
        }
        let out = Command::new(resolve_core_bin())
            .args(&args)
            .output()
            .map_err(|e| format!("failed to run shield approval-revoke: {e}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "approval-revoke failed".into()
            } else {
                stderr
            });
        }
        serde_json::from_slice(&out.stdout)
            .map_err(|e| format!("invalid approval-revoke JSON: {e}"))
    })
    .await
    .map_err(|e| format!("revoke_shield_approval task failed: {e}"))?
}

#[tauri::command]
async fn vault_list_handles() -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let data_dir = resolve_data_dir();
        let out = Command::new(resolve_core_bin())
            .args(["vault", "list", "--data-root", &data_dir.to_string_lossy()])
            .output()
            .map_err(|e| format!("failed to run vault list: {e}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "vault list failed".into()
            } else {
                stderr
            });
        }
        serde_json::from_slice(&out.stdout).map_err(|e| format!("invalid vault list JSON: {e}"))
    })
    .await
    .map_err(|e| format!("vault_list_handles task failed: {e}"))?
}

#[tauri::command]
async fn vault_issue_lease(
    handle: String,
    scope: String,
    session_id: String,
    operation: String,
    ttl_secs: Option<u64>,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let data_dir = resolve_data_dir();
        let ttl = ttl_secs.unwrap_or(60).to_string();
        let out = Command::new(resolve_core_bin())
            .args([
                "vault",
                "issue-lease",
                "--data-root",
                &data_dir.to_string_lossy(),
                "--handle",
                &handle,
                "--scope",
                &scope,
                "--session",
                &session_id,
                "--op",
                &operation,
                "--ttl-secs",
                &ttl,
            ])
            .output()
            .map_err(|e| format!("failed to run vault issue-lease: {e}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "vault issue-lease failed".into()
            } else {
                stderr
            });
        }
        serde_json::from_slice(&out.stdout)
            .map_err(|e| format!("invalid vault issue-lease JSON: {e}"))
    })
    .await
    .map_err(|e| format!("vault_issue_lease task failed: {e}"))?
}

#[tauri::command]
async fn vault_verify_lease(
    lease_id: String,
    scope: String,
    session_id: String,
    operation: String,
    nonce: String,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let data_dir = resolve_data_dir();
        let out = Command::new(resolve_core_bin())
            .args([
                "vault",
                "verify-lease",
                "--data-root",
                &data_dir.to_string_lossy(),
                "--lease-id",
                &lease_id,
                "--scope",
                &scope,
                "--session",
                &session_id,
                "--op",
                &operation,
                "--nonce",
                &nonce,
            ])
            .output()
            .map_err(|e| format!("failed to run vault verify-lease: {e}"))?;
        if out.stdout.is_empty() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "vault verify-lease failed".into()
            } else {
                stderr
            });
        }
        serde_json::from_slice(&out.stdout)
            .map_err(|e| format!("invalid vault verify-lease JSON: {e}"))
    })
    .await
    .map_err(|e| format!("vault_verify_lease task failed: {e}"))?
}

#[tauri::command]
async fn vault_revoke_lease(lease_id: String) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let data_dir = resolve_data_dir();
        let out = Command::new(resolve_core_bin())
            .args([
                "vault",
                "revoke-lease",
                "--data-root",
                &data_dir.to_string_lossy(),
                "--lease-id",
                &lease_id,
            ])
            .output()
            .map_err(|e| format!("failed to run vault revoke-lease: {e}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "vault revoke-lease failed".into()
            } else {
                stderr
            });
        }
        serde_json::from_slice(&out.stdout)
            .map_err(|e| format!("invalid vault revoke-lease JSON: {e}"))
    })
    .await
    .map_err(|e| format!("vault_revoke_lease task failed: {e}"))?
}

#[tauri::command]
async fn get_nexus_status() -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut args = vec!["nexus".to_string(), "status".to_string()];
        if let Some(root) = resolve_forge_workspace() {
            args.push("--root".into());
            args.push(root.to_string_lossy().into_owned());
        }
        let out = Command::new(resolve_core_bin())
            .args(&args)
            .output()
            .map_err(|e| format!("failed to run nexus status: {e}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "nexus status failed".into()
            } else {
                stderr
            });
        }
        serde_json::from_slice(&out.stdout).map_err(|e| format!("invalid nexus status JSON: {e}"))
    })
    .await
    .map_err(|e| format!("get_nexus_status task failed: {e}"))?
}

#[tauri::command]
async fn get_echo_lens_capabilities() -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let bin = resolve_core_bin();
        let echo_out = Command::new(&bin)
            .args(["echo", "capabilities"])
            .output()
            .map_err(|e| format!("failed to run echo capabilities: {e}"))?;
        let lens_out = Command::new(&bin)
            .args(["lens", "capabilities"])
            .output()
            .map_err(|e| format!("failed to run lens capabilities: {e}"))?;
        if !echo_out.status.success() || !lens_out.status.success() {
            return Err("failed to query echo/lens capabilities".into());
        }
        let echo: serde_json::Value = serde_json::from_slice(&echo_out.stdout)
            .map_err(|e| format!("invalid echo capabilities JSON: {e}"))?;
        let lens: serde_json::Value = serde_json::from_slice(&lens_out.stdout)
            .map_err(|e| format!("invalid lens capabilities JSON: {e}"))?;
        Ok(serde_json::json!({
            "echo": echo,
            "lens": lens,
        }))
    })
    .await
    .map_err(|e| format!("get_echo_lens_capabilities task failed: {e}"))?
}

#[tauri::command]
async fn shield_emergency_stop(
    reason: Option<String>,
    app: tauri::AppHandle,
    state: tauri::State<'_, ActiveRequests>,
    approvals: tauri::State<'_, ApprovalTokens>,
) -> Result<serde_json::Value, String> {
    let requests = Arc::clone(&state.0);
    let approvals_arc = Arc::clone(&approvals.0);
    tauri::async_runtime::spawn_blocking(move || {
        let store_path = resolve_shield_store_path();
        let audit_path = resolve_audit_path();
        let reason_text = reason
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("operator emergency stop")
            .chars()
            .take(240)
            .collect::<String>();
        let out = core_command()
            .args([
                "shield",
                "emergency-stop",
                "--store",
                &store_path.to_string_lossy(),
                "--audit",
                &audit_path.to_string_lossy(),
                "--actor",
                "operator",
                "--reason",
                &reason_text,
            ])
            .output()
            .map_err(|e| format!("failed to run shield emergency-stop: {e}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "shield emergency-stop failed".into()
            } else {
                stderr
            });
        }
        let shield_json: serde_json::Value = serde_json::from_slice(&out.stdout)
            .map_err(|e| format!("invalid shield emergency-stop JSON: {e}"))?;
        if let Ok(mut guard) = approvals_arc.lock() {
            guard.clear();
        }
        let cancel_res = cancel_requests_in_map(&requests, None);
        let _ = app.emit("shield-emergency-stop", &shield_json);
        Ok(serde_json::json!({
            "stopped": cancel_res["stopped"],
            "terminatedPids": cancel_res["terminatedPids"],
            "termination": cancel_res["termination"],
            "remainingActive": cancel_res["remainingActive"],
            "shield": shield_json,
        }))
    })
    .await
    .map_err(|e| format!("shield_emergency_stop task failed: {e}"))?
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
        .manage(ApprovalTokens(Arc::new(Mutex::new(HashMap::new()))))
        .invoke_handler(tauri::generate_handler![
            get_hardware,
            list_models,
            get_audit_log,
            get_vex_experiences,
            search_vex_experiences,
            get_vex_stats,
            get_memory_fabric_summary,
            evict_memory_fabric,
            verify_memory_fabric,
            get_chronicle,
            inspect_ollama_gguf,
            compute_aie_plan,
            build_relay_handoff,
            get_sentinel_diagnostics,
            get_process_telemetry,
            forge_list_files,
            forge_git_status,
            forge_git_diff,
            forge_read_file,
            forge_write_file,
            forge_git_stage,
            forge_git_commit,
            request_shield_approval,
            resolve_shield_approval,
            list_shield_approvals,
            revoke_shield_approval,
            shield_emergency_stop,
            vault_list_handles,
            vault_issue_lease,
            vault_verify_lease,
            vault_revoke_lease,
            get_nexus_status,
            get_echo_lens_capabilities,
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
        assert_eq!(
            sanitize_loopback_url("http://127.0.0.1.evil.com:11434"),
            None
        );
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
        std::fs::write(
            fallback_root.join("memory-fabric").join("legacy.bin"),
            vec![3u8; 1024],
        )
        .unwrap();
        let fb_tiers =
            build_memory_fabric_summary(&fallback_root, &fallback_root.join("missing.jsonl"), None);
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
        let content =
            std::fs::read_to_string(sandbox.join("Chats").join("chat-history.jsonl")).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(content.trim()).unwrap();
        assert_eq!(parsed["prompt"], "Compute 42 * 13");
        assert_eq!(parsed["response"], "546");
        assert_eq!(parsed["status"], "completed");
        assert_eq!(parsed["backend_label"], "deterministic_zero_llm");
        let _ = std::fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn sha256_hex_matches_nist_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn forge_write_path_allows_new_file_and_blocks_escapes_and_exclusions() {
        let sandbox = std::env::temp_dir().join(format!("orch-forge-write-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&sandbox);
        std::fs::create_dir_all(sandbox.join("src")).unwrap();
        std::fs::write(sandbox.join("src/existing.rs"), b"fn ok() {}\n").unwrap();

        // New nested file inside workspace succeeds.
        let p = safe_resolve_scoped_write_path(&sandbox, "src/new_dir/hello.txt").unwrap();
        assert!(p.starts_with(sandbox.canonicalize().unwrap()));
        assert!(p.ends_with("src/new_dir/hello.txt"));

        // Existing regular file succeeds.
        let ex = safe_resolve_scoped_write_path(&sandbox, "src/existing.rs").unwrap();
        assert!(ex.ends_with("src/existing.rs"));

        // Hard-denied sensitive paths & protected exclusions.
        assert!(safe_resolve_scoped_write_path(&sandbox, ".git/config").is_err());
        assert!(safe_resolve_scoped_write_path(&sandbox, ".ssh/id_rsa").is_err());
        assert!(safe_resolve_scoped_write_path(&sandbox, ".aws/credentials").is_err());
        assert!(safe_resolve_scoped_write_path(&sandbox, ".gnupg/secring.gpg").is_err());
        assert!(safe_resolve_scoped_write_path(&sandbox, ".env").is_err());
        assert!(safe_resolve_scoped_write_path(&sandbox, ".env.local").is_err());
        assert!(safe_resolve_scoped_write_path(&sandbox, "keys/server.pem").is_err());
        assert!(safe_resolve_scoped_write_path(&sandbox, "../../AGENTS.md").is_err());
        assert!(safe_resolve_scoped_write_path(&sandbox, "AGENTS.md").is_err());
        assert!(
            safe_resolve_scoped_write_path(&sandbox, "desktop/data/shield-audit.jsonl").is_err()
        );

        // Symlinked directory escape rejected even for a brand new file inside it.
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let sym_dir = sandbox.join("linked_out");
            let _ = symlink("/tmp", &sym_dir);
            assert!(safe_resolve_scoped_write_path(&sandbox, "linked_out/evil.txt").is_err());
        }

        let _ = std::fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn forge_read_blocks_sensitive_credentials_and_allows_repo_source() {
        let sandbox = std::env::temp_dir().join(format!("orch-forge-read-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&sandbox);
        std::fs::create_dir_all(sandbox.join(".aws")).unwrap();
        std::fs::create_dir_all(sandbox.join(".ssh")).unwrap();
        std::fs::create_dir_all(sandbox.join(".gnupg")).unwrap();
        std::fs::create_dir_all(sandbox.join("src")).unwrap();
        std::fs::write(sandbox.join(".aws/credentials"), b"[default]\n").unwrap();
        std::fs::write(sandbox.join(".ssh/id_rsa"), b"SECRET\n").unwrap();
        std::fs::write(sandbox.join(".gnupg/private.key"), b"SECRET\n").unwrap();
        std::fs::write(sandbox.join(".env"), b"KEY=123\n").unwrap();
        std::fs::write(sandbox.join("src/lib.rs"), b"pub fn hello() {}\n").unwrap();

        assert!(read_scoped_forge_file(&sandbox, ".aws/credentials").is_err());
        assert!(read_scoped_forge_file(&sandbox, ".ssh/id_rsa").is_err());
        assert!(read_scoped_forge_file(&sandbox, ".gnupg/private.key").is_err());
        assert!(read_scoped_forge_file(&sandbox, ".env").is_err());
        assert!(read_scoped_forge_file(&sandbox, "src/lib.rs").is_ok());

        let _ = std::fs::remove_dir_all(&sandbox);
    }

    #[test]
    fn proc_cmdline_basename_avoids_15_char_comm_truncation() {
        assert_eq!(
            parse_proc_cmdline_basename(
                b"/tmp/orchestra-target/release/ai-orchestra-tauri\0--flag\0"
            ),
            Some("ai-orchestra-tauri".into())
        );
        assert_eq!(
            parse_proc_cmdline_basename(
                b"/usr/lib/x86_64-linux-gnu/webkit2gtk-4.1/WebKitWebProcess\0"
            ),
            Some("WebKitWebProcess".into())
        );
        assert_eq!(parse_proc_cmdline_basename(b""), None);
        assert_eq!(parse_proc_cmdline_basename(b"\0\0"), None);
    }

    #[test]
    fn process_telemetry_reads_real_self_metrics() {
        let tel = collect_process_telemetry_for_root(std::process::id(), &[]);
        assert_eq!(tel.root_pid, std::process::id());
        assert!(tel.process_count >= 1);
        #[cfg(target_os = "linux")]
        {
            assert!(tel.rss_mib.unwrap_or(0.0) > 0.0);
        }
    }

    #[test]
    fn sec02_and_sec03_tauri_loopback_and_forge_boundaries() {
        // SEC-02: embedded credentials & misleading hostnames rejected
        assert!(sanitize_loopback_url("http://127.0.0.1:11434@evil.com").is_none());
        assert!(sanitize_loopback_url("http://localhost:11434?x=1").is_none());
        assert!(sanitize_loopback_url("http://[::1]:11434").is_some());

        // SEC-03: nested symlink parent dir, forbidden .env in safe_resolve_scoped_file, oversized bounded read
        let sandbox = std::env::temp_dir().join(format!("orch-sec03-{}", std::process::id()));
        let outside = std::env::temp_dir().join(format!("orch-sec03-out-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&sandbox);
        let _ = std::fs::remove_dir_all(&outside);
        std::fs::create_dir_all(sandbox.join("nested")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("secret.txt"), "outside").unwrap();
        std::fs::write(sandbox.join(".env"), "SYNTHETIC_KEY=test").unwrap();
        let big = vec![b'A'; 200 * 1024];
        std::fs::write(sandbox.join("nested/large.txt"), &big).unwrap();

        assert!(safe_resolve_scoped_file(&sandbox, ".env").is_err());

        let preview = read_scoped_forge_file(&sandbox, "nested/large.txt").unwrap();
        assert!(preview.truncated);
        assert_eq!(preview.content.len(), 128 * 1024);

        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&outside, sandbox.join("linkdir")).unwrap();
            assert!(safe_resolve_scoped_file(&sandbox, "linkdir/secret.txt").is_err());
        }

        let _ = std::fs::remove_dir_all(&sandbox);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[test]
    fn sec05_approval_boundary_blocks_self_approval_and_never_forwards_secret() {
        // 1. Default empty host secret: WebView self-approval MUST fail closed
        assert!(authorize_webview_approval_resolution("approve", None, "").is_err());
        assert!(authorize_webview_approval_resolution("approve", Some("anything"), "").is_err());

        // 2. Wrong secret: rejected
        assert!(authorize_webview_approval_resolution("approve", Some("wrong"), "host-sec").is_err());

        // 3. Deny/revoke permitted from WebView; accidental secret substring redacted
        assert_eq!(
            authorize_webview_approval_resolution("deny", Some("user declined"), "host-sec"),
            Ok(Some("user declined".to_string()))
        );
        assert_eq!(
            authorize_webview_approval_resolution("revoke", Some("leaked host-sec"), "host-sec"),
            Ok(Some("operator-action".to_string()))
        );

        // 4. Valid out-of-band secret succeeds AND NEVER forwards the secret as --reason
        let safe_reason =
            authorize_webview_approval_resolution("approve", Some("host-sec"), "host-sec")
                .expect("matching out-of-band secret should authorize");
        assert_eq!(safe_reason.as_deref(), Some("out-of-band-operator-approved"));
        assert!(!safe_reason.unwrap().contains("host-sec"));
    }

    #[test]
    fn run06_termination_reports_accurate_outcomes_for_live_exited_and_empty_pids() {
        // 1. Empty slice succeeds honestly
        let empty = terminate_pids(&[]);
        assert!(empty.stopped);
        assert!(empty.terminated.is_empty());
        assert!(empty.failed.is_empty());

        // 2. Unknown request ID in map does not fail and leaves map empty
        let map = Mutex::new(HashMap::new());
        let unknown = cancel_requests_in_map(&map, Some("nonexistent-req"));
        assert_eq!(unknown["stopped"].as_bool(), Some(true));
        assert_eq!(unknown["terminatedPids"].as_array().map(Vec::len), Some(0));

        // 3. Disposable child process: live -> terminated, then repeated -> already_exited
        #[cfg(unix)]
        {
            let mut child = Command::new("sleep")
                .arg("10")
                .spawn()
                .expect("spawn disposable sleep");
            let pid = child.id();
            let first = terminate_pids(&[pid]);
            let _ = child.wait();
            assert!(first.supported);
            assert!(first.stopped);
            assert_eq!(first.terminated, vec![pid]);
            assert!(first.failed.is_empty());

            let second = terminate_pids(&[pid]);
            assert!(second.stopped);
            assert_eq!(second.already_exited, vec![pid]);
            assert!(second.terminated.is_empty());
        }
    }

    #[test]
    fn tauri_cli_contracts_match_hardened_orchestra_core() {
        let core = resolve_core_bin();
        if !core.is_file() {
            // Skip live subprocess invocation only when orchestra-core binary is absent in test env
            return;
        }
        let dir = std::env::temp_dir().join(format!(
            "orch-tauri-core-contract-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let store = dir.join("shield-approvals.json");
        let audit = dir.join("shield-audit.jsonl");
        let vex_db = dir.join("vex.db");

        let cases: Vec<Vec<String>> = vec![
            vec!["shield".into(), "default-policy".into()],
            vec![
                "shield".into(),
                "emergency-stop".into(),
                "--store".into(),
                store.to_string_lossy().into_owned(),
                "--audit".into(),
                audit.to_string_lossy().into_owned(),
                "--actor".into(),
                "operator".into(),
                "--reason".into(),
                "contract-test".into(),
            ],
            vec![
                "vault".into(),
                "list".into(),
                "--data-root".into(),
                dir.to_string_lossy().into_owned(),
            ],
            vec![
                "vex".into(),
                "list".into(),
                vex_db.to_string_lossy().into_owned(),
                "--limit".into(),
                "25".into(),
            ],
            vec!["storage".into(), "status".into()],
            vec![
                "memory-fabric".into(),
                "status".into(),
                "--root".into(),
                dir.to_string_lossy().into_owned(),
            ],
            vec!["sentinel".into(), "diagnostics".into()],
            vec!["lens".into(), "capabilities".into()],
            vec!["nexus".into(), "status".into()],
        ];

        for args in &cases {
            let out = core_command()
                .args(args)
                .output()
                .unwrap_or_else(|e| panic!("failed to spawn {:?}: {e}", args));
            assert!(
                out.status.success(),
                "core contract {:?} failed: stderr={}",
                args,
                String::from_utf8_lossy(&out.stderr)
            );
            let parsed: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
                panic!(
                    "core contract {:?} returned invalid JSON: {e}\nstdout={}",
                    args,
                    String::from_utf8_lossy(&out.stdout)
                )
            });
            assert!(parsed.is_object(), "core contract {:?} must return JSON object", args);
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}
