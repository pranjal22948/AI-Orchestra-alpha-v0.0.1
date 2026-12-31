// SPDX-License-Identifier: Apache-2.0
//! Narrow native subprocess execution boundary for `orchestra-core` and `git`.
//!
//! Centralizes trusted binary resolution, structured argv passing (zero shell
//! interpolation), environment sanitization (removing `ORCHESTRA_OPERATOR_APPROVAL_SECRET`),
//! and consistent JSON output / error extraction.

use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

pub(crate) const OPERATOR_APPROVAL_SECRET_ENV: &str = "ORCHESTRA_OPERATOR_APPROVAL_SECRET";
pub(crate) const DEFAULT_CORE_TIMEOUT: Duration = Duration::from_secs(30);
pub(crate) const MAX_CORE_STDOUT_BYTES: usize = 4 * 1024 * 1024;
pub(crate) const MAX_CORE_STDERR_BYTES: usize = 64 * 1024;

struct BoundedCommandOutput {
    status: ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    stdout_truncated: bool,
}

fn read_stream_bounded<R: Read>(mut reader: R, limit: usize) -> (Vec<u8>, bool) {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    let mut truncated = false;
    loop {
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                let remaining = limit.saturating_sub(buf.len());
                if n <= remaining {
                    buf.extend_from_slice(&chunk[..n]);
                } else {
                    if remaining > 0 {
                        buf.extend_from_slice(&chunk[..remaining]);
                    }
                    truncated = true;
                    break;
                }
            }
            Err(_) => break,
        }
    }
    (buf, truncated)
}

fn run_command_bounded(
    mut cmd: Command,
    timeout: Duration,
    max_stdout: usize,
    max_stderr: usize,
    label: &str,
) -> Result<BoundedCommandOutput, String> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("failed to run {label}: {e}"))?;

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let stdout_thread = std::thread::spawn(move || match stdout_pipe {
        Some(pipe) => read_stream_bounded(pipe, max_stdout),
        None => (Vec::new(), false),
    });
    let stderr_thread = std::thread::spawn(move || match stderr_pipe {
        Some(pipe) => read_stream_bounded(pipe, max_stderr),
        None => (Vec::new(), false),
    });

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = stdout_thread.join();
                    let _ = stderr_thread.join();
                    return Err(format!("{label} timed out after {}ms", timeout.as_millis()));
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_thread.join();
                let _ = stderr_thread.join();
                return Err(format!("failed waiting for {label}: {e}"));
            }
        }
    };

    let (stdout, stdout_truncated) = stdout_thread.join().unwrap_or_else(|_| (Vec::new(), false));
    let (stderr, _) = stderr_thread.join().unwrap_or_else(|_| (Vec::new(), false));
    Ok(BoundedCommandOutput {
        status,
        stdout,
        stderr,
        stdout_truncated,
    })
}

fn run_json_command(
    cmd: Command,
    timeout: Duration,
    max_stdout: usize,
    max_stderr: usize,
    allow_nonzero: bool,
    label: &str,
) -> Result<serde_json::Value, String> {
    let out = run_command_bounded(cmd, timeout, max_stdout, max_stderr, label)?;
    if out.stdout_truncated {
        return Err(format!("{label} output exceeded {max_stdout} byte limit"));
    }
    if !allow_nonzero && !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("{label} failed")
        } else {
            stderr
        });
    }
    if allow_nonzero && out.stdout.is_empty() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("{label} failed")
        } else {
            stderr
        });
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("invalid {label} JSON: {e}"))
}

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

/// Builds a hardened `git -C <root>` `Command` with sensitive host secrets removed
/// and repository-controlled hooks, fsmonitor, external diff helpers, and pagers
/// neutralized so untrusted repositories cannot execute arbitrary commands.
pub(crate) fn git_command(root: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.env_remove(OPERATOR_APPROVAL_SECRET_ENV);
    cmd.env("GIT_CONFIG_NOSYSTEM", "1");
    cmd.env("GIT_TERMINAL_PROMPT", "0");
    cmd.args([
        "-c",
        "core.hooksPath=/dev/null",
        "-c",
        "core.fsmonitor=false",
        "-c",
        "diff.external=",
        "-c",
        "core.pager=cat",
    ]);
    cmd.arg("-C").arg(root);
    cmd
}

/// Runs `orchestra-core` with structured `args`, requires a zero exit status,
/// enforces bounded output and an execution deadline, and parses stdout as JSON.
pub(crate) fn run_core_json<I, S>(args: I, label: &str) -> Result<serde_json::Value, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut cmd = core_command();
    cmd.args(args);
    run_json_command(
        cmd,
        DEFAULT_CORE_TIMEOUT,
        MAX_CORE_STDOUT_BYTES,
        MAX_CORE_STDERR_BYTES,
        false,
        label,
    )
}

/// Runs `orchestra-core` with structured `args` for commands that emit structured
/// JSON on stdout even when returning a non-zero exit code (e.g. `verify` / `verify-lease`),
/// enforcing bounded output and an execution deadline.
pub(crate) fn run_core_json_allow_nonzero<I, S>(
    args: I,
    label: &str,
) -> Result<serde_json::Value, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut cmd = core_command();
    cmd.args(args);
    run_json_command(
        cmd,
        DEFAULT_CORE_TIMEOUT,
        MAX_CORE_STDOUT_BYTES,
        MAX_CORE_STDERR_BYTES,
        true,
        label,
    )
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

    #[test]
    fn bounded_json_runner_handles_valid_malformed_nonzero_oversized_and_timeout() {
        #[cfg(unix)]
        {
            // 1. Valid JSON
            let mut ok_cmd = Command::new("printf");
            ok_cmd.arg(r#"{"ok":true,"n":7}"#);
            let parsed = run_json_command(
                ok_cmd,
                Duration::from_secs(2),
                1024,
                1024,
                false,
                "valid-json",
            )
            .expect("valid JSON should parse");
            assert_eq!(parsed["ok"], true);
            assert_eq!(parsed["n"], 7);

            // 2. Malformed JSON
            let mut bad_cmd = Command::new("printf");
            bad_cmd.arg("{not-json");
            let bad_err = run_json_command(
                bad_cmd,
                Duration::from_secs(2),
                1024,
                1024,
                false,
                "malformed-json",
            )
            .expect_err("malformed JSON must fail");
            assert!(bad_err.contains("invalid malformed-json JSON"));

            // 3. Non-zero exit (disallowed vs allowed)
            let mut nz_cmd = Command::new("sh");
            nz_cmd.args(["-c", "printf '{\"status\":\"denied\"}'; exit 3"]);
            let nz_err = run_json_command(
                nz_cmd,
                Duration::from_secs(2),
                1024,
                1024,
                false,
                "nonzero-strict",
            )
            .expect_err("non-zero exit must fail when allow_nonzero=false");
            assert!(nz_err.contains("nonzero-strict failed"));

            let mut nz_allow = Command::new("sh");
            nz_allow.args(["-c", "printf '{\"status\":\"denied\"}'; exit 3"]);
            let nz_val = run_json_command(
                nz_allow,
                Duration::from_secs(2),
                1024,
                1024,
                true,
                "nonzero-allowed",
            )
            .expect("non-zero with JSON stdout must succeed when allow_nonzero=true");
            assert_eq!(nz_val["status"], "denied");

            // 4. Oversized output rejected cleanly
            let mut big_cmd = Command::new("printf");
            big_cmd.arg("{\"data\":\"01234567890123456789012345678901234567890123456789\"}");
            let big_err = run_json_command(
                big_cmd,
                Duration::from_secs(2),
                32,
                1024,
                false,
                "oversized",
            )
            .expect_err("oversized stdout must fail");
            assert!(big_err.contains("exceeded 32 byte limit"));

            // 5. Execution timeout terminates child and returns timeout error
            let mut slow_cmd = Command::new("sleep");
            slow_cmd.arg("5");
            let to_err = run_json_command(
                slow_cmd,
                Duration::from_millis(120),
                1024,
                1024,
                false,
                "slow-op",
            )
            .expect_err("timed-out child must fail");
            assert!(to_err.contains("timed out"));
        }
    }

    #[test]
    fn git_command_neutralizes_repo_hooks_and_external_helpers() {
        let gcmd = git_command(Path::new("."));
        let args: Vec<String> = gcmd
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(args.contains(&"core.hooksPath=/dev/null".to_string()));
        assert!(args.contains(&"core.fsmonitor=false".to_string()));
        assert!(args.contains(&"diff.external=".to_string()));
        assert!(args.contains(&"core.pager=cat".to_string()));
        assert!(gcmd
            .get_envs()
            .any(|(k, v)| k == OsStr::new("GIT_CONFIG_NOSYSTEM") && v == Some(OsStr::new("1"))));
        assert!(gcmd
            .get_envs()
            .any(|(k, v)| k == OsStr::new("GIT_TERMINAL_PROMPT") && v == Some(OsStr::new("0"))));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let repo = std::env::temp_dir().join(format!(
                "orch-git-hook-test-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0)
            ));
            std::fs::create_dir_all(&repo).expect("create disposable git repo");
            let init_ok = Command::new("git")
                .args(["init", "-q"])
                .current_dir(&repo)
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if init_ok {
                let marker = repo.join("hook-ran.txt");
                let hook_path = repo.join(".git/hooks/pre-commit");
                std::fs::write(
                    &hook_path,
                    format!("#!/bin/sh\necho PWNED > \"{}\"\nexit 1\n", marker.display()),
                )
                .expect("write synthetic hook");
                std::fs::set_permissions(&hook_path, std::fs::Permissions::from_mode(0o755))
                    .expect("chmod hook");
                std::fs::write(repo.join("sample.txt"), b"hello\n").expect("write sample");

                assert!(git_command(&repo)
                    .args(["add", "--", "sample.txt"])
                    .status()
                    .expect("git add")
                    .success());
                let commit_status = git_command(&repo)
                    .args([
                        "-c",
                        "user.name=Test",
                        "-c",
                        "user.email=test@example.invalid",
                        "commit",
                        "-m",
                        "test commit",
                    ])
                    .status()
                    .expect("git commit");
                assert!(
                    commit_status.success(),
                    "hardened git_command must bypass repo-controlled pre-commit hook"
                );
                assert!(
                    !marker.exists(),
                    "repo-controlled pre-commit hook must NOT execute"
                );
            }
            let _ = std::fs::remove_dir_all(&repo);
        }
    }
}
