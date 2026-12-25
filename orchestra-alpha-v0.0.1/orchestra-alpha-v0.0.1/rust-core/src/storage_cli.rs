// SPDX-License-Identifier: Apache-2.0
//! Strict CLI dispatcher for `orchestra-core storage ...` and
//! `orchestra-core memory-fabric ...` commands.
//!
//! Keeps storage and Memory Fabric domain logic in `storage.rs` and
//! `memory_fabric.rs` while enforcing strict option boundaries via
//! `cli_args::parse_cli_flags`.

use crate::cli_args::{parse_cli_flags, CliOutcome, ParsedCliFlags};
use crate::{memory_fabric, storage};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::path::PathBuf;

fn contains_personal_or_traversal_marker(val: &str) -> bool {
    let low = val.to_ascii_lowercase();
    val.contains("..")
        || val.contains('\\')
        || low.contains("/.ssh")
        || low.starts_with(".ssh/")
        || low.contains("/.aws")
        || low.starts_with(".aws/")
        || low.contains("/.gnupg")
        || low.starts_with(".gnupg/")
        || low.contains("/.env")
        || low.starts_with(".env")
        || low.contains("/etc/passwd")
        || low.contains("id_rsa")
        || low.starts_with("~/")
}

fn build_cache_key(parsed: &ParsedCliFlags, raw_context: &str) -> memory_fabric::CacheKey {
    let mut h = Sha256::new();
    h.update(raw_context.as_bytes());
    let context_hash = format!("{:x}", h.finalize());
    memory_fabric::CacheKey {
        model_id: parsed.get("--model").unwrap_or_else(|| "unknown".into()),
        model_revision: parsed.get("--revision").unwrap_or_else(|| "default".into()),
        quantization: parsed.get("--quant").unwrap_or_else(|| "none".into()),
        tokenizer_id: parsed
            .get("--tokenizer")
            .unwrap_or_else(|| "default".into()),
        backend: parsed
            .get("--backend")
            .unwrap_or_else(|| "application".into()),
        cache_kind: parsed
            .get("--kind")
            .unwrap_or_else(|| "verified_response".into()),
        context_hash,
        scope: parsed.get("--scope").unwrap_or_else(|| "default".into()),
    }
}

pub(crate) fn run_storage_cli(a: &[String]) -> Result<CliOutcome, String> {
    if a.len() < 2 {
        return Err("storage/memory-fabric requires a subcommand".to_string());
    }
    match a[0].as_str() {
        "storage" => run_storage_subcommand(a),
        "memory-fabric" => run_memory_fabric_subcommand(a),
        other => Err(format!("unknown storage CLI command: {other}")),
    }
}

fn run_storage_subcommand(a: &[String]) -> Result<CliOutcome, String> {
    let allowed: &[&str] = match a[1].as_str() {
        "guard" => &["--config", "--op", "--path", "--required-bytes"],
        _ => &["--config"],
    };
    let parsed = parse_cli_flags(&a[2..], allowed, &[])?;
    let cfg_path = parsed.get("--config").map(PathBuf::from);
    let cfg = storage::StorageConfig::load_or_default(cfg_path.as_deref())?;
    match a[1].as_str() {
        "status" => Ok(CliOutcome::ok(storage::storage_status_json(&cfg))),
        "init" => {
            let created = cfg.init_layout()?;
            let saved = cfg.save_atomic(cfg_path.as_deref())?;
            Ok(CliOutcome::ok(json!({
                "initialized": true,
                "created_dirs": created,
                "config_path": saved.to_string_lossy(),
            })))
        }
        "env" => Ok(CliOutcome::ok(json!({
            "env_overrides": cfg.process_env_overrides(),
        }))),
        "guard" => {
            let op_raw = parsed.get("--op").unwrap_or_else(|| "data_write".into());
            let op = storage::StorageOpKind::parse(&op_raw).ok_or_else(|| {
                "invalid --op (remote|data_write|system_write|model_download|cache_write|database_write|temp_write)".to_string()
            })?;
            let target = parsed
                .get("--path")
                .map(PathBuf::from)
                .unwrap_or_else(|| cfg.data_root.clone());
            let req = parsed.get_u64_or("--required-bytes", 0, "storage guard")?;
            let decision = storage::evaluate_volume_guard(&cfg, op, &target, req);
            let exit_code = if decision.allowed { 0 } else { 2 };
            Ok(CliOutcome::with_exit(decision.to_json(), exit_code))
        }
        other => Err(format!(
            "unknown storage subcommand: {other} (expected status|init|env|guard)"
        )),
    }
}

fn run_memory_fabric_subcommand(a: &[String]) -> Result<CliOutcome, String> {
    let (opt_slice, allowed): (&[String], &[&str]) = match a[1].as_str() {
        "status" | "evict" | "verify" => (&a[2..], &["--root", "--max-bytes", "--ttl-secs"]),
        "delete" if a.len() >= 3 => (&a[3..], &["--root", "--max-bytes", "--ttl-secs"]),
        "put" => (
            &a[2..],
            &[
                "--root",
                "--max-bytes",
                "--ttl-secs",
                "--text",
                "--context",
                "--model",
                "--revision",
                "--quant",
                "--tokenizer",
                "--backend",
                "--kind",
                "--scope",
            ],
        ),
        "get" => (
            &a[2..],
            &[
                "--root",
                "--max-bytes",
                "--ttl-secs",
                "--context",
                "--model",
                "--revision",
                "--quant",
                "--tokenizer",
                "--backend",
                "--kind",
                "--scope",
            ],
        ),
        other => {
            return Err(format!(
                "unknown memory-fabric subcommand: {other} (expected status|evict|verify|delete|put|get)"
            ))
        }
    };
    let parsed = parse_cli_flags(opt_slice, allowed, &[])?;
    let cfg = storage::StorageConfig::load_or_default(None)?;
    let root = parsed
        .get("--root")
        .map(PathBuf::from)
        .unwrap_or_else(|| cfg.memory_fabric_dir.clone());
    let max_bytes = parsed.get_u64_or("--max-bytes", cfg.max_cache_bytes, "memory-fabric")?;
    let ttl_secs = parsed.get_u64_or("--ttl-secs", cfg.cache_ttl_secs, "memory-fabric")?;
    let mf = memory_fabric::MemoryFabric::new(root, max_bytes, ttl_secs);
    match a[1].as_str() {
        "status" => Ok(CliOutcome::ok(mf.status()?)),
        "evict" => Ok(CliOutcome::ok(mf.evict()?)),
        "verify" => {
            let v = mf.verify_all()?;
            let exit_code = if v["all_valid"].as_bool() == Some(true) {
                0
            } else {
                2
            };
            Ok(CliOutcome::with_exit(v, exit_code))
        }
        "delete" if a.len() >= 3 => {
            let removed = mf.delete(&a[2])?;
            Ok(CliOutcome::ok(json!({
                "deleted": removed,
                "key_hash": a[2],
            })))
        }
        "put" => {
            let text = parsed.require("--text", "memory-fabric put")?;
            let raw_context = parsed.get("--context").unwrap_or_else(|| text.clone());
            if contains_personal_or_traversal_marker(&raw_context)
                || memory_fabric::payload_contains_secret(raw_context.as_bytes()).is_some()
            {
                return Err(
                    "memory-fabric put rejected --context containing personal path, traversal, or secret marker".to_string(),
                );
            }
            let key = build_cache_key(&parsed, &raw_context);
            Ok(CliOutcome::ok(mf.put(
                &key,
                text.as_bytes(),
                Some(ttl_secs),
                Some(&cfg),
            )?))
        }
        "get" => {
            let ctx = parsed.require("--context", "memory-fabric get")?;
            let key = build_cache_key(&parsed, &ctx);
            match mf.get(&key)? {
                Some(bytes) => Ok(CliOutcome::ok(json!({
                    "hit": true,
                    "key_hash": key.digest_hex(),
                    "size_bytes": bytes.len(),
                    "text": String::from_utf8_lossy(&bytes),
                }))),
                None => Ok(CliOutcome::ok(json!({
                    "hit": false,
                    "key_hash": key.digest_hex(),
                }))),
            }
        }
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|v| (*v).to_string()).collect()
    }

    #[test]
    fn storage_cli_validates_flags_and_blocks_personal_context_markers() {
        assert!(run_storage_cli(&s(&["storage", "status", "--evil", "1"])).is_err());
        assert!(run_storage_cli(&s(&["storage", "guard", "--required-bytes", "abc"])).is_err());
        assert!(run_storage_cli(&s(&[
            "memory-fabric",
            "put",
            "--text",
            "ok",
            "--context",
            "~/.ssh/id_rsa",
        ]))
        .is_err());
        let st = run_storage_cli(&s(&["storage", "status"])).expect("storage status succeeds");
        assert_eq!(st.exit_code, 0);
        assert!(st.output.is_object());
    }
}
