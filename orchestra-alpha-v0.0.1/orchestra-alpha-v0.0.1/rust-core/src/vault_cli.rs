// SPDX-License-Identifier: Apache-2.0
//! Strict CLI dispatcher for `orchestra-core vault ...` subcommands.
//!
//! Replaces legacy `windows(2)` option scanning with `cli_args::parse_cli_flags`
//! so unknown options, duplicate flags, and injected option tokens are rejected
//! fail-closed while preserving all Vault and Tauri caller contracts.

use crate::cli_args::parse_cli_flags;
use crate::vault;
use serde_json::Value;
use std::path::PathBuf;

pub(crate) fn run_vault_cli(args: &[String]) -> Result<Value, String> {
    let sub = args
        .get(1)
        .map(String::as_str)
        .ok_or_else(|| "vault requires a subcommand".to_string())?;
    let opts = &args[2..];

    match sub {
        "list" => {
            let flags = parse_cli_flags(opts, &["--data-root"], &[])?;
            let data_root = flags.get("--data-root").map(PathBuf::from);
            vault::list_vault_state(data_root.as_deref())
        }
        "register-synthetic" => {
            let flags = parse_cli_flags(
                opts,
                &["--data-root", "--label", "--scope", "--kind", "--handle"],
                &[],
            )?;
            let data_root = flags.get("--data-root").map(PathBuf::from);
            let label = flags.require("--label", "vault register-synthetic")?;
            let scope = flags.require("--scope", "vault register-synthetic")?;
            let kind = flags.get("--kind").unwrap_or_else(|| "api_key".into());
            let handle = flags.get("--handle");
            vault::register_synthetic_handle(
                data_root.as_deref(),
                &label,
                &scope,
                &kind,
                handle.as_deref(),
            )
            .map(|r| r.to_json())
        }
        "issue-lease" => {
            let flags = parse_cli_flags(
                opts,
                &[
                    "--data-root",
                    "--handle",
                    "--scope",
                    "--session",
                    "--op",
                    "--ttl-secs",
                ],
                &[],
            )?;
            let data_root = flags.get("--data-root").map(PathBuf::from);
            let handle = flags.require("--handle", "vault issue-lease")?;
            let scope = flags.require("--scope", "vault issue-lease")?;
            let session = flags.require("--session", "vault issue-lease")?;
            let op = flags.require("--op", "vault issue-lease")?;
            let ttl_secs = flags
                .get("--ttl-secs")
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(60);
            vault::issue_lease(
                data_root.as_deref(),
                &handle,
                &scope,
                &session,
                &op,
                ttl_secs,
            )
            .map(|r| r.to_json())
        }
        "verify-lease" => {
            let flags = parse_cli_flags(
                opts,
                &[
                    "--data-root",
                    "--lease-id",
                    "--scope",
                    "--session",
                    "--op",
                    "--nonce",
                ],
                &[],
            )?;
            let data_root = flags.get("--data-root").map(PathBuf::from);
            let lease_id = flags.require("--lease-id", "vault verify-lease")?;
            let scope = flags.require("--scope", "vault verify-lease")?;
            let session = flags.require("--session", "vault verify-lease")?;
            let op = flags.require("--op", "vault verify-lease")?;
            let nonce = flags.require("--nonce", "vault verify-lease")?;
            vault::verify_lease(
                data_root.as_deref(),
                &lease_id,
                &scope,
                &session,
                &op,
                &nonce,
            )
            .map(|r| r.to_json())
        }
        "revoke-lease" => {
            let flags = parse_cli_flags(opts, &["--data-root", "--lease-id"], &[])?;
            let data_root = flags.get("--data-root").map(PathBuf::from);
            let lease_id = flags.require("--lease-id", "vault revoke-lease")?;
            vault::revoke_lease(data_root.as_deref(), &lease_id).map(|r| r.to_json())
        }
        other => Err(format!(
            "unknown vault subcommand: {other} (expected list|register-synthetic|issue-lease|verify-lease|revoke-lease)"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|v| (*v).to_string()).collect()
    }

    #[test]
    fn vault_cli_rejects_duplicate_unknown_and_injected_flags() {
        // Duplicate --data-root must fail closed
        let dup = run_vault_cli(&s(&[
            "vault",
            "list",
            "--data-root",
            "/tmp/a",
            "--data-root",
            "/tmp/b",
        ]));
        assert!(dup.is_err(), "duplicate --data-root must be rejected");

        // Unknown flag rejected
        let unk = run_vault_cli(&s(&["vault", "list", "--evil", "1"]));
        assert!(unk.is_err(), "unknown flag must be rejected");

        // Missing value rejected
        let miss = run_vault_cli(&s(&["vault", "revoke-lease", "--lease-id"]));
        assert!(miss.is_err(), "missing value must be rejected");

        // Flag injection via value followed by extra token rejected
        let inj = run_vault_cli(&s(&[
            "vault",
            "revoke-lease",
            "--lease-id",
            "--data-root",
            "/tmp/evil",
        ]));
        assert!(inj.is_err(), "trailing injected path must be rejected");

        // Unknown subcommand rejected
        let bad_sub = run_vault_cli(&s(&["vault", "dump-secrets"]));
        assert!(bad_sub.is_err());
    }

    #[test]
    fn vault_cli_list_succeeds_in_isolated_temp_root() {
        let dir = std::env::temp_dir().join(format!(
            "orch-vault-cli-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let res = run_vault_cli(&s(&["vault", "list", "--data-root", dir.to_str().unwrap()]));
        let _ = std::fs::remove_dir_all(&dir);
        let val = res.expect("vault list should succeed");
        assert!(val.is_object(), "vault list returns JSON object");
    }
}
