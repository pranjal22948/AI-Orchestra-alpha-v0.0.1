// SPDX-License-Identifier: Apache-2.0
//! Strict CLI dispatcher for `orchestra-core shield ...` control-plane commands.
//!
//! Centralizes option parsing via `cli_args::parse_cli_flags` while preserving
//! the explicit `--` boundary between Orchestra options and child-process `argv`
//! for `shield approve` and `shield exec`.

use crate::cli_args::{parse_cli_flags, CliOutcome};
use crate::{enforce, shield, storage};
use serde_json::json;
use std::path::{Path, PathBuf};

const SHIELD_USAGE: &str = "usage: shield default-policy | shield evaluate ACTION RESOURCE [--policy FILE] [--actor NAME] [--audit FILE] | shield audit-verify AUDIT.jsonl | shield approve [flags] -- PROGRAM [ARGS...] | shield exec [flags] -- PROGRAM [ARGS...]";
const APPROVE_EXEC_USAGE: &str = "usage: shield approve [--policy FILE] [--actor NAME] [--audit FILE] [--approvals DB] [--ttl-secs N] -- PROGRAM [ARGS...] | shield exec [--policy FILE] [--actor NAME] [--audit FILE] [--approvals DB] [--approval TOKEN] [--timeout-ms N] [--max-output-bytes N] [--cwd DIR] -- PROGRAM [ARGS...]";

pub(crate) fn run_shield_cli(a: &[String]) -> Result<CliOutcome, String> {
    if a.len() < 2 {
        return Err(SHIELD_USAGE.to_string());
    }
    match a[1].as_str() {
        "default-policy" => {
            let _ = parse_cli_flags(&a[2..], &[], &[])?;
            Ok(CliOutcome::ok(shield::Policy::default_policy().to_json()))
        }
        "sandbox-probe" => {
            let _ = parse_cli_flags(&a[2..], &[], &[])?;
            Ok(CliOutcome::ok(crate::sandbox::probe_bwrap(Path::new("bwrap"))))
        }
        "inspect-skill" if a.len() >= 3 => {
            let _ = parse_cli_flags(&a[3..], &[], &[])?;
            let report = shield::inspect_skill_path(Path::new(&a[2]))?;
            let safe = report["safe"].as_bool().unwrap_or(false);
            Ok(CliOutcome::with_exit(report, if safe { 0 } else { 2 }))
        }
        "cedar-eval" => {
            let parsed = parse_cli_flags(
                &a[2..],
                &["--policy", "--principal", "--action", "--resource"],
                &[],
            )?;
            let policy_path = parsed.require("--policy", "cedar-eval")?;
            let policy_src = std::fs::read_to_string(&policy_path)
                .map_err(|e| format!("cannot read cedar policy {policy_path}: {e}"))?;
            let principal = parsed.require("--principal", "cedar-eval")?;
            let action = parsed.require("--action", "cedar-eval")?;
            let resource = parsed.require("--resource", "cedar-eval")?;
            let out = shield::evaluate_cedar_authorization(
                &policy_src,
                &principal,
                &action,
                &resource,
            )?;
            let allow = out["decision"] == "Allow";
            Ok(CliOutcome::with_exit(out, if allow { 0 } else { 2 }))
        }
        "lint" if a.len() >= 3 => {
            let _ = parse_cli_flags(&a[3..], &[], &[])?;
            let policy = shield::Policy::load(Path::new(&a[2]))?;
            let report = shield::lint_policy(&policy);
            let ok = report["valid"].as_bool().unwrap_or(false);
            Ok(CliOutcome::with_exit(report, if ok { 0 } else { 2 }))
        }
        "evaluate" if a.len() >= 4 => {
            let parsed = parse_cli_flags(&a[4..], &["--policy", "--actor", "--audit"], &[])?;
            let policy = match parsed.get("--policy") {
                Some(p) => shield::Policy::load(Path::new(&p))?,
                None => shield::Policy::default_policy(),
            };
            let actor = parsed.get("--actor").unwrap_or_else(|| "cli".into());
            let decision = shield::evaluate(&policy, &a[2], &a[3])?;
            let mut out = decision.to_json();
            if let Some(audit_path) = parsed.get("--audit") {
                let entry = shield::append_audit(Path::new(&audit_path), &actor, &decision)?;
                out["audit_entry"] = entry.to_json();
            }
            Ok(CliOutcome::ok(out))
        }
        "audit-verify" if a.len() >= 3 => {
            let _ = parse_cli_flags(&a[3..], &[], &[])?;
            Ok(CliOutcome::ok(shield::verify_audit(Path::new(&a[2]))?))
        }
        "approval-request" => {
            let parsed = parse_cli_flags(
                &a[2..],
                &[
                    "--store",
                    "--audit",
                    "--action",
                    "--resource",
                    "--scope",
                    "--requester",
                    "--duration-secs",
                    "--risk",
                    "--reversible",
                    "--content-sha256",
                ],
                &["--irreversible"],
            )?;
            let cfg = storage::StorageConfig::load_or_default(None)?;
            let store_path = parsed
                .get("--store")
                .map(PathBuf::from)
                .unwrap_or_else(|| cfg.audit_dir.join("shield-approvals.json"));
            let audit_path = parsed.get("--audit").map(PathBuf::from);
            let action = parsed.require("--action", "approval-request")?;
            let resource = parsed.require("--resource", "approval-request")?;
            let scope = parsed
                .get("--scope")
                .unwrap_or_else(|| "workspace:default".into());
            let requester_id = parsed
                .get("--requester")
                .unwrap_or_else(|| "desktop-ui".into());
            let duration_secs = parsed
                .get("--duration-secs")
                .and_then(|s| s.parse().ok())
                .unwrap_or(120);
            let risk = parsed.get("--risk").unwrap_or_else(|| {
                if action.starts_with("shell.") {
                    "high".into()
                } else {
                    "medium".into()
                }
            });
            let reversible = match parsed.get("--reversible").as_deref() {
                Some("false") => false,
                Some("true") => true,
                _ => !parsed.has("--irreversible"),
            };
            let content_sha256 = parsed.get("--content-sha256");
            let rec = shield::request_scoped_approval(
                &store_path,
                audit_path.as_deref(),
                shield::ScopedApprovalRequest {
                    action,
                    resource,
                    scope,
                    requester_id,
                    duration_secs,
                    risk,
                    reversible,
                    content_sha256,
                },
            )?;
            Ok(CliOutcome::ok(rec.to_json()))
        }
        "approval-resolve" => {
            let parsed = parse_cli_flags(
                &a[2..],
                &[
                    "--store",
                    "--audit",
                    "--id",
                    "--decision",
                    "--approver",
                    "--reason",
                ],
                &[],
            )?;
            let cfg = storage::StorageConfig::load_or_default(None)?;
            let store_path = parsed
                .get("--store")
                .map(PathBuf::from)
                .unwrap_or_else(|| cfg.audit_dir.join("shield-approvals.json"));
            let audit_path = parsed.get("--audit").map(PathBuf::from);
            let approval_id = parsed.require("--id", "approval-resolve")?;
            let decision = parsed.require("--decision", "approval-resolve")?;
            let approver = parsed
                .get("--approver")
                .unwrap_or_else(|| "operator".into());
            let reason = parsed.get("--reason");
            let out = shield::resolve_scoped_approval(
                &store_path,
                audit_path.as_deref(),
                &approval_id,
                &decision,
                &approver,
                reason.as_deref(),
            )?;
            Ok(CliOutcome::ok(out))
        }
        "approval-list" => {
            let parsed = parse_cli_flags(&a[2..], &["--store"], &[])?;
            let cfg = storage::StorageConfig::load_or_default(None)?;
            let store_path = parsed
                .get("--store")
                .map(PathBuf::from)
                .unwrap_or_else(|| cfg.audit_dir.join("shield-approvals.json"));
            Ok(CliOutcome::ok(shield::list_scoped_approvals(&store_path)?))
        }
        "approval-revoke" => {
            let parsed = parse_cli_flags(
                &a[2..],
                &["--store", "--audit", "--id", "--actor", "--reason"],
                &[],
            )?;
            let cfg = storage::StorageConfig::load_or_default(None)?;
            let store_path = parsed
                .get("--store")
                .map(PathBuf::from)
                .unwrap_or_else(|| cfg.audit_dir.join("shield-approvals.json"));
            let audit_path = parsed.get("--audit").map(PathBuf::from);
            let approval_id = parsed.require("--id", "approval-revoke")?;
            let actor = parsed.get("--actor").unwrap_or_else(|| "operator".into());
            let reason = parsed.get("--reason");
            let rec = shield::revoke_scoped_approval(
                &store_path,
                audit_path.as_deref(),
                &approval_id,
                &actor,
                reason.as_deref(),
            )?;
            Ok(CliOutcome::ok(rec.to_json()))
        }
        "approval-consume" => {
            let parsed = parse_cli_flags(
                &a[2..],
                &[
                    "--store",
                    "--audit",
                    "--id",
                    "--token",
                    "--action",
                    "--resource",
                    "--scope",
                    "--content-sha256",
                    "--nonce",
                ],
                &[],
            )?;
            let cfg = storage::StorageConfig::load_or_default(None)?;
            let store_path = parsed
                .get("--store")
                .map(PathBuf::from)
                .unwrap_or_else(|| cfg.audit_dir.join("shield-approvals.json"));
            let audit_path = parsed.get("--audit").map(PathBuf::from);
            let approval_id = parsed.require("--id", "approval-consume")?;
            let token = parsed.get("--token");
            let action = parsed.require("--action", "approval-consume")?;
            let resource = parsed.require("--resource", "approval-consume")?;
            let scope = parsed.require("--scope", "approval-consume")?;
            let content_sha256 = parsed.get("--content-sha256");
            let nonce = parsed.require("--nonce", "approval-consume")?;
            let rec = shield::consume_scoped_approval(
                &store_path,
                audit_path.as_deref(),
                &approval_id,
                token.as_deref(),
                &action,
                &resource,
                &scope,
                content_sha256.as_deref(),
                &nonce,
            )?;
            Ok(CliOutcome::ok(rec.to_json()))
        }
        "emergency-stop" => {
            let parsed = parse_cli_flags(
                &a[2..],
                &["--store", "--approvals", "--audit", "--actor", "--reason"],
                &[],
            )?;
            let cfg = storage::StorageConfig::load_or_default(None)?;
            let store_path = parsed
                .get("--store")
                .map(PathBuf::from)
                .unwrap_or_else(|| cfg.audit_dir.join("shield-approvals.json"));
            let approvals_db = parsed
                .get("--approvals")
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    store_path
                        .parent()
                        .unwrap_or_else(|| Path::new("."))
                        .join("approvals.db")
                });
            let audit_path = parsed.get("--audit").map(PathBuf::from);
            let actor = parsed.get("--actor").unwrap_or_else(|| "operator".into());
            let reason = parsed
                .get("--reason")
                .unwrap_or_else(|| "manual emergency stop".into());
            let mut out =
                shield::emergency_stop_store(&store_path, audit_path.as_deref(), &actor, &reason)?;
            // SEC-06: Coordinate Emergency Stop across SQLite approvals.db as well.
            let sqlite_revoked = if approvals_db.exists() {
                enforce::revoke_all_approvals(&approvals_db, &actor)?
            } else {
                0
            };
            if let Some(obj) = out.as_object_mut() {
                obj.insert("sqlite_approvals_revoked".into(), json!(sqlite_revoked));
            }
            Ok(CliOutcome::ok(out))
        }
        "approve" | "exec" => {
            let idx = a.iter().position(|s| s == "--");
            let (before, argv): (&[String], Vec<String>) = match idx {
                Some(i) => (&a[..i], a[i + 1..].to_vec()),
                None => (&a[..], Vec::new()),
            };
            if before.len() < 2 || argv.is_empty() {
                return Err(APPROVE_EXEC_USAGE.to_string());
            }
            let allowed: &[&str] = if a[1] == "approve" {
                &[
                    "--policy",
                    "--actor",
                    "--audit",
                    "--approvals",
                    "--ttl-secs",
                ]
            } else {
                &[
                    "--policy",
                    "--actor",
                    "--audit",
                    "--approvals",
                    "--approval",
                    "--timeout-ms",
                    "--max-output-bytes",
                    "--cwd",
                ]
            };
            let bool_flags: &[&str] = if a[1] == "exec" { &["--sandbox"] } else { &[] };
            let parsed = parse_cli_flags(&before[2..], allowed, bool_flags)?;
            let policy = match parsed.get("--policy") {
                Some(p) => shield::Policy::load(Path::new(&p))?,
                None => shield::Policy::default_policy(),
            };
            let audit = parsed.get("--audit").map(PathBuf::from);
            let approvals_db = parsed
                .get("--approvals")
                .map(PathBuf::from)
                .unwrap_or_else(enforce::default_approvals_db);
            if a[1] == "approve" {
                let actor = parsed.get("--actor").unwrap_or_else(|| "approver".into());
                let ttl_secs = parsed.get_u64_or(
                    "--ttl-secs",
                    enforce::default_ttl_secs(),
                    "shield approve",
                )?;
                let req = enforce::ApproveRequest {
                    argv,
                    policy,
                    approver: actor,
                    audit,
                    approvals_db,
                    ttl_secs,
                };
                let out = enforce::approve_request(&req).map_err(|e| e.to_string())?;
                Ok(CliOutcome::ok(out))
            } else {
                let actor = parsed.get("--actor").unwrap_or_else(|| "cli".into());
                let timeout_ms = parsed.get_u64_or(
                    "--timeout-ms",
                    enforce::default_timeout_ms(),
                    "shield exec",
                )?;
                let max_output_bytes = match parsed.get("--max-output-bytes") {
                    Some(raw) => raw.parse().map_err(|_| {
                        "shield exec --max-output-bytes must be an unsigned integer".to_string()
                    })?,
                    None => enforce::default_max_output_bytes(),
                };
                let cwd = parsed.get("--cwd").map(PathBuf::from).unwrap_or_else(|| {
                    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
                });
                let req = enforce::ExecRequest {
                    argv,
                    policy,
                    actor,
                    audit,
                    approvals_db,
                    approval_token: parsed.get("--approval"),
                    timeout_ms,
                    max_output_bytes,
                    cwd,
                };
                let out = enforce::exec_request_with_sandbox(&req, parsed.has("--sandbox"))
                    .map_err(|e| e.to_string())?;
                let status = out["status"].as_str().unwrap_or("");
                let exit_code: i32 = match status {
                    "success" => 0,
                    "timed_out" => 124,
                    "failed" => out["exit_code"].as_i64().unwrap_or(2) as i32,
                    _ => 2,
                };
                Ok(CliOutcome::with_exit(out, exit_code))
            }
        }
        _ => Err(SHIELD_USAGE.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|v| (*v).to_string()).collect()
    }

    #[test]
    fn shield_cli_rejects_unknown_flags_and_preserves_positional_boundaries() {
        // default-policy rejects stray flags
        assert!(run_shield_cli(&s(&["shield", "default-policy", "--evil", "1"])).is_err());

        // evaluate treats positional flag-like RESOURCE as data
        let res = run_shield_cli(&s(&["shield", "evaluate", "shell.exec", "--policy"]))
            .expect("positional flag-like resource must succeed");
        assert_eq!(res.exit_code, 0);
        assert_eq!(res.output["resource"].as_str(), Some("--policy"));

        // approve requires '--' delimiter and non-empty child argv
        assert!(run_shield_cli(&s(&["shield", "approve", "--actor", "op"])).is_err());
        assert!(run_shield_cli(&s(&["shield", "approve", "--"])).is_err());

        // exec rejects unknown flags before '--'
        assert!(
            run_shield_cli(&s(&["shield", "exec", "--evil", "1", "--", "echo", "hi"])).is_err()
        );
    }
}
