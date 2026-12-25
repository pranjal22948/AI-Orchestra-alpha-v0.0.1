// SPDX-License-Identifier: Apache-2.0
//! Narrow native subprocess execution boundary for `orchestra-core` and `git`.
//!
//! Centralizes trusted binary resolution, structured argv passing (zero shell
//! interpolation), environment sanitization (removing `ORCHESTRA_OPERATOR_APPROVAL_SECRET`),
//! and consistent JSON output / error extraction.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

pub(crate) const OPERATOR_APPROVAL_SECRET_ENV: &str = "ORCHESTRA_OPERATOR_APPROVAL_SECRET";

pub(crate) fn resolve_core_bin() -> PathBuf {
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

/// Builds an `orchestra-core` `Command` with sensitive host secrets removed from
/// the child environment.
pub(crate) fn core_command() -> Command {
    let mut cmd = Command::new(resolve_core_bin());
    cmd.env_remove(OPERATOR_APPROVAL_SECRET_ENV);
    cmd
}

/// Builds a `git -C <root>` `Command` with sensitive host secrets removed from
/// the child environment.
pub(crate) fn git_command(root: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.env_remove(OPERATOR_APPROVAL_SECRET_ENV);
    cmd.arg("-C").arg(root);
    cmd
}

/// Runs `orchestra-core` with structured `args`, requires a zero exit status,
/// and parses stdout as JSON.
pub(crate) fn run_core_json<I, S>(args: I, label: &str) -> Result<serde_json::Value, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let out = core_command()
        .args(args)
        .output()
        .map_err(|e| format!("failed to run {label}: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("{label} failed")
        } else {
            stderr
        });
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("invalid {label} JSON: {e}"))
}

/// Runs `orchestra-core` with structured `args` for commands that emit structured
/// JSON on stdout even when returning a non-zero exit code (e.g. `verify` / `verify-lease`).
pub(crate) fn run_core_json_allow_nonzero<I, S>(
    args: I,
    label: &str,
) -> Result<serde_json::Value, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let out = core_command()
        .args(args)
        .output()
        .map_err(|e| format!("failed to run {label}: {e}"))?;
    if out.stdout.is_empty() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("{label} failed")
        } else {
            stderr
        });
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("invalid {label} JSON: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_command_strips_operator_approval_secret_from_child_env() {
        #[cfg(unix)]
        {
            let mut probe = Command::new("env");
            probe.env(OPERATOR_APPROVAL_SECRET_ENV, "synthetic-do-not-inherit");
            probe.env_remove(OPERATOR_APPROVAL_SECRET_ENV);
            let out = probe.output().expect("spawn env");
            let text = String::from_utf8_lossy(&out.stdout);
            assert!(
                !text.contains("synthetic-do-not-inherit"),
                "removed approval secret must not appear in child env"
            );
        }
        // Verify core_command() explicitly configures env_remove for the secret key
        let cmd = core_command();
        let has_removed = cmd
            .get_envs()
            .any(|(k, v)| k == OsStr::new(OPERATOR_APPROVAL_SECRET_ENV) && v.is_none());
        assert!(
            has_removed,
            "core_command() must explicitly remove ORCHESTRA_OPERATOR_APPROVAL_SECRET"
        );
        let gcmd = git_command(Path::new("."));
        let git_removed = gcmd
            .get_envs()
            .any(|(k, v)| k == OsStr::new(OPERATOR_APPROVAL_SECRET_ENV) && v.is_none());
        assert!(
            git_removed,
            "git_command() must explicitly remove ORCHESTRA_OPERATOR_APPROVAL_SECRET"
        );
    }
}
