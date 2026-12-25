// SPDX-License-Identifier: Apache-2.0
//! Strict CLI dispatcher for `orchestra-core vex ...` subcommands.
//!
//! Replaces legacy `windows(2)` option scanning with `cli_args::parse_cli_flags`
//! strictly after fixed positional arguments (`DB`, optional `QUERY`/`TASK`/`ID`)
//! so untrusted search queries or paths can never inject flags.

use crate::cli_args::parse_cli_flags;
use crate::vex;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const VEX_USAGE: &str = "usage: vex add DB --task T --model M --outcome verified_success|failed|unverified [--strategy S] --verifier V --evidence E [--tokens N] [--latency-ms N] | vex list DB [--limit N] [--outcome X] | vex verify DB | vex stats DB | vex recommend DB TASK [--limit N] | vex quarantine DB ID --reason R | vex delete DB ID | vex expire DB --older-than-secs N [--keep-verified]";

pub(crate) fn run_vex_cli(args: &[String]) -> Result<Value, String> {
    if args.len() < 3 {
        return Err(VEX_USAGE.to_string());
    }
    let db = Path::new(&args[2]);
    match args[1].as_str() {
        "add" => {
            let flags = parse_cli_flags(
                &args[3..],
                &[
                    "--task",
                    "--model",
                    "--strategy",
                    "--outcome",
                    "--verifier",
                    "--evidence",
                    "--tokens",
                    "--latency-ms",
                    "--project",
                    "--supersedes-id",
                    "--source-uri",
                    "--session-id",
                    "--actor",
                ],
                &[],
            )?;
            let input = vex::NewExperience {
                task: flags.require("--task", "vex add")?,
                model: flags.require("--model", "vex add")?,
                strategy: flags
                    .get("--strategy")
                    .unwrap_or_else(|| "single_agent".into()),
                outcome: flags.require("--outcome", "vex add")?,
                verifier: flags.get("--verifier").unwrap_or_default(),
                evidence: flags.get("--evidence").unwrap_or_default(),
                tokens: flags.get("--tokens").and_then(|s| s.parse().ok()),
                latency_ms: flags.get("--latency-ms").and_then(|s| s.parse().ok()),
            };
            let project_id = flags.get("--project");
            let supersedes_id = flags.get("--supersedes-id").and_then(|s| s.parse().ok());
            let source_uri = flags.get("--source-uri");
            let session_id = flags.get("--session-id");
            let actor = flags.get("--actor");
            let conn = vex::open(db)?;
            let rec = if project_id.is_some()
                || supersedes_id.is_some()
                || source_uri.is_some()
                || session_id.is_some()
                || actor.is_some()
            {
                vex::add_experience_with_provenance(
                    &conn,
                    &input,
                    &vex::ExperienceProvenance {
                        project_id,
                        supersedes_id,
                        source_uri,
                        session_id,
                        actor,
                    },
                )?
            } else {
                vex::add_experience(&conn, &input)?
            };
            Ok(rec.to_json())
        }
        "list" => {
            let flags = parse_cli_flags(
                &args[3..],
                &["--limit", "--outcome", "--model", "--project", "--status"],
                &[],
            )?;
            let limit = flags
                .get("--limit")
                .and_then(|s| s.parse().ok())
                .unwrap_or(20);
            let filter = vex::VexFilter {
                outcome: flags.get("--outcome"),
                model: flags.get("--model"),
                project_id: flags.get("--project"),
                status: flags.get("--status"),
                limit,
            };
            let conn = vex::open(db)?;
            let rows = vex::list_experiences_filtered(&conn, &filter)?;
            Ok(json!({
                "count": rows.len(),
                "experiences": rows.iter().map(|r| r.to_json()).collect::<Vec<_>>(),
            }))
        }
        "search" if args.len() >= 4 => {
            let flags = parse_cli_flags(
                &args[4..],
                &["--limit", "--outcome", "--model", "--project", "--status"],
                &[],
            )?;
            let limit = flags
                .get("--limit")
                .and_then(|s| s.parse().ok())
                .unwrap_or(20);
            let filter = vex::VexFilter {
                outcome: flags.get("--outcome"),
                model: flags.get("--model"),
                project_id: flags.get("--project"),
                status: flags.get("--status"),
                limit,
            };
            let conn = vex::open(db)?;
            let rows = vex::search_experiences_filtered(&conn, &args[3], &filter)?;
            Ok(json!({
                "count": rows.len(),
                "fts5": true,
                "query": args[3],
                "experiences": rows.iter().map(|r| r.to_json()).collect::<Vec<_>>(),
            }))
        }
        "verify" => {
            let flags = parse_cli_flags(&args[3..], &["--audit", "--actor"], &[])?;
            let audit = flags.get("--audit").map(PathBuf::from);
            let actor = flags.get("--actor").unwrap_or_else(|| "vex-cli".into());
            let conn = vex::open(db)?;
            vex::verify_chain_with_audit(&conn, audit.as_deref(), &actor)
        }
        "history" if args.len() >= 4 => {
            let _ = parse_cli_flags(&args[4..], &[], &[])?;
            let id: i64 = args[3]
                .parse()
                .map_err(|_| "vex history requires a numeric experience id".to_string())?;
            let conn = vex::open(db)?;
            let rows = vex::revision_history(&conn, id)?;
            Ok(json!({
                "count": rows.len(),
                "history": rows.iter().map(|r| r.to_json()).collect::<Vec<_>>(),
            }))
        }
        "stats" => {
            let _ = parse_cli_flags(&args[3..], &[], &[])?;
            let conn = vex::open(db)?;
            vex::stats(&conn)
        }
        "recommend" if args.len() >= 4 => {
            let flags = parse_cli_flags(&args[4..], &["--limit"], &[])?;
            let limit = flags
                .get("--limit")
                .and_then(|s| s.parse().ok())
                .unwrap_or(3);
            let conn = vex::open(db)?;
            vex::recommend(&conn, &args[3], limit)
        }
        "quarantine" if args.len() >= 4 => {
            let flags = parse_cli_flags(&args[4..], &["--reason"], &[])?;
            let id: i64 = args[3]
                .parse()
                .map_err(|_| "vex quarantine requires a numeric experience id".to_string())?;
            let reason = flags.require("--reason", "vex quarantine")?;
            let conn = vex::open(db)?;
            vex::quarantine_experience(&conn, id, &reason)
        }
        "delete" if args.len() >= 4 => {
            let _ = parse_cli_flags(&args[4..], &[], &[])?;
            let id: i64 = args[3]
                .parse()
                .map_err(|_| "vex delete requires a numeric experience id".to_string())?;
            let conn = vex::open(db)?;
            vex::delete_experience(&conn, id)
        }
        "expire" => {
            let flags = parse_cli_flags(&args[3..], &["--older-than-secs"], &["--keep-verified"])?;
            let older_than_secs: u64 = flags
                .get("--older-than-secs")
                .and_then(|s| s.parse().ok())
                .ok_or_else(|| "vex expire requires --older-than-secs N".to_string())?;
            let keep_verified = flags.has("--keep-verified");
            let conn = vex::open(db)?;
            vex::expire_experiences(&conn, older_than_secs, keep_verified)
        }
        _ => Err(VEX_USAGE.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|v| (*v).to_string()).collect()
    }

    fn temp_db(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "orch-vex-cli-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir.join("vex.sqlite")
    }

    #[test]
    fn vex_cli_blocks_flag_injection_duplicates_and_unknown_options() {
        let db = temp_db("sec");
        let db_s = db.to_str().unwrap();

        // Unknown flag on list rejected
        assert!(run_vex_cli(&s(&["vex", "list", db_s, "--evil", "1"])).is_err());

        // Duplicate --limit rejected
        assert!(
            run_vex_cli(&s(&["vex", "list", db_s, "--limit", "5", "--limit", "10"])).is_err()
        );

        // Stray extra option on stats rejected
        assert!(run_vex_cli(&s(&["vex", "stats", db_s, "--limit", "5"])).is_err());

        // Duplicate --keep-verified rejected
        assert!(run_vex_cli(&s(&[
            "vex",
            "expire",
            db_s,
            "--older-than-secs",
            "60",
            "--keep-verified",
            "--keep-verified"
        ]))
        .is_err());

        // Positional search query that looks like a flag is treated as query, NOT parsed as option
        let res = run_vex_cli(&s(&["vex", "search", db_s, "--limit", "--limit", "5"]))
            .expect("flag-like positional query must be accepted safely");
        assert_eq!(res["query"].as_str(), Some("--limit"));
        assert_eq!(res["count"].as_u64(), Some(0));

        let _ = std::fs::remove_dir_all(db.parent().unwrap());
    }

    #[test]
    fn vex_cli_round_trip_add_list_search_stats_verify() {
        let db = temp_db("rt");
        let db_s = db.to_str().unwrap();

        let added = run_vex_cli(&s(&[
            "vex",
            "add",
            db_s,
            "--task",
            "stabilize cli parser",
            "--model",
            "qwen2.5:0.5b",
            "--outcome",
            "verified_success",
            "--verifier",
            "cargo-test",
            "--evidence",
            "all tests green",
            "--tokens",
            "42",
            "--latency-ms",
            "120",
        ]))
        .expect("vex add should succeed");
        assert!(added["id"].as_i64().unwrap_or(0) > 0);

        let listed = run_vex_cli(&s(&["vex", "list", db_s, "--limit", "10"]))
            .expect("vex list should succeed");
        assert_eq!(listed["count"].as_u64(), Some(1));

        let searched = run_vex_cli(&s(&["vex", "search", db_s, "stabilize", "--limit", "5"]))
            .expect("vex search should succeed");
        assert_eq!(searched["count"].as_u64(), Some(1));

        let stats = run_vex_cli(&s(&["vex", "stats", db_s])).expect("vex stats should succeed");
        assert_eq!(stats["total"].as_u64(), Some(1));

        let verified =
            run_vex_cli(&s(&["vex", "verify", db_s])).expect("vex verify should succeed");
        assert_eq!(verified["valid"].as_bool(), Some(true));

        let _ = std::fs::remove_dir_all(db.parent().unwrap());
    }
}
