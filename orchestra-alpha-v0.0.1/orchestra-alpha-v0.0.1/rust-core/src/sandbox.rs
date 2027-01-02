// SPDX-License-Identifier: Apache-2.0
//! Stage D — OS-Level Bubblewrap (`bwrap`) Sandbox & Workspace Containment.
//!
//! Enforces fail-closed OS isolation for autonomous tool, compiler, and test
//! execution:
//! - Mount namespace with read-only `/usr` and writable bind of ONLY the authorized workspace.
//! - Network isolation (`--unshare-net` via `--unshare-all`) by default.
//! - Environment & credential filtering (`--clearenv` + minimal safe environment).
//! - Process-tree isolation (`--unshare-pid`, `--die-with-parent`, `--new-session`).
//! - Bounded execution timeout and bounded stdout/stderr capture.
//! - Fail-closed if `bwrap` is unavailable or unsupported (never silently falls back to host).

#![allow(dead_code)]

use serde_json::{json, Value};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const DEFAULT_SANDBOX_TIMEOUT_MS: u64 = 30_000;
pub const DEFAULT_MAX_OUTPUT_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone)]
pub struct SandboxPolicy {
    pub workspace_root: PathBuf,
    pub allow_network: bool,
    pub timeout_ms: u64,
    pub max_output_bytes: usize,
    pub bwrap_bin: PathBuf,
    pub extra_env: Vec<(String, String)>,
}

impl SandboxPolicy {
    pub fn restricted(workspace_root: PathBuf) -> Self {
        Self {
            workspace_root,
            allow_network: false,
            timeout_ms: DEFAULT_SANDBOX_TIMEOUT_MS,
            max_output_bytes: DEFAULT_MAX_OUTPUT_BYTES,
            bwrap_bin: PathBuf::from("bwrap"),
            extra_env: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SandboxResult {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub stdout_truncated: bool,
    pub stderr_truncated: bool,
    pub timed_out: bool,
    pub cancelled: bool,
    pub duration_ms: u64,
}

impl SandboxResult {
    pub fn success(&self) -> bool {
        self.exit_code == 0 && !self.timed_out && !self.cancelled
    }
}

/// Probes whether `bwrap` is installed and capable of creating an unprivileged
/// isolated namespace on this host.
pub fn probe_bwrap(bwrap_bin: &Path) -> Value {
    let ver = Command::new(bwrap_bin).arg("--version").output();
    let version = match ver {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        Ok(o) => {
            return json!({
                "available": false,
                "reason": format!("bwrap --version exited with {}", o.status)
            });
        }
        Err(e) => {
            return json!({
                "available": false,
                "reason": format!("bwrap unavailable: {e}")
            });
        }
    };
    let smoke = Command::new(bwrap_bin)
        .args([
            "--unshare-all",
            "--die-with-parent",
            "--ro-bind",
            "/usr",
            "/usr",
            "--symlink",
            "usr/lib",
            "/lib",
            "--symlink",
            "usr/lib64",
            "/lib64",
            "--symlink",
            "usr/bin",
            "/bin",
            "--proc",
            "/proc",
            "--dev",
            "/dev",
            "--tmpfs",
            "/tmp",
            "--",
            "/usr/bin/true",
        ])
        .output();
    match smoke {
        Ok(o) if o.status.success() => json!({
            "available": true,
            "version": version,
            "unprivileged_namespaces": true
        }),
        Ok(o) => json!({
            "available": false,
            "version": version,
            "unprivileged_namespaces": false,
            "reason": String::from_utf8_lossy(&o.stderr).trim().to_string()
        }),
        Err(e) => json!({
            "available": false,
            "version": version,
            "unprivileged_namespaces": false,
            "reason": format!("bwrap smoke probe failed: {e}")
        }),
    }
}

/// Validates that `rel_path` stays strictly inside `workspace_root`, rejecting
/// path traversal (`..`), absolute paths, NUL bytes, symlink components, and
/// hard-linked targets (`nlink > 1` on Unix).
pub fn validate_workspace_relative_write(
    workspace_root: &Path,
    rel_path: &str,
) -> Result<PathBuf, String> {
    let trimmed = rel_path.trim();
    if trimmed.is_empty() || trimmed.starts_with('/') || trimmed.contains('\0') {
        return Err("invalid relative workspace path".into());
    }
    let canon_root = workspace_root
        .canonicalize()
        .map_err(|e| format!("workspace root invalid: {e}"))?;
    if !canon_root.is_dir() {
        return Err("workspace root is not a directory".into());
    }
    let mut current = canon_root.clone();
    let mut components = Vec::new();
    for comp in Path::new(trimmed).components() {
        match comp {
            Component::Normal(seg) => {
                let s = seg
                    .to_str()
                    .ok_or_else(|| "non-UTF-8 path component forbidden".to_string())?;
                if s.is_empty() || s == ".git" || s.contains('\0') {
                    return Err(format!("forbidden workspace path component '{s}'"));
                }
                components.push(s.to_string());
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err("path traversal is forbidden".into());
            }
        }
    }
    if components.is_empty() {
        return Err("empty workspace path".into());
    }
    for (idx, seg) in components.iter().enumerate() {
        current.push(seg);
        if let Ok(meta) = std::fs::symlink_metadata(&current) {
            if meta.file_type().is_symlink() {
                return Err(format!("symlink component forbidden at '{seg}'"));
            }
            let is_last = idx + 1 == components.len();
            if is_last {
                if !meta.is_file() {
                    return Err("target path is not a regular file".into());
                }
                #[cfg(unix)]
                {
                    use std::os::unix::fs::MetadataExt;
                    if meta.nlink() > 1 {
                        return Err("hard-linked targets are forbidden in workspace writes".into());
                    }
                }
            } else if !meta.is_dir() {
                return Err(format!("non-directory parent component '{seg}'"));
            }
        }
    }
    if !current.starts_with(&canon_root) {
        return Err("resolved target escapes workspace root".into());
    }
    Ok(current)
}

fn read_bounded<R: Read>(mut reader: R, limit: usize) -> (Vec<u8>, bool) {
    let mut out = Vec::new();
    let mut chunk = [0u8; 8192];
    let mut truncated = false;
    loop {
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                let rem = limit.saturating_sub(out.len());
                if n <= rem {
                    out.extend_from_slice(&chunk[..n]);
                } else {
                    if rem > 0 {
                        out.extend_from_slice(&chunk[..rem]);
                    }
                    truncated = true;
                    break;
                }
            }
            Err(_) => break,
        }
    }
    (out, truncated)
}

/// Executes `program` with `args` strictly inside an isolated Bubblewrap sandbox.
/// Fails closed if `bwrap` cannot be spawned or exits due to sandbox setup error.
pub fn run_sandboxed(
    policy: &SandboxPolicy,
    program: &str,
    args: &[&str],
    cancel: Option<&AtomicBool>,
) -> Result<SandboxResult, String> {
    if program.trim().is_empty() || program.contains('\0') {
        return Err("invalid sandbox program".into());
    }
    let canon_ws = policy
        .workspace_root
        .canonicalize()
        .map_err(|e| format!("sandbox workspace invalid: {e}"))?;
    if !canon_ws.is_dir() {
        return Err("sandbox workspace is not a directory".into());
    }
    if cancel.is_some_and(|c| c.load(Ordering::Acquire)) {
        return Ok(SandboxResult {
            exit_code: -1,
            stdout: String::new(),
            stderr: "cancelled before sandbox launch".into(),
            stdout_truncated: false,
            stderr_truncated: false,
            timed_out: false,
            cancelled: true,
            duration_ms: 0,
        });
    }

    let mut cmd = Command::new(&policy.bwrap_bin);
    cmd.arg("--unshare-all");
    if policy.allow_network {
        cmd.arg("--share-net");
    }
    cmd.args([
        "--die-with-parent",
        "--new-session",
        "--clearenv",
        "--setenv",
        "PATH",
        "/usr/bin:/bin",
        "--setenv",
        "HOME",
        "/tmp",
        "--setenv",
        "TMPDIR",
        "/tmp",
        "--setenv",
        "LC_ALL",
        "C",
        "--ro-bind",
        "/usr",
        "/usr",
        "--symlink",
        "usr/lib",
        "/lib",
        "--symlink",
        "usr/lib64",
        "/lib64",
        "--symlink",
        "usr/bin",
        "/bin",
        "--ro-bind-try",
        "/etc/alternatives",
        "/etc/alternatives",
        "--proc",
        "/proc",
        "--dev",
        "/dev",
        "--tmpfs",
        "/tmp",
    ]);
    for (k, v) in &policy.extra_env {
        cmd.args(["--setenv", k, v]);
    }
    cmd.arg("--bind").arg(&canon_ws).arg("/workspace");
    cmd.args(["--chdir", "/workspace", "--", program]);
    cmd.args(args);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let t0 = Instant::now();
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("fail-closed: unable to launch bwrap sandbox: {e}"))?;

    let limit = policy.max_output_bytes.max(1024);
    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let t_out = std::thread::spawn(move || match stdout_pipe {
        Some(p) => read_bounded(p, limit),
        None => (Vec::new(), false),
    });
    let t_err = std::thread::spawn(move || match stderr_pipe {
        Some(p) => read_bounded(p, limit),
        None => (Vec::new(), false),
    });

    let deadline = Instant::now() + Duration::from_millis(policy.timeout_ms.max(100));
    let mut timed_out = false;
    let mut cancelled = false;
    let status = loop {
        if cancel.is_some_and(|c| c.load(Ordering::Acquire)) {
            cancelled = true;
            let _ = child.kill();
            break child.wait().ok();
        }
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) => {
                if Instant::now() >= deadline {
                    timed_out = true;
                    let _ = child.kill();
                    break child.wait().ok();
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = t_out.join();
                let _ = t_err.join();
                return Err(format!("sandbox wait error: {e}"));
            }
        }
    };

    let (out_bytes, out_trunc) = t_out.join().unwrap_or_else(|_| (Vec::new(), false));
    let (err_bytes, err_trunc) = t_err.join().unwrap_or_else(|_| (Vec::new(), false));
    let exit_code = status.and_then(|s| s.code()).unwrap_or(-1);

    Ok(SandboxResult {
        exit_code,
        stdout: String::from_utf8_lossy(&out_bytes).into_owned(),
        stderr: String::from_utf8_lossy(&err_bytes).into_owned(),
        stdout_truncated: out_trunc,
        stderr_truncated: err_trunc,
        timed_out,
        cancelled,
        duration_ms: t0.elapsed().as_millis() as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "orch-sandbox-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn workspace_boundary_blocks_traversal_symlink_hardlink_and_git() {
        let ws = temp_dir("ws");
        let outside = temp_dir("outside");
        let secret = outside.join("secret.txt");
        std::fs::write(&secret, "PRIVATE").unwrap();

        assert!(validate_workspace_relative_write(&ws, "../outside/secret.txt").is_err());
        assert!(validate_workspace_relative_write(&ws, "/etc/passwd").is_err());
        assert!(validate_workspace_relative_write(&ws, ".git/config").is_err());
        assert!(validate_workspace_relative_write(&ws, "src/lib.rs").is_ok());

        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&secret, ws.join("sym.txt")).unwrap();
            assert!(validate_workspace_relative_write(&ws, "sym.txt").is_err());

            let hl = ws.join("hard.txt");
            if std::fs::hard_link(&secret, &hl).is_ok() {
                assert!(validate_workspace_relative_write(&ws, "hard.txt").is_err());
            }
        }

        let _ = std::fs::remove_dir_all(&ws);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[test]
    fn sandbox_fails_closed_when_bwrap_binary_missing() {
        let ws = temp_dir("missing-bwrap");
        let mut policy = SandboxPolicy::restricted(ws.clone());
        policy.bwrap_bin = PathBuf::from("/nonexistent/orchestra-missing-bwrap");
        let err = run_sandboxed(&policy, "/usr/bin/true", &[], None)
            .expect_err("missing bwrap must fail closed");
        assert!(err.contains("fail-closed"));
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn bwrap_strips_credentials_isolates_home_and_blocks_network() {
        if probe_bwrap(Path::new("bwrap"))["available"] != true {
            return;
        }
        let ws = temp_dir("live-bwrap");
        std::fs::write(ws.join("hello.txt"), "inside-workspace").unwrap();
        std::env::set_var("ORCHESTRA_SYNTHETIC_CREDENTIAL", "do-not-leak-999");

        let policy = SandboxPolicy::restricted(ws.clone());
        let env_res = run_sandboxed(&policy, "/usr/bin/env", &[], None).expect("env in bwrap");
        assert!(env_res.success(), "stderr={}", env_res.stderr);
        assert!(
            !env_res.stdout.contains("do-not-leak-999"),
            "host secret leaked into sandbox env!"
        );

        let home_res =
            run_sandboxed(&policy, "/usr/bin/ls", &["/home"], None).expect("ls /home in bwrap");
        assert!(
            !home_res.success(),
            "host /home must NOT be mounted in restricted sandbox"
        );

        let ws_res = run_sandboxed(&policy, "/usr/bin/cat", &["/workspace/hello.txt"], None)
            .expect("cat workspace file");
        assert!(ws_res.success());
        assert_eq!(ws_res.stdout, "inside-workspace");

        // Network isolation check: in --unshare-all netns, connecting to 1.1.1.1:80 must fail immediately
        let net_res = run_sandboxed(
            &policy,
            "/usr/bin/python3",
            &[
                "-c",
                "import socket, sys\ns = socket.socket()\ns.settimeout(1.0)\ntry:\n s.connect(('1.1.1.1', 80))\n sys.exit(0)\nexcept OSError:\n sys.exit(42)\n",
            ],
            None,
        )
        .expect("net probe in bwrap");
        assert_eq!(
            net_res.exit_code, 42,
            "outbound network must fail inside --unshare-all sandbox"
        );

        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn v18_3_paradev_terminal_env_allowlist_strips_secrets() {
        let host = vec![
            ("PATH".to_string(), "/usr/bin:/bin".to_string()),
            ("TERM".to_string(), "xterm-256color".to_string()),
            ("OPENAI_API_KEY".to_string(), "sk-secret-123".to_string()),
            ("ANTHROPIC_API_KEY".to_string(), "sk-ant-456".to_string()),
            ("AWS_SECRET_ACCESS_KEY".to_string(), "aws-secret".to_string()),
            ("GITHUB_TOKEN".to_string(), "ghp_secret".to_string()),
            ("LANG".to_string(), "en_US.UTF-8".to_string()),
        ];
        let safe = filter_terminal_env(&host, &[]);
        assert!(safe.iter().any(|(k, _)| k == "PATH"));
        assert!(safe.iter().any(|(k, _)| k == "TERM"));
        assert!(safe.iter().any(|(k, _)| k == "LANG"));
        assert!(!safe.iter().any(|(k, _)| k.contains("KEY") || k.contains("SECRET") || k.contains("TOKEN")));
        assert!(is_authorized_local_port(11434));
        assert!(!is_authorized_local_port(22));
    }
}

// ============================================================================
// V18.3 Phase 8 — Paradev/FounderOS Terminal Environment Protection
// Upstream reference: https://github.com/Bennettxai/FounderOS (MIT/Apache-2.0,
//   commit f44c33bc, desktop/src/main/terminals/env.ts)
// Strengthened with strict allowlisting + secret-keyword denylist + local port scope.
// ============================================================================

const SAFE_TERMINAL_ENV_ALLOWLIST: &[&str] = &[
    "PATH", "TERM", "COLORTERM", "LANG", "LC_ALL", "LC_CTYPE", "TZ", "SHELL", "EDITOR",
];

const SECRET_ENV_DENY_PATTERNS: &[&str] = &[
    "KEY", "SECRET", "TOKEN", "PASS", "AUTH", "CREDENTIAL", "COOKIE", "PRIVATE", "AWS_", "STRIPE_",
];

pub fn filter_terminal_env(
    host_env: &[(String, String)],
    explicit_allow: &[&str],
) -> Vec<(String, String)> {
    host_env
        .iter()
        .filter(|(k, _)| {
            let upper = k.to_ascii_uppercase();
            if SECRET_ENV_DENY_PATTERNS.iter().any(|pat| upper.contains(pat)) {
                return false;
            }
            SAFE_TERMINAL_ENV_ALLOWLIST.iter().any(|a| *a == k.as_str())
                || explicit_allow.iter().any(|a| *a == k.as_str())
        })
        .cloned()
        .collect()
}

/// Restricts local port discovery to unprivileged loopback development ports (1024..=65535).
pub fn is_authorized_local_port(port: u16) -> bool {
    port >= 1024
}
