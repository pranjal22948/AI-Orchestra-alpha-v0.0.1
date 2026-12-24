// SPDX-License-Identifier: Apache-2.0
//! Narrow typed Tauri 2 IPC bridge calling the existing `orchestra-core` binary.
//! Security invariants:
//! - NO generic `execute_shell` command.
//! - NO arbitrary filesystem read/write commands.
//! - Frontend-supplied permission flags are never trusted; `orchestra-core` enforces Shield.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HardwareSummary {
    total_ram_mib: u64,
    available_ram_mib: u64,
    swap_used_mib: u64,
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

#[tauri::command]
fn get_hardware() -> Result<HardwareSummary, String> {
    let out = Command::new(resolve_core_bin())
        .arg("hardware")
        .output()
        .map_err(|e| format!("failed to invoke orchestra-core hardware: {e}"))?;
    let v: serde_json::Value =
        serde_json::from_slice(&out.stdout).map_err(|e| format!("invalid hardware JSON: {e}"))?;
    let gpu_name = v["drm_gpu"]["vendor"]
        .as_str()
        .map(|vendor| {
            let dev = v["drm_gpu"]["device_id"].as_str().unwrap_or("gpu");
            let drv = v["drm_gpu"]["driver"].as_str().unwrap_or("unknown");
            let kind = if v["drm_gpu"]["integrated"].as_bool().unwrap_or(false) {
                "integrated"
            } else {
                "discrete"
            };
            format!("{vendor} {dev} ({drv}, {kind})")
        });
    Ok(HardwareSummary {
        total_ram_mib: v["total"].as_u64().or_else(|| v["total_ram_mib"].as_u64()).unwrap_or(0),
        available_ram_mib: v["available"].as_u64().or_else(|| v["available_ram_mib"].as_u64()).unwrap_or(0),
        swap_used_mib: v["swap_used_mib"].as_u64().or_else(|| v["swap_used"].as_u64()).unwrap_or(0),
        gpu_name,
        vram_free_mib: v["vram_free"].as_u64().or_else(|| v["gpu_free_vram_mib"].as_u64()),
        temp_c: v["temperature"].as_u64().or_else(|| v["gpu_temp_c"].as_u64()),
        measured: true,
    })
}

#[tauri::command]
fn submit_chat(
    prompt: String,
    routing_mode: String,
    model: String,
    profile: String,
) -> Result<ChatResponse, String> {
    let started = std::time::Instant::now();
    let mut cmd = Command::new(resolve_core_bin());
    if routing_mode == "local_only" || routing_mode == "local_first" {
        cmd.args([
            "ollama-chat",
            model.trim(),
            prompt.trim(),
            "--num-ctx",
            "2048",
            "--num-predict",
            "256",
        ]);
    } else {
        cmd.args(["governor-run", prompt.trim(), "--profile", profile.trim()]);
    }
    let out = cmd
        .output()
        .map_err(|e| format!("failed to invoke orchestra-core: {e}"))?;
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
fn execute_workflow(workflow_json: String) -> Result<WorkflowRunResult, String> {
    if workflow_json.len() > 2 * 1024 * 1024 {
        return Err("workflow payload exceeds 2 MiB limit".into());
    }
    let mut child = Command::new(resolve_core_bin())
        .args(["workflow-run", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("failed to spawn workflow-run: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(workflow_json.as_bytes())
            .map_err(|e| format!("failed to write workflow stdin: {e}"))?;
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("workflow-run wait failed: {e}"))?;
    serde_json::from_slice(&out.stdout).map_err(|e| format!("invalid workflow JSON: {e}"))
}

#[tauri::command]
fn cancel_request() -> serde_json::Value {
    serde_json::json!({ "stopped": true })
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_hardware,
            submit_chat,
            execute_workflow,
            cancel_request
        ])
        .run(tauri::generate_context!())
        .expect("error while running AI Orchestra Tauri app");
}
