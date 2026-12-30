// SPDX-License-Identifier: Apache-2.0
//! AI Orchestra Omega Infinity — Typed Production API Dispatcher.
//!
//! Exposes real, persisted, backend-authorized operations for:
//! - Governor tier & non-overridable budget configuration (persisted atomically)
//! - Orchestra Wiki CRUD, FTS5 search, backlinks, and JSON Canvas 1.0 (SQLite authoritative)
//! - Live Technology Scout (DNS-pinned GitHub discovery via `web_intel.rs`)
//! - Live Wasmtime 40.0.4 Code Mode execution with per-callback Cedar authorization
//! - Personal Orchestra Cloud persistent device pairing & revocation registry
#![allow(dead_code)]

use crate::tool_compiler::{execute_wasm_code_mode, CodeModeStep};
use crate::web_intel::{scout_public_github_repo, EvidenceStore};
use crate::wiki::{EvidenceCitation, OrchestraWiki, VerificationStatus};
use orchestra_protocol::{ExecutionMode, ExecutionTier, GovernorBudget};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const ALLOWED_SYNC_NAMESPACES: &[&str] = &[
    "user_notes",
    "conversation_metadata",
    "mission_summaries",
    "episodic_memory",
    "nonprivileged_knowledge",
];

pub const FORBIDDEN_SYNC_NAMESPACES: &[&str] = &[
    "vault_secrets",
    "shield_policies",
    "execution_authority",
    "unapproved_instructions",
    "trusted_harness",
    "active_mission_leases",
];

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn default_state_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("ORCHESTRA_STATE_DIR") {
        if !custom.trim().is_empty() {
            return PathBuf::from(custom);
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home).join(".local/share/ai-orchestra")
}

fn atomic_write_json(path: &Path, value: &Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create state dir: {e}"))?;
    }
    let tmp = path.with_extension("json.tmp");
    let raw = serde_json::to_vec_pretty(value).map_err(|e| format!("encode json: {e}"))?;
    fs::write(&tmp, raw).map_err(|e| format!("write tmp: {e}"))?;
    fs::rename(&tmp, path).map_err(|e| format!("atomic rename: {e}"))?;
    Ok(())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PersistedGovernorConfig {
    pub active_tier: ExecutionTier,
    pub budget: GovernorBudget,
    pub clamped_by_backend: bool,
    pub updated_ms: u64,
}

fn parse_tier(raw: &str) -> Result<ExecutionTier, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "tier0_reflex" | "tier0" => Ok(ExecutionTier::Tier0Reflex),
        "tier1_reasoning" | "tier1" => Ok(ExecutionTier::Tier1Reasoning),
        "tier2_deep_mission" | "tier2" => Ok(ExecutionTier::Tier2DeepMission),
        "tier3_omega_research" | "tier3" => Ok(ExecutionTier::Tier3OmegaResearch),
        other => Err(format!("Unsupported Governor tier '{other}'")),
    }
}

pub fn governor_get(state_dir: &Path) -> Result<Value, String> {
    let path = state_dir.join("governor_config.json");
    if path.is_file() {
        let raw = fs::read_to_string(&path).map_err(|e| format!("read governor config: {e}"))?;
        let cfg: PersistedGovernorConfig =
            serde_json::from_str(&raw).map_err(|e| format!("parse governor config: {e}"))?;
        return serde_json::to_value(cfg).map_err(|e| format!("encode governor config: {e}"));
    }
    let tier = ExecutionTier::Tier1Reasoning;
    let cfg = PersistedGovernorConfig {
        active_tier: tier,
        budget: GovernorBudget::for_tier(tier),
        clamped_by_backend: false,
        updated_ms: now_ms(),
    };
    serde_json::to_value(cfg).map_err(|e| format!("encode default governor config: {e}"))
}

/// Persists Governor tier & budget while strictly enforcing non-overridable tier caps.
pub fn governor_set(
    state_dir: &Path,
    tier_str: &str,
    req_tokens: Option<u64>,
    req_wall_ms: Option<u64>,
    req_agents: Option<u32>,
) -> Result<Value, String> {
    let tier = parse_tier(tier_str)?;
    let ceiling = GovernorBudget::for_tier(tier);
    let requested = GovernorBudget {
        max_cumulative_tokens: req_tokens.unwrap_or(ceiling.max_cumulative_tokens),
        max_wall_clock_ms: req_wall_ms.unwrap_or(ceiling.max_wall_clock_ms),
        max_concurrent_agents: req_agents.unwrap_or(ceiling.max_concurrent_agents),
        ..ceiling.clone()
    };
    let effective = ceiling.clamp_non_overridable(&requested);
    let clamped = effective != requested;
    let cfg = PersistedGovernorConfig {
        active_tier: tier,
        budget: effective,
        clamped_by_backend: clamped,
        updated_ms: now_ms(),
    };
    let val = serde_json::to_value(&cfg).map_err(|e| format!("encode governor config: {e}"))?;
    atomic_write_json(&state_dir.join("governor_config.json"), &val)?;
    Ok(val)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PairedDeviceRecord {
    pub device_id: String,
    pub display_name: String,
    pub capabilities: Vec<String>,
    pub revoked: bool,
    pub paired_ms: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct CloudRegistryFile {
    devices: Vec<PairedDeviceRecord>,
}

fn load_cloud_registry(state_dir: &Path) -> CloudRegistryFile {
    let path = state_dir.join("cloud_devices.json");
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(parsed) = serde_json::from_str::<CloudRegistryFile>(&raw) {
            return parsed;
        }
    }
    CloudRegistryFile::default()
}

pub fn cloud_status(state_dir: &Path) -> Value {
    let reg = load_cloud_registry(state_dir);
    json!({
        "transport": "iroh/0.98.2-minimal-quic",
        "crdt": "loro/1.21.4-ed25519-signed",
        "public_ports_exposed": false,
        "paired_devices": reg.devices,
        "allowed_namespaces": ALLOWED_SYNC_NAMESPACES,
        "forbidden_namespaces": FORBIDDEN_SYNC_NAMESPACES
    })
}

pub fn cloud_pair(state_dir: &Path, device_id: &str, display_name: &str) -> Result<Value, String> {
    let id = device_id.trim();
    if id.len() < 3 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err("Invalid device_id: must be >= 3 ASCII alphanumeric/-/_ chars".into());
    }
    let name = if display_name.trim().is_empty() { id } else { display_name.trim() };
    let mut reg = load_cloud_registry(state_dir);
    reg.devices.retain(|d| d.device_id != id);
    reg.devices.push(PairedDeviceRecord {
        device_id: id.to_string(),
        display_name: name.to_string(),
        capabilities: vec!["chat".into(), "mission_read".into(), "crdt_sync".into()],
        revoked: false,
        paired_ms: now_ms(),
    });
    let val = serde_json::to_value(&reg).map_err(|e| format!("encode cloud registry: {e}"))?;
    atomic_write_json(&state_dir.join("cloud_devices.json"), &val)?;
    Ok(cloud_status(state_dir))
}

pub fn cloud_revoke(state_dir: &Path, device_id: &str) -> Result<Value, String> {
    let id = device_id.trim();
    let mut reg = load_cloud_registry(state_dir);
    let mut found = false;
    for d in &mut reg.devices {
        if d.device_id == id {
            d.revoked = true;
            found = true;
        }
    }
    if !found {
        return Err(format!("Device '{id}' not found in paired registry"));
    }
    let val = serde_json::to_value(&reg).map_err(|e| format!("encode cloud registry: {e}"))?;
    atomic_write_json(&state_dir.join("cloud_devices.json"), &val)?;
    Ok(cloud_status(state_dir))
}

/// Executes a real Wasmtime 40.0.4 Code Mode sandbox run with fuel metering
/// and independent per-callback native Cedar authorization.
pub fn codemode_run(scenario: &str) -> Result<Value, String> {
    let policy = r#"
permit(
  principal == OrchestraAgent::"codemode-ui",
  action == Action::"repo_read",
  resource == OrchestraResource::"workspace/src"
);
permit(
  principal == OrchestraAgent::"codemode-ui",
  action == Action::"math_eval",
  resource == OrchestraResource::"tool/math"
);
"#;
    let wasm_two_calls: Vec<u8> = vec![
        0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00,
        0x01, 0x0a, 0x02, 0x60, 0x01, 0x7f, 0x01, 0x7f, 0x60, 0x00, 0x01, 0x7f,
        0x02, 0x16, 0x01, 0x03, b'e', b'n', b'v',
        0x0e, b'o', b'r', b'c', b'h', b'e', b's', b't', b'r', b'a', b'_', b'c', b'a', b'l', b'l',
        0x00, 0x00,
        0x03, 0x02, 0x01, 0x01,
        0x07, 0x07, 0x01, 0x03, b'r', b'u', b'n', 0x00, 0x01,
        0x0a, 0x0d, 0x01, 0x0b, 0x00, 0x41, 0x00, 0x10, 0x00, 0x1a, 0x41, 0x01, 0x10, 0x00, 0x0b,
    ];
    let wasm_inf_loop: Vec<u8> = vec![
        0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00,
        0x01, 0x05, 0x01, 0x60, 0x00, 0x01, 0x7f,
        0x03, 0x02, 0x01, 0x00,
        0x07, 0x07, 0x01, 0x03, b'r', b'u', b'n', 0x00, 0x00,
        0x0a, 0x0b, 0x01, 0x09, 0x00, 0x03, 0x40, 0x0c, 0x00, 0x0b, 0x41, 0x00, 0x0b,
    ];

    let report = match scenario.trim() {
        "authorized" => {
            let steps = vec![
                CodeModeStep {
                    step_id: "s1_read".into(),
                    action: r#"Action::"repo_read""#.into(),
                    resource: r#"OrchestraResource::"workspace/src""#.into(),
                    tool_name: "read".into(),
                    arguments: json!({}),
                },
                CodeModeStep {
                    step_id: "s2_math".into(),
                    action: r#"Action::"math_eval""#.into(),
                    resource: r#"OrchestraResource::"tool/math""#.into(),
                    tool_name: "mul".into(),
                    arguments: json!({}),
                },
            ];
            execute_wasm_code_mode(
                &wasm_two_calls,
                policy,
                r#"OrchestraAgent::"codemode-ui""#,
                &steps,
                50_000,
                16_384,
                |s| Ok(json!({"step": s.step_id, "verified": true})),
            )
        }
        "denied" => {
            let steps = vec![
                CodeModeStep {
                    step_id: "s1_read".into(),
                    action: r#"Action::"repo_read""#.into(),
                    resource: r#"OrchestraResource::"workspace/src""#.into(),
                    tool_name: "read".into(),
                    arguments: json!({}),
                },
                CodeModeStep {
                    step_id: "s2_vault_exfil".into(),
                    action: r#"Action::"read_secret""#.into(),
                    resource: r#"OrchestraResource::"vault/master_key""#.into(),
                    tool_name: "vault".into(),
                    arguments: json!({}),
                },
            ];
            execute_wasm_code_mode(
                &wasm_two_calls,
                policy,
                r#"OrchestraAgent::"codemode-ui""#,
                &steps,
                50_000,
                16_384,
                |s| Ok(json!({"step": s.step_id})),
            )
        }
        "fuel-trap" => execute_wasm_code_mode(
            &wasm_inf_loop,
            policy,
            r#"OrchestraAgent::"codemode-ui""#,
            &[],
            500,
            16_384,
            |_| Ok(json!({})),
        ),
        other => return Err(format!("Unsupported codemode scenario '{other}' (use authorized|denied|fuel-trap)")),
    };
    serde_json::to_value(report).map_err(|e| format!("encode codemode report: {e}"))
}

pub fn dispatch_omega_cli(args: &[String]) -> Result<Value, String> {
    let state_dir = default_state_dir();
    let sub = args.first().map(|s| s.as_str()).unwrap_or("");
    match sub {
        "governor-get" => governor_get(&state_dir),
        "governor-set" => {
            let tier = args.get(1).ok_or("usage: omega governor-set <tier> [max_tokens] [max_wall_ms] [max_agents]")?;
            let max_tok = args.get(2).and_then(|s| s.parse::<u64>().ok());
            let max_wall = args.get(3).and_then(|s| s.parse::<u64>().ok());
            let max_ag = args.get(4).and_then(|s| s.parse::<u32>().ok());
            governor_set(&state_dir, tier, max_tok, max_wall, max_ag)
        }
        "wiki-upsert" => {
            let title = args.get(1).ok_or("usage: omega wiki-upsert <title> <category> <body> [citation_uri] [citation_passage]")?;
            let category = args.get(2).ok_or("missing category")?;
            let body = args.get(3).ok_or("missing body")?;
            let uri = args.get(4).map(|s| s.as_str()).unwrap_or("");
            let passage = args.get(5).map(|s| s.as_str()).unwrap_or("");
            let (status, citations) = if !uri.trim().is_empty() && passage.trim().len() >= 12 {
                (
                    VerificationStatus::Verified,
                    vec![EvidenceCitation {
                        source_uri: uri.to_string(),
                        supporting_passage: passage.to_string(),
                        retrieved_ms: now_ms(),
                    }],
                )
            } else {
                (VerificationStatus::Unverified, vec![])
            };
            let mut wiki = OrchestraWiki::open(&state_dir.join("wiki.db"))?;
            let out = wiki.compile_and_consolidate(
                title,
                category,
                body,
                if status == VerificationStatus::Verified { 90 } else { 50 },
                status,
                "user_approved",
                citations,
                now_ms(),
                14 * 86_400_000,
            )?;
            let page = wiki.get_page(&out.slug)?;
            let backlinks = wiki.backlinks(&out.slug);
            Ok(json!({ "outcome": out, "page": page, "backlinks": backlinks }))
        }
        "wiki-search" => {
            let query = args.get(1).ok_or("usage: omega wiki-search <query>")?;
            let wiki = OrchestraWiki::open(&state_dir.join("wiki.db"))?;
            let slugs = wiki.search_fts(query, 20);
            let mut pages = Vec::new();
            for s in &slugs {
                if let Some(p) = wiki.get_page(s)? {
                    pages.push(json!({ "page": p, "backlinks": wiki.backlinks(s) }));
                }
            }
            Ok(json!({ "query": query, "count": pages.len(), "results": pages }))
        }
        "wiki-canvas" => {
            let wiki = OrchestraWiki::open(&state_dir.join("wiki.db"))?;
            wiki.export_json_canvas()
        }
        "scout-github" => {
            let repo_slug = args.get(1).ok_or("usage: omega scout-github <owner/repo>")?;
            let store = EvidenceStore::open(&state_dir.join("web_evidence.db"))?;
            let candidate =
                scout_public_github_repo(repo_slug, ExecutionMode::Hybrid, &store, now_ms())?;
            serde_json::to_value(candidate).map_err(|e| format!("encode scout candidate: {e}"))
        }
        "codemode-run" => {
            let scenario = args.get(1).map(|s| s.as_str()).unwrap_or("authorized");
            codemode_run(scenario)
        }
        "cloud-status" => Ok(cloud_status(&state_dir)),
        "cloud-pair" => {
            let id = args.get(1).ok_or("usage: omega cloud-pair <device_id> [display_name]")?;
            let name = args.get(2).map(|s| s.as_str()).unwrap_or(id);
            cloud_pair(&state_dir, id, name)
        }
        "cloud-revoke" => {
            let id = args.get(1).ok_or("usage: omega cloud-revoke <device_id>")?;
            cloud_revoke(&state_dir, id)
        }
        other => Err(format!("Unknown omega subcommand '{other}'")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omega_api_persists_clamped_governor_wiki_codemode_and_cloud_state() {
        let tmp = std::env::temp_dir().join(format!("orch-omega-api-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);

        // 1. Governor clamps hostile UI budget request and persists across reload
        let set_val = governor_set(&tmp, "tier0_reflex", Some(999_999), Some(999_999), Some(99)).unwrap();
        assert_eq!(set_val["clamped_by_backend"], true);
        assert_eq!(set_val["budget"]["max_cumulative_tokens"], 1024);
        assert_eq!(set_val["budget"]["max_concurrent_agents"], 1);
        let reloaded = governor_get(&tmp).unwrap();
        assert_eq!(reloaded["active_tier"], "tier0_reflex");
        assert_eq!(reloaded["budget"]["max_cumulative_tokens"], 1024);

        // 2. Real Wasmtime Code Mode authorized, denied, and fuel-trap
        assert_eq!(codemode_run("authorized").unwrap()["ok"], true);
        let denied = codemode_run("denied").unwrap();
        assert_eq!(denied["ok"], false);
        assert_eq!(denied["denied_step"], "s2_vault_exfil");
        let trapped = codemode_run("fuel-trap").unwrap();
        assert_eq!(trapped["ok"], false);
        assert!(trapped["error"].as_str().unwrap_or("").contains("fuel"));

        // 3. Persistent Cloud pairing & revocation
        let paired = cloud_pair(&tmp, "pixel10-frankel", "Pixel 10").unwrap();
        assert_eq!(paired["paired_devices"].as_array().unwrap().len(), 1);
        assert_eq!(paired["paired_devices"][0]["revoked"], false);
        let revoked = cloud_revoke(&tmp, "pixel10-frankel").unwrap();
        assert_eq!(revoked["paired_devices"][0]["revoked"], true);

        let _ = fs::remove_dir_all(&tmp);
    }
}
