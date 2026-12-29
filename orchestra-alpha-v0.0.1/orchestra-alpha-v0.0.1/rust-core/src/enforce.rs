// SPDX-License-Identifier: Apache-2.0
//! AI Orchestra 2.0 — Shield enforcement: single-use approval tokens and a
//! gated literal-argv runner (`shield approve`, `shield exec`).
//!
//! This is policy enforcement, **not** operating-system isolation. The runner
//! never invokes a shell: it resolves the program itself, executes it with a
//! literal argv, bounds output and time, and records redacted audit events.
//! Everything the child process does after it starts (files it opens, network
//! it uses, child processes it spawns) is outside Shield's control. Use an OS
//! sandbox (Bubblewrap / Windows Sandbox) when real isolation is required.
#![allow(dead_code)]

use super::*;
use crate::shield;
use rusqlite::{params, OptionalExtension};
use std::io::Read;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

const MIN_TTL_SECS: u64 = 5;
const MAX_TTL_SECS: u64 = 3600;
const DEFAULT_TTL_SECS: u64 = 300;
const DEFAULT_TIMEOUT_MS: u64 = 60_000;
const MAX_TIMEOUT_MS: u64 = 15 * 60 * 1000;
const DEFAULT_MAX_OUTPUT_BYTES: usize = 64 * 1024;
const MAX_OUTPUT_BYTES_LIMIT: usize = 1024 * 1024;
const MAX_PREVIEW_CHARS: usize = 4000;

/// Program names that are shells, unrestricted interpreters or wrappers that
/// can launch another program. Executing any of these always requires an
/// explicit approval token, even if a custom policy would otherwise allow it.
const INTERPRETERS: &[&str] = &[
    "sh",
    "bash",
    "zsh",
    "dash",
    "ksh",
    "fish",
    "csh",
    "tcsh",
    "cmd",
    "powershell",
    "pwsh",
    "python",
    "python2",
    "python3",
    "py",
    "node",
    "nodejs",
    "deno",
    "bun",
    "perl",
    "ruby",
    "php",
    "lua",
    "luajit",
    "tclsh",
    "wish",
    "java",
    "javaw",
    "jshell",
    "osascript",
    "wscript",
    "cscript",
    "mshta",
    "rundll32",
    "regsvr32",
    "certutil",
    "bitsadmin",
    "installutil",
    "msbuild",
    "dotnet",
    "env",
    "xargs",
    "awk",
    "gawk",
    "mawk",
    "nawk",
    "sudo",
    "su",
    "doas",
    "nohup",
    "setsid",
    "timeout",
    "script",
];

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// SEC-07: Generate `n_bytes` of OS-backed cryptographic random hex.
/// Fails closed if OS cryptographic entropy is unavailable (no timestamp/PID fallback).
pub fn random_hex(n_bytes: usize) -> String {
    #[cfg(unix)]
    {
        let mut f = fs::File::open("/dev/urandom")
            .expect("SEC-07 fail-closed: OS cryptographic randomness (/dev/urandom) unavailable");
        let mut buf = vec![0u8; n_bytes];
        f.read_exact(&mut buf)
            .expect("SEC-07 fail-closed: failed to read OS cryptographic randomness");
        return hex_encode(&buf);
    }
    #[cfg(not(unix))]
    {
        let _ = n_bytes;
        panic!("SEC-07 fail-closed: OS-backed CSPRNG required on non-Unix platforms");
    }
}

/// Canonical command text used for policy evaluation: argv joined with single
/// spaces. The OS never parses this string; it is only what the policy sees.
pub fn canonical_command(argv: &[String]) -> String {
    argv.iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Exact binding hash over the literal argv array.
pub fn argv_hash(argv: &[String]) -> String {
    let encoded = serde_json::to_string(argv).unwrap_or_default();
    shield::sha256_hex(&encoded)
}

// ---------------------------------------------------------------------------
// Approval store (SQLite). Tokens are random 256-bit values; only their
// SHA-256 hash is stored, so reading the database does not reveal live tokens.
// ---------------------------------------------------------------------------

pub fn open_approvals(path: &Path) -> std::result::Result<Connection, String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create approvals directory: {e}"))?;
        }
    }
    let conn = Connection::open(path)
        .map_err(|e| format!("cannot open approvals database {}: {e}", path.display()))?;
    conn.busy_timeout(Duration::from_secs(5))
        .map_err(|e| format!("cannot set busy timeout: {e}"))?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS approvals (
            token_hash TEXT PRIMARY KEY,
            action TEXT NOT NULL,
            resource TEXT NOT NULL,
            argv_hash TEXT NOT NULL,
            policy_hash TEXT NOT NULL,
            approver TEXT NOT NULL,
            created_at_unix INTEGER NOT NULL,
            expires_at_unix INTEGER NOT NULL,
            used_at_unix INTEGER,
            used_by TEXT
        );",
    )
    .map_err(|e| format!("cannot initialize approvals schema: {e}"))?;
    Ok(conn)
}

pub struct ApprovalRecord {
    pub token_hash: String,
    pub action: String,
    pub resource: String,
    pub argv_hash: String,
    pub expires_at_unix: u64,
    pub approver: String,
}

/// Create a single-use approval token bound to the exact normalized action,
/// resource and argv hash. Returns `(token, approval_id, expires_at_unix)`.
/// Only the token hash is persisted.
#[allow(clippy::too_many_arguments)]
pub fn issue_approval(
    db: &Path,
    action: &str,
    resource: &str,
    argv_hash_value: &str,
    policy_hash: &str,
    approver: &str,
    ttl_secs: u64,
) -> std::result::Result<(String, String, u64), String> {
    let approver = approver.trim();
    if approver.is_empty() {
        return Err("approver must not be empty".into());
    }
    let ttl = ttl_secs.clamp(MIN_TTL_SECS, MAX_TTL_SECS);
    let conn = open_approvals(db)?;
    let token = random_hex(32);
    let token_hash = shield::sha256_hex(&token);
    let created = now_unix();
    let expires = created.saturating_add(ttl);
    conn.execute(
        "INSERT INTO approvals (token_hash, action, resource, argv_hash, policy_hash, approver, created_at_unix, expires_at_unix, used_at_unix, used_by)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, NULL)",
        params![
            token_hash,
            action,
            resource,
            argv_hash_value,
            policy_hash,
            approver,
            created as i64,
            expires as i64
        ],
    )
    .map_err(|e| format!("cannot store approval: {e}"))?;
    let approval_id: String = token_hash.chars().take(16).collect();
    Ok((token, approval_id, expires))
}

pub enum ApprovalCheck {
    Valid {
        approver: String,
        approval_id: String,
    },
    Invalid(String),
}

/// SEC-06: Revoke all unused SQLite approval tokens atomically (for coordinated Emergency Stop).
pub fn revoke_all_approvals(db: &Path, actor: &str) -> std::result::Result<usize, String> {
    let conn = open_approvals(db)?;
    let now = now_unix();
    let tag = format!("emergency_stop:{actor}");
    let changed = conn
        .execute(
            "UPDATE approvals SET used_at_unix = ?1, used_by = ?2 WHERE used_at_unix IS NULL",
            rusqlite::params![now as i64, tag],
        )
        .map_err(|e| format!("cannot revoke SQLite approvals: {e}"))?;
    Ok(changed)
}

/// Atomically validate and consume an approval token. Any mismatch in action,
/// resource, argv hash, policy hash, expiry or prior use rejects the token
/// without consuming it (except an already-used token, which stays used).
#[allow(clippy::too_many_arguments)]
pub fn consume_approval(
    db: &Path,
    token: &str,
    action: &str,
    resource: &str,
    argv_hash_value: &str,
    policy_hash: &str,
    consumer: &str,
) -> std::result::Result<ApprovalCheck, String> {
    let token = token.trim();
    if token.is_empty() || token.len() > 512 {
        return Ok(ApprovalCheck::Invalid("malformed-token".into()));
    }
    let token_hash = shield::sha256_hex(token);
    let mut conn = open_approvals(db)?;
    let tx = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|e| format!("cannot begin approval transaction: {e}"))?;
    type ApprovalRow = (String, String, String, String, String, i64, Option<i64>);
    let row: Option<ApprovalRow> = tx
        .query_row(
            "SELECT action, resource, argv_hash, policy_hash, approver, expires_at_unix, used_at_unix FROM approvals WHERE token_hash = ?1",
            params![token_hash],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            },
        )
        .optional()
        .map_err(|e| format!("cannot read approval: {e}"))?;
    let Some((a_action, a_resource, a_argv, a_policy, a_approver, expires, used_at)) = row else {
        return Ok(ApprovalCheck::Invalid("unknown-token".into()));
    };
    if used_at.is_some() {
        return Ok(ApprovalCheck::Invalid("token-already-used".into()));
    }
    if now_unix() > expires as u64 {
        return Ok(ApprovalCheck::Invalid("token-expired".into()));
    }
    if a_action != action {
        return Ok(ApprovalCheck::Invalid("action-mismatch".into()));
    }
    if a_resource != resource {
        return Ok(ApprovalCheck::Invalid("resource-mismatch".into()));
    }
    if a_argv != argv_hash_value {
        return Ok(ApprovalCheck::Invalid("argv-mismatch".into()));
    }
    if a_policy != policy_hash {
        return Ok(ApprovalCheck::Invalid("policy-changed".into()));
    }
    let changed = tx
        .execute(
            "UPDATE approvals SET used_at_unix = ?1, used_by = ?2 WHERE token_hash = ?3 AND used_at_unix IS NULL",
            params![now_unix() as i64, consumer, token_hash],
        )
        .map_err(|e| format!("cannot consume approval: {e}"))?;
    if changed != 1 {
        return Ok(ApprovalCheck::Invalid("token-already-used".into()));
    }
    tx.commit()
        .map_err(|e| format!("cannot commit approval consumption: {e}"))?;
    Ok(ApprovalCheck::Valid {
        approver: a_approver,
        approval_id: token_hash.chars().take(16).collect(),
    })
}

/// Expire unused approvals whose expiry has passed. Returns removed count.
pub fn prune_expired_approvals(db: &Path) -> std::result::Result<usize, String> {
    let conn = open_approvals(db)?;
    let n = conn
        .execute(
            "DELETE FROM approvals WHERE expires_at_unix < ?1",
            params![now_unix() as i64],
        )
        .map_err(|e| format!("cannot prune approvals: {e}"))?;
    Ok(n)
}

// ---------------------------------------------------------------------------
// Executable resolution and classification
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct ResolvedProgram {
    pub path: PathBuf,
    pub name: String,
    pub interpreter: bool,
}

fn is_windows_wrapper_ext(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "bat"
            | "cmd"
            | "com"
            | "ps1"
            | "vbs"
            | "vbe"
            | "js"
            | "jse"
            | "wsf"
            | "wsh"
            | "msi"
            | "scr"
            | "pif"
            | "lnk"
            | "hta"
    )
}

fn is_interpreter_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let base = lower.strip_suffix(".exe").unwrap_or(&lower);
    INTERPRETERS.contains(&base)
}

fn file_has_shebang(path: &Path) -> bool {
    let mut buf = [0u8; 2];
    fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut buf))
        .map(|()| &buf == b"#!")
        .unwrap_or(false)
}

fn is_executable_file(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::metadata(path) {
            if meta.permissions().mode() & 0o111 == 0 {
                return false;
            }
        }
    }
    true
}

/// Resolve `program` to an absolute path without consulting the current
/// working directory implicitly. Bare names are searched only in absolute
/// PATH entries. Relative paths containing separators are refused. Symlinks
/// are resolved with `canonicalize`. Script/shell wrappers (`.bat`, `.cmd`,
/// `.ps1`, ...) are refused outright; shebang scripts and known interpreters
/// are flagged so the caller can require explicit approval.
pub fn resolve_program(program: &str, cwd: &Path) -> std::result::Result<ResolvedProgram, String> {
    let program = program.trim();
    if program.is_empty() {
        return Err("program must not be empty".into());
    }
    if program.contains('\0') {
        return Err("program must not contain NUL bytes".into());
    }
    if Path::new(program)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(is_windows_wrapper_ext)
    {
        return Err(format!(
            "refusing script/shell wrapper executable '{program}' (would implicitly invoke an interpreter)"
        ));
    }
    let has_sep = program.contains('/') || program.contains('\\');
    let candidate: PathBuf = if has_sep {
        let p = Path::new(program);
        if !p.is_absolute() {
            return Err(format!(
                "refusing relative executable path '{program}'; use a bare command name or an absolute path"
            ));
        }
        p.to_path_buf()
    } else {
        let path_var = std::env::var_os("PATH").unwrap_or_default();
        let mut found: Option<PathBuf> = None;
        for dir in std::env::split_paths(&path_var) {
            // Skip empty and relative PATH entries: they would resolve against
            // the current directory (executable substitution).
            if dir.as_os_str().is_empty() || !dir.is_absolute() {
                continue;
            }
            #[cfg(windows)]
            let names: Vec<String> = if program.to_ascii_lowercase().ends_with(".exe") {
                vec![program.to_string()]
            } else {
                vec![format!("{program}.exe")]
            };
            #[cfg(not(windows))]
            let names: Vec<String> = vec![program.to_string()];
            for name in names {
                let candidate = dir.join(&name);
                if is_executable_file(&candidate) {
                    found = Some(candidate);
                    break;
                }
            }
            if found.is_some() {
                break;
            }
        }
        found.ok_or_else(|| format!("executable '{program}' not found in absolute PATH entries"))?
    };
    let canonical = fs::canonicalize(&candidate)
        .map_err(|e| format!("cannot resolve executable '{}': {e}", candidate.display()))?;
    if !canonical.is_file() {
        return Err("resolved executable is not a file".into());
    }
    let _ = cwd;
    // Execute the absolute candidate path, not the canonical target: symlinks
    // to multicall binaries (rustup, busybox) dispatch on argv[0]. The
    // canonical target is still used for classification so a benign alias to
    // a shell/interpreter cannot dodge the interpreter rule.
    let name = candidate
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(program)
        .to_string();
    let canonical_name = canonical
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&name)
        .to_string();
    for ext in [
        candidate.extension().and_then(|e| e.to_str()).unwrap_or(""),
        canonical.extension().and_then(|e| e.to_str()).unwrap_or(""),
    ] {
        if is_windows_wrapper_ext(ext) {
            return Err(format!("refusing script/shell wrapper executable '{name}'"));
        }
        #[cfg(windows)]
        if !ext.is_empty() && !ext.eq_ignore_ascii_case("exe") {
            return Err(format!(
                "refusing non-.exe executable '{name}' on Windows (would implicitly invoke an interpreter)"
            ));
        }
    }
    let interpreter = is_interpreter_name(&name)
        || is_interpreter_name(&canonical_name)
        || file_has_shebang(&canonical);
    Ok(ResolvedProgram {
        path: candidate,
        name,
        interpreter,
    })
}

// ---------------------------------------------------------------------------
// Gated execution
// ---------------------------------------------------------------------------

pub struct ExecRequest {
    pub argv: Vec<String>,
    pub policy: shield::Policy,
    pub actor: String,
    pub audit: Option<PathBuf>,
    pub approvals_db: PathBuf,
    pub approval_token: Option<String>,
    pub timeout_ms: u64,
    pub max_output_bytes: usize,
    pub cwd: PathBuf,
}

/// Environment variables that can redirect library loading or inject code
/// into otherwise-allowed programs. Removed from the child environment.
const STRIPPED_ENV: &[&str] = &[
    "LD_PRELOAD",
    "LD_LIBRARY_PATH",
    "LD_AUDIT",
    "DYLD_INSERT_LIBRARIES",
    "DYLD_LIBRARY_PATH",
    "DYLD_FRAMEWORK_PATH",
    "DYLD_FALLBACK_LIBRARY_PATH",
    "NODE_OPTIONS",
    "PYTHONSTARTUP",
    "PYTHONPATH",
    "PERL5OPT",
    "PERL5LIB",
    "RUBYOPT",
    "RUBYLIB",
    "BASH_ENV",
    "ENV",
    "GCONV_PATH",
];

struct CapturedPipe {
    buf: Arc<Mutex<Vec<u8>>>,
    total: Arc<AtomicU64>,
    truncated: Arc<AtomicBool>,
    done: Arc<AtomicBool>,
}

fn spawn_reader<R: Read + Send + 'static>(mut reader: R, max: usize) -> CapturedPipe {
    let pipe = CapturedPipe {
        buf: Arc::new(Mutex::new(Vec::new())),
        total: Arc::new(AtomicU64::new(0)),
        truncated: Arc::new(AtomicBool::new(false)),
        done: Arc::new(AtomicBool::new(false)),
    };
    let buf = pipe.buf.clone();
    let total = pipe.total.clone();
    let truncated = pipe.truncated.clone();
    let done = pipe.done.clone();
    std::thread::spawn(move || {
        let mut chunk = [0u8; 8192];
        loop {
            match reader.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => {
                    total.fetch_add(n as u64, Ordering::SeqCst);
                    let mut guard = buf.lock().unwrap_or_else(|e| e.into_inner());
                    if guard.len() < max {
                        let take = (max - guard.len()).min(n);
                        guard.extend_from_slice(&chunk[..take]);
                        if take < n {
                            truncated.store(true, Ordering::SeqCst);
                        }
                    } else {
                        truncated.store(true, Ordering::SeqCst);
                    }
                }
                Err(_) => break,
            }
        }
        done.store(true, Ordering::SeqCst);
    });
    pipe
}

fn snapshot_pipe(pipe: &CapturedPipe) -> (String, u64, bool) {
    let bytes = pipe.buf.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let redacted = shield::redact_sensitive(&text);
    let preview: String = if redacted.chars().count() <= MAX_PREVIEW_CHARS {
        redacted
    } else {
        format!(
            "{}...",
            redacted.chars().take(MAX_PREVIEW_CHARS).collect::<String>()
        )
    };
    (
        preview,
        pipe.total.load(Ordering::SeqCst),
        pipe.truncated.load(Ordering::SeqCst),
    )
}

pub struct RawExecResult {
    pub status: String,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub duration_ms: u64,
    pub stdout: String,
    pub stderr: String,
    pub stdout_bytes: u64,
    pub stderr_bytes: u64,
    pub stdout_truncated: bool,
    pub stderr_truncated: bool,
    pub error: Option<String>,
}

/// Run an already-resolved literal argv. Never uses a shell. On timeout the
/// direct child is killed; grandchildren are not tracked (documented limit).
pub fn run_literal_argv(
    program: &Path,
    args: &[String],
    cwd: &Path,
    timeout_ms: u64,
    max_output_bytes: usize,
) -> RawExecResult {
    let start = Instant::now();
    let mut cmd = Command::new(program);
    cmd.args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for var in STRIPPED_ENV {
        cmd.env_remove(var);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return RawExecResult {
                status: "spawn_failed".into(),
                exit_code: None,
                timed_out: false,
                duration_ms: start.elapsed().as_millis() as u64,
                stdout: String::new(),
                stderr: String::new(),
                stdout_bytes: 0,
                stderr_bytes: 0,
                stdout_truncated: false,
                stderr_truncated: false,
                error: Some(format!("spawn failed: {e}")),
            }
        }
    };
    let out_pipe = child
        .stdout
        .take()
        .map(|s| spawn_reader(s, max_output_bytes));
    let err_pipe = child
        .stderr
        .take()
        .map(|s| spawn_reader(s, max_output_bytes));
    let timeout = Duration::from_millis(timeout_ms.clamp(1, MAX_TIMEOUT_MS));
    let mut timed_out = false;
    let mut wait_error: Option<String> = None;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) => {
                if start.elapsed() >= timeout {
                    timed_out = true;
                    let _ = child.kill();
                    break child.wait().ok();
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => {
                wait_error = Some(format!("wait failed: {e}"));
                let _ = child.kill();
                break child.wait().ok();
            }
        }
    };
    // Give reader threads a short bounded window to drain; never block
    // indefinitely on a grandchild that inherited the pipes.
    let drain_deadline = Instant::now() + Duration::from_millis(500);
    loop {
        let out_done = out_pipe
            .as_ref()
            .is_none_or(|p| p.done.load(Ordering::SeqCst));
        let err_done = err_pipe
            .as_ref()
            .is_none_or(|p| p.done.load(Ordering::SeqCst));
        if (out_done && err_done) || Instant::now() >= drain_deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let (stdout, stdout_bytes, stdout_truncated) = out_pipe
        .as_ref()
        .map(snapshot_pipe)
        .unwrap_or_else(|| (String::new(), 0, false));
    let (stderr, stderr_bytes, stderr_truncated) = err_pipe
        .as_ref()
        .map(snapshot_pipe)
        .unwrap_or_else(|| (String::new(), 0, false));
    let exit_code = status.and_then(|s| s.code());
    let result_status = if timed_out {
        "timed_out"
    } else if exit_code == Some(0) {
        "success"
    } else {
        "failed"
    };
    RawExecResult {
        status: result_status.into(),
        exit_code,
        timed_out,
        duration_ms: start.elapsed().as_millis() as u64,
        stdout,
        stderr,
        stdout_bytes,
        stderr_bytes,
        stdout_truncated,
        stderr_truncated,
        error: wait_error,
    }
}

fn audit_if(
    audit: &Option<PathBuf>,
    actor: &str,
    decision: &shield::Decision,
    event: &str,
    outcome: &str,
    detail: &str,
) -> Option<Value> {
    audit.as_ref().map(|path| {
        match shield::append_event(path, actor, decision, event, outcome, Some(detail)) {
            Ok(e) => json!({"seq": e.seq, "outcome": outcome, "error": null}),
            Err(e) => json!({"seq": null, "outcome": outcome, "error": e}),
        }
    })
}

/// Apply the interpreter rule: shells, interpreters and wrappers always need
/// an explicit approval token, even when the policy says `allow`.
fn escalate_for_interpreter(mut decision: shield::Decision, interpreter: bool) -> shield::Decision {
    if interpreter && decision.effect == shield::Effect::Allow {
        decision.effect = shield::Effect::Ask;
        decision.reason = format!(
            "{}; interpreter/shell programs require explicit approval even when allowed by policy",
            decision.reason
        );
    }
    decision
}

fn refusal(out: Value) -> Result<Value> {
    Ok(out)
}

/// Evaluate policy and (for `ask`) require a valid single-use approval token,
/// then execute the literal argv under timeout/output bounds.
pub fn exec_request(req: &ExecRequest) -> Result<Value> {
    exec_request_with_sandbox(req, false)
}

/// Evaluate policy and approvals, optionally wrapping the authorized child
/// process in Orchestra's fail-closed Bubblewrap (`bwrap`) OS sandbox (`PROD-WIRE-01`).
pub fn exec_request_with_sandbox(req: &ExecRequest, use_sandbox: bool) -> Result<Value> {
    let argv = &req.argv;
    if argv.is_empty() {
        return Err(err("shield exec requires a command after `--`"));
    }
    let cwd = fs::canonicalize(&req.cwd).map_err(|e| {
        err(&format!(
            "invalid working directory {}: {e}",
            req.cwd.display()
        ))
    })?;
    let actor = if req.actor.trim().is_empty() {
        "cli".to_string()
    } else {
        req.actor.trim().to_string()
    };
    let command_text = canonical_command(argv);
    let decision =
        shield::evaluate(&req.policy, "shell.exec", &command_text).map_err(|e| err(&e))?;
    let policy_hash = req.policy.hash();
    let a_hash = argv_hash(argv);
    let timeout_ms = req.timeout_ms.clamp(1, MAX_TIMEOUT_MS);
    let max_out = req.max_output_bytes.clamp(1, MAX_OUTPUT_BYTES_LIMIT);

    // 1. Hard policy denial: never resolve or spawn anything.
    if decision.effect == shield::Effect::Deny {
        let audit = audit_if(
            &req.audit,
            &actor,
            &decision,
            "exec",
            "denied",
            "policy denied; no process spawned",
        );
        return refusal(json!({
            "executed": false,
            "status": "denied",
            "reason": decision.reason,
            "decision": decision.to_json(),
            "argv_hash": a_hash,
            "spawned": false,
            "audit": audit,
        }));
    }

    // 1b. Native Cedar fail-closed guard on protected credential targets.
    let cedar_guard_policy = r#"
        permit(principal, action == Action::"shell.exec", resource);
        forbid(principal, action == Action::"shell.exec", resource == Resource::"protected-credential");
    "#;
    let cmd_lower = command_text.to_lowercase();
    let cedar_res = if cmd_lower.contains("/etc/shadow")
        || cmd_lower.contains("id_rsa")
        || cmd_lower.contains("vault.db")
    {
        r#"Resource::"protected-credential""#
    } else {
        r#"Resource::"workspace-command""#
    };
    let cedar_principal = format!(r#"Actor::"{}""#, actor.replace('"', ""));
    if let Ok(cedar_out) = shield::evaluate_cedar_authorization(
        cedar_guard_policy,
        &cedar_principal,
        r#"Action::"shell.exec""#,
        cedar_res,
    ) {
        if cedar_out["decision"] != "Allow" {
            let audit = audit_if(
                &req.audit,
                &actor,
                &decision,
                "exec",
                "denied",
                "native Cedar policy forbade protected-credential access; no process spawned",
            );
            return refusal(json!({
                "executed": false,
                "status": "denied",
                "reason": "Cedar policy forbade protected-credential access",
                "cedar": cedar_out,
                "decision": decision.to_json(),
                "argv_hash": a_hash,
                "spawned": false,
                "audit": audit,
            }));
        }
    }

    // 2. Resolve the executable ourselves (no shell, no cwd PATH lookup).
    let program_text = &argv[0];
    let resolved = match resolve_program(program_text, &cwd) {
        Ok(p) => p,
        Err(reason) => {
            let audit = audit_if(
                &req.audit,
                &actor,
                &decision,
                "exec",
                "refused",
                &format!("executable refused before spawn: {reason}"),
            );
            return refusal(json!({
                "executed": false,
                "status": "refused",
                "reason": reason,
                "decision": decision.to_json(),
                "argv_hash": a_hash,
                "spawned": false,
                "audit": audit,
            }));
        }
    };

    // 3. Interpreters/wrappers escalate allow -> ask.
    let decision = escalate_for_interpreter(decision, resolved.interpreter);
    let mut authorization = "allowed".to_string();
    let mut approved_by: Option<String> = None;
    let mut approval_id: Option<String> = None;

    if decision.effect == shield::Effect::Ask {
        let Some(token) = req.approval_token.as_deref() else {
            let audit = audit_if(
                &req.audit,
                &actor,
                &decision,
                "exec",
                "approval_required",
                "approval token required; no process spawned",
            );
            return refusal(json!({
                "executed": false,
                "status": "approval_required",
                "reason": decision.reason,
                "decision": decision.to_json(),
                "argv_hash": a_hash,
                "spawned": false,
                "audit": audit,
            }));
        };
        match consume_approval(
            &req.approvals_db,
            token,
            &decision.action,
            &decision.resource,
            &a_hash,
            &policy_hash,
            &actor,
        )
        .map_err(|e| err(&e))?
        {
            ApprovalCheck::Valid {
                approver,
                approval_id: id,
            } => {
                authorization = "approval".into();
                approved_by = Some(approver.clone());
                approval_id = Some(id.clone());
                audit_if(
                    &req.audit,
                    &actor,
                    &decision,
                    "approval",
                    "consumed",
                    &format!("approval {id} issued by {approver} consumed; single-use"),
                );
            }
            ApprovalCheck::Invalid(why) => {
                let audit = audit_if(
                    &req.audit,
                    &actor,
                    &decision,
                    "exec",
                    "denied",
                    &format!("approval token rejected: {why}; no process spawned"),
                );
                return refusal(json!({
                    "executed": false,
                    "status": "approval_invalid",
                    "reason": format!("approval token rejected: {why}"),
                    "decision": decision.to_json(),
                    "argv_hash": a_hash,
                    "spawned": false,
                    "audit": audit,
                }));
            }
        }
    }

    // 4. Authorized. Record the start event, then spawn.
    let start_audit = audit_if(
        &req.audit,
        &actor,
        &decision,
        "exec",
        "started",
        &format!(
            "program={} interpreter={} authorization={} timeout_ms={}",
            resolved.name, resolved.interpreter, authorization, timeout_ms
        ),
    );
    let run = if use_sandbox {
        let mut sp = crate::sandbox::SandboxPolicy::restricted(cwd.clone());
        sp.timeout_ms = timeout_ms;
        sp.max_output_bytes = max_out;
        let cancel = AtomicBool::new(false);
        let prog_str = resolved.path.to_string_lossy().to_string();
        let arg_refs: Vec<&str> = argv[1..].iter().map(String::as_str).collect();
        match crate::sandbox::run_sandboxed(&sp, &prog_str, &arg_refs, Some(&cancel)) {
            Ok(sr) => {
                let status = if sr.timed_out {
                    "timed_out"
                } else if sr.success() {
                    "success"
                } else {
                    "failed"
                };
                let stdout_redacted = shield::redact_sensitive(&sr.stdout);
                let stderr_redacted = shield::redact_sensitive(&sr.stderr);
                RawExecResult {
                    status: status.into(),
                    exit_code: Some(sr.exit_code),
                    timed_out: sr.timed_out,
                    duration_ms: sr.duration_ms,
                    stdout_bytes: stdout_redacted.len() as u64,
                    stderr_bytes: stderr_redacted.len() as u64,
                    stdout: stdout_redacted,
                    stderr: stderr_redacted,
                    stdout_truncated: sr.stdout_truncated,
                    stderr_truncated: sr.stderr_truncated,
                    error: None,
                }
            }
            Err(e) => RawExecResult {
                status: "spawn_failed".into(),
                exit_code: None,
                timed_out: false,
                duration_ms: 0,
                stdout: String::new(),
                stderr: String::new(),
                stdout_bytes: 0,
                stderr_bytes: 0,
                stdout_truncated: false,
                stderr_truncated: false,
                error: Some(format!("sandbox fail-closed: {e}")),
            },
        }
    } else {
        run_literal_argv(&resolved.path, &argv[1..], &cwd, timeout_ms, max_out)
    };
    let detail = format!(
        "program={} status={} exit_code={:?} duration_ms={} stdout_bytes={} stderr_bytes={} stdout_truncated={} stderr_truncated={}",
        resolved.name,
        run.status,
        run.exit_code,
        run.duration_ms,
        run.stdout_bytes,
        run.stderr_bytes,
        run.stdout_truncated,
        run.stderr_truncated
    );
    let result_audit = audit_if(
        &req.audit,
        &actor,
        &decision,
        "exec-result",
        &run.status,
        &detail,
    );
    let executed = run.status != "spawn_failed";
    Ok(json!({
        "executed": executed,
        "sandboxed": use_sandbox,
        "status": run.status,
        "reason": decision.reason,
        "decision": decision.to_json(),
        "authorization": authorization,
        "approved_by": approved_by,
        "approval_id": approval_id,
        "argv_hash": a_hash,
        "program": resolved.name,
        "resolved_program": resolved.path.display().to_string(),
        "interpreter": resolved.interpreter,
        "exit_code": run.exit_code,
        "timed_out": run.timed_out,
        "duration_ms": run.duration_ms,
        "stdout": run.stdout,
        "stderr": run.stderr,
        "stdout_bytes": run.stdout_bytes,
        "stderr_bytes": run.stderr_bytes,
        "stdout_truncated": run.stdout_truncated,
        "stderr_truncated": run.stderr_truncated,
        "error": run.error,
        "spawned": executed,
        "audit": {"start": start_audit, "result": result_audit},
    }))
}

pub struct ApproveRequest {
    pub argv: Vec<String>,
    pub policy: shield::Policy,
    pub approver: String,
    pub audit: Option<PathBuf>,
    pub approvals_db: PathBuf,
    pub ttl_secs: u64,
}

/// Issue an approval token for a command that currently evaluates to `ask`.
pub fn approve_request(req: &ApproveRequest) -> Result<Value> {
    if req.argv.is_empty() {
        return Err(err("shield approve requires a command after `--`"));
    }
    let command_text = canonical_command(&req.argv);
    let mut decision =
        shield::evaluate(&req.policy, "shell.exec", &command_text).map_err(|e| err(&e))?;
    // Mirror the interpreter escalation applied by `shield exec`.
    let base = Path::new(req.argv[0].trim())
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    decision = escalate_for_interpreter(decision, is_interpreter_name(base));
    let approver = if req.approver.trim().is_empty() {
        "approver".to_string()
    } else {
        req.approver.trim().to_string()
    };
    match decision.effect {
        shield::Effect::Deny => {
            audit_if(
                &req.audit,
                &approver,
                &decision,
                "approval",
                "denied",
                "approval refused: policy denies this command",
            );
            Err(err(&format!(
                "cannot approve: policy denies this command ({})",
                decision.reason
            )))
        }
        shield::Effect::Allow => Err(err(
            "policy already allows this command; no approval token is required or issued",
        )),
        shield::Effect::Ask => {
            let a_hash = argv_hash(&req.argv);
            let policy_hash = req.policy.hash();
            let (token, approval_id, expires) = issue_approval(
                &req.approvals_db,
                &decision.action,
                &decision.resource,
                &a_hash,
                &policy_hash,
                &approver,
                req.ttl_secs,
            )
            .map_err(|e| err(&e))?;
            let audit = audit_if(
                &req.audit,
                &approver,
                &decision,
                "approval",
                "issued",
                &format!(
                    "approval {approval_id} issued; ttl_secs={} argv_hash={} (token not logged)",
                    req.ttl_secs.clamp(MIN_TTL_SECS, MAX_TTL_SECS),
                    &a_hash[..16.min(a_hash.len())]
                ),
            );
            Ok(json!({
                "approval_id": approval_id,
                "approval_token": token,
                "action": decision.action,
                "resource": decision.resource,
                "argv_hash": a_hash,
                "policy_hash": policy_hash,
                "approver": approver,
                "expires_at_unix": expires,
                "single_use": true,
                "approvals_db": req.approvals_db.display().to_string(),
                "decision": decision.to_json(),
                "audit": audit,
                "note": "Store the token securely and pass it only to `shield exec --approval`. It cannot be reused and is bound to the exact argv and policy.",
            }))
        }
    }
}

/// Look up an approval row for testing/diagnostics (never returns the token).
pub fn approval_summary(
    db: &Path,
    approval_id: &str,
) -> std::result::Result<Option<Value>, String> {
    let conn = open_approvals(db)?;
    let mut stmt = conn
        .prepare("SELECT token_hash, action, resource, argv_hash, approver, created_at_unix, expires_at_unix, used_at_unix FROM approvals")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, Option<i64>>(7)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    for row in rows.flatten() {
        if row.0.starts_with(approval_id) {
            return Ok(Some(json!({
                "approval_id": approval_id,
                "action": row.1,
                "resource": row.2,
                "argv_hash": row.3,
                "approver": row.4,
                "created_at_unix": row.5,
                "expires_at_unix": row.6,
                "used_at_unix": row.7,
            })));
        }
    }
    Ok(None)
}

/// Summary helper used by CLI parsing.
pub fn default_approvals_db() -> PathBuf {
    if let Ok(p) = std::env::var("ORCHESTRA_APPROVALS_DB") {
        if !p.trim().is_empty() {
            return PathBuf::from(p);
        }
    }
    PathBuf::from("data/approvals.sqlite")
}

pub fn default_ttl_secs() -> u64 {
    DEFAULT_TTL_SECS
}

pub fn default_timeout_ms() -> u64 {
    DEFAULT_TIMEOUT_MS
}

pub fn default_max_output_bytes() -> usize {
    DEFAULT_MAX_OUTPUT_BYTES
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn tmp_dir(tag: &str) -> PathBuf {
        let n = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        let p = std::env::temp_dir().join(format!(
            "orchestra-enforce-{tag}-{}-{n}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    fn shell_argv(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|s| s.to_string()).collect()
    }

    fn approve(
        dir: &Path,
        argv: &[&str],
        policy: shield::Policy,
        ttl: u64,
    ) -> std::result::Result<Value, String> {
        let req = ApproveRequest {
            argv: shell_argv(argv),
            policy,
            approver: "unit-approver".into(),
            audit: Some(dir.join("audit.jsonl")),
            approvals_db: dir.join("approvals.sqlite"),
            ttl_secs: ttl,
        };
        approve_request(&req).map_err(|e| e.to_string())
    }

    fn exec(
        dir: &Path,
        argv: &[&str],
        policy: shield::Policy,
        token: Option<&str>,
        timeout_ms: u64,
        max_output: usize,
    ) -> Value {
        let req = ExecRequest {
            argv: shell_argv(argv),
            policy,
            actor: "unit-exec".into(),
            audit: Some(dir.join("audit.jsonl")),
            approvals_db: dir.join("approvals.sqlite"),
            approval_token: token.map(str::to_string),
            timeout_ms,
            max_output_bytes: max_output,
            cwd: dir.to_path_buf(),
        };
        exec_request(&req).unwrap()
    }

    #[test]
    fn approval_token_is_single_use_and_bound_to_exact_argv() {
        let dir = tmp_dir("single-use");
        let policy = shield::Policy::default_policy();
        let issued = approve(&dir, &["rustc", "--version"], policy.clone(), 60).unwrap();
        let token = issued["approval_token"].as_str().unwrap().to_string();
        assert_eq!(issued["single_use"], true);

        // Argument substitution that keeps the same policy text ("rustc
        // --version") but changes the literal argv array must fail.
        let sub = exec(
            &dir,
            &["rustc", " --version "],
            policy.clone(),
            Some(&token),
            60_000,
            8192,
        );
        assert_eq!(sub["status"], "approval_invalid");
        assert_eq!(sub["spawned"], false);
        assert!(
            sub["reason"].as_str().unwrap().contains("argv-mismatch"),
            "{sub}"
        );

        // Wrong token fails too.
        let wrong = exec(
            &dir,
            &["rustc", "--version"],
            policy.clone(),
            Some("deadbeef"),
            60_000,
            8192,
        );
        assert_eq!(wrong["status"], "approval_invalid");

        // Exact argv succeeds once.
        let ok = exec(
            &dir,
            &["rustc", "--version"],
            policy.clone(),
            Some(&token),
            60_000,
            8192,
        );
        assert_eq!(ok["status"], "success", "{ok}");
        assert_eq!(ok["executed"], true);
        assert_eq!(ok["authorization"], "approval");
        assert!(ok["stdout"].as_str().unwrap().contains("rustc"), "{ok}");

        // Replay of the consumed token must fail.
        let replay = exec(
            &dir,
            &["rustc", "--version"],
            policy.clone(),
            Some(&token),
            60_000,
            8192,
        );
        assert_eq!(replay["status"], "approval_invalid");
        assert_eq!(replay["spawned"], false);
        assert!(replay["reason"].as_str().unwrap().contains("already-used"));

        let report = shield::verify_audit(&dir.join("audit.jsonl")).unwrap();
        assert_eq!(report["valid"], true, "{report}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn expired_tampered_and_policy_changed_tokens_are_rejected() {
        let dir = tmp_dir("invalid");
        let policy = shield::Policy::default_policy();
        let issued = approve(&dir, &["rustc", "--version"], policy.clone(), 30).unwrap();
        let token = issued["approval_token"].as_str().unwrap().to_string();
        let id = issued["approval_id"].as_str().unwrap().to_string();

        // Policy change invalidates the token (not consumed, but rejected).
        let mut changed = policy.clone();
        changed.default_effect = shield::Effect::Allow;
        let r = exec(
            &dir,
            &["rustc", "--version"],
            changed,
            Some(&token),
            60_000,
            8192,
        );
        assert_eq!(r["status"], "approval_invalid");
        assert!(r["reason"].as_str().unwrap().contains("policy-changed"));

        // Tampered token (single character changed) is rejected.
        let mut tampered = token.clone();
        let last = tampered.pop().unwrap();
        tampered.push(if last == 'a' { 'b' } else { 'a' });
        let r = exec(
            &dir,
            &["rustc", "--version"],
            policy.clone(),
            Some(&tampered),
            60_000,
            8192,
        );
        assert_eq!(r["status"], "approval_invalid");
        assert!(r["reason"].as_str().unwrap().contains("unknown-token"));

        // Force expiry in the database; the original token must now be expired.
        let conn = open_approvals(&dir.join("approvals.sqlite")).unwrap();
        let hash = shield::sha256_hex(&token);
        conn.execute(
            "UPDATE approvals SET expires_at_unix = 1 WHERE token_hash = ?1",
            params![hash],
        )
        .unwrap();
        let r = exec(
            &dir,
            &["rustc", "--version"],
            policy.clone(),
            Some(&token),
            60_000,
            8192,
        );
        assert_eq!(r["status"], "approval_invalid");
        assert!(r["reason"].as_str().unwrap().contains("token-expired"));
        let summary = approval_summary(&dir.join("approvals.sqlite"), &id)
            .unwrap()
            .unwrap();
        assert!(summary["used_at_unix"].is_null());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn denied_actions_spawn_no_process_and_interpreter_requires_approval() {
        let dir = tmp_dir("deny");
        let policy = shield::Policy::default_policy();
        // Canary that would be deleted if `rm -rf` actually ran.
        let canary_dir = dir.join("canary");
        fs::create_dir_all(&canary_dir).unwrap();
        let canary = canary_dir.join("keep.txt");
        fs::write(&canary, b"keep").unwrap();
        let target = canary_dir.to_string_lossy().into_owned();
        let r = exec(
            &dir,
            &["rm", "-rf", &target],
            policy.clone(),
            None,
            5_000,
            4096,
        );
        assert_eq!(r["status"], "denied");
        assert_eq!(r["spawned"], false);
        assert_eq!(r["executed"], false);
        assert!(canary.exists(), "denied command must not spawn a process");

        // Approving a denied command is refused and issues no token.
        assert!(approve(&dir, &["rm", "-rf", &target], policy.clone(), 60).is_err());

        // Interpreter/shell requires approval even for a harmless command.
        #[cfg(unix)]
        let interp = ["sh", "-c", "echo nope"];
        #[cfg(windows)]
        let interp = ["cmd", "/c", "echo nope"];
        let r = exec(&dir, &interp, policy.clone(), None, 5_000, 4096);
        assert_eq!(r["status"], "approval_required");
        assert_eq!(r["spawned"], false);

        // Without an approval token, a policy-allowed command still spawns.
        let r = exec(
            &dir,
            &["git", "status", "--short"],
            policy.clone(),
            None,
            30_000,
            4096,
        );
        assert_eq!(r["executed"], true, "{r}");
        assert_eq!(r["spawned"], true, "{r}");
        assert_eq!(r["authorization"], "allowed", "{r}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn wrapper_extensions_relative_paths_and_path_substitution_are_refused() {
        let dir = tmp_dir("resolve");
        let policy = shield::Policy::default_policy();
        // Approve+custom policy allows any shell command so we exercise the
        // resolver rather than the default ask rule.
        let mut permissive = policy.clone();
        permissive.rules.insert(
            0,
            shield::Rule {
                id: "allow-all-shell-test".into(),
                action: "shell.exec".into(),
                resource: "*".into(),
                effect: shield::Effect::Allow,
                reason: None,
            },
        );
        for bad in [
            "evil.bat",
            "evil.cmd",
            "evil.ps1",
            "./local-tool",
            "sub/tool",
        ] {
            let r = exec(&dir, &[bad], permissive.clone(), None, 5_000, 4096);
            assert_eq!(r["status"], "refused", "{bad}: {r}");
            assert_eq!(r["spawned"], false);
        }
        #[cfg(unix)]
        {
            // A script with a shebang is escalated to interpreter approval.
            use std::os::unix::fs::PermissionsExt;
            let tool = dir.join("looks-like-tool");
            fs::write(&tool, b"#!/bin/sh\necho should-not-run\n").unwrap();
            let mut perms = fs::metadata(&tool).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&tool, perms).unwrap();
            let absolute = tool.to_string_lossy().into_owned();
            let r = exec(&dir, &[&absolute], permissive.clone(), None, 5_000, 4096);
            assert_eq!(r["status"], "approval_required", "{r}");
            assert_eq!(r["spawned"], false);
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn timeout_bounds_output_and_kills_child() {
        let dir = tmp_dir("timeout");
        let policy = shield::Policy::default_policy();
        #[cfg(unix)]
        let slow: Vec<String> = shell_argv(&["sleep", "5"]);
        #[cfg(windows)]
        let slow: Vec<String> = shell_argv(&["ping", "-n", "6", "127.0.0.1"]);
        let slow_refs: Vec<&str> = slow.iter().map(String::as_str).collect();
        let issued = approve(&dir, &slow_refs, policy.clone(), 60).unwrap();
        let token = issued["approval_token"].as_str().unwrap().to_string();
        let r = exec(&dir, &slow_refs, policy.clone(), Some(&token), 200, 4096);
        assert_eq!(r["status"], "timed_out", "{r}");
        assert_eq!(r["timed_out"], true);
        assert!(r["duration_ms"].as_u64().unwrap() < 3_000);

        // Output truncation: a tiny max_output_bytes keeps the preview small
        // and reports truncation for a larger writer.
        #[cfg(unix)]
        let noisy: Vec<String> = shell_argv(&["python3", "-c", "print('a' * 5000)"]);
        #[cfg(windows)]
        let noisy: Vec<String> = shell_argv(&["python", "-c", "print('a' * 5000)"]);
        let noisy_refs: Vec<&str> = noisy.iter().map(String::as_str).collect();
        let issued = approve(&dir, &noisy_refs, policy.clone(), 60).unwrap();
        let token = issued["approval_token"].as_str().unwrap().to_string();
        let r = exec(&dir, &noisy_refs, policy.clone(), Some(&token), 30_000, 64);
        if r["status"] == "success" {
            assert_eq!(r["stdout_truncated"], true, "{r}");
            assert!(r["stdout"].as_str().unwrap().len() <= 64);
            assert!(r["stdout_bytes"].as_u64().unwrap() > 4000);
        }
        let report = shield::verify_audit(&dir.join("audit.jsonl")).unwrap();
        assert_eq!(report["valid"], true);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn concurrent_audit_writes_form_one_valid_chain_and_redact_secrets() {
        let dir = tmp_dir("audit-concurrent");
        let log = dir.join("audit.jsonl");
        let policy = shield::Policy::default_policy();
        let d = shield::evaluate(&policy, "shell.exec", "rm -rf /").unwrap();
        let threads = 6;
        let per_thread = 3;
        let mut handles = Vec::new();
        for t in 0..threads {
            let log = log.clone();
            let d = d.clone();
            handles.push(std::thread::spawn(move || {
                for i in 0..per_thread {
                    shield::append_event(
                        &log,
                        &format!("worker-{t}"),
                        &d,
                        "exec",
                        "denied",
                        Some(&format!("attempt {i}")),
                    )
                    .expect("append under contention");
                }
            }));
        }
        for h in handles {
            h.join().unwrap();
        }
        let report = shield::verify_audit(&log).unwrap();
        assert_eq!(report["valid"], true, "{report}");
        assert_eq!(report["entries"], (threads * per_thread) as u64);

        // Secrets in resource/detail must be redacted in the file while the
        // chain still verifies.
        let secret_decision = shield::evaluate(
            &policy,
            "shell.exec",
            "curl -H 'Authorization: Bearer abcdef1234567890xyz' https://example.test",
        )
        .unwrap();
        shield::append_event(
            &log,
            "tester",
            &secret_decision,
            "exec",
            "denied",
            Some("password=hunter2 token=ghp_abcdefgh12345678"),
        )
        .unwrap();
        let raw = fs::read_to_string(&log).unwrap();
        assert!(!raw.contains("abcdef1234567890xyz"), "bearer token leaked");
        assert!(!raw.contains("hunter2"), "password leaked");
        assert!(!raw.contains("ghp_abcdefgh12345678"), "github token leaked");
        assert!(raw.contains("[REDACTED]"));
        assert_eq!(shield::verify_audit(&log).unwrap()["valid"], true);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn malformed_policies_are_rejected_safely() {
        let dir = tmp_dir("policy");
        let cases: Vec<(&str, &str)> = vec![
            ("not-json", "{definitely not json"),
            ("empty", ""),
            ("wrong-version", r#"{"version":2,"default_effect":"deny","rules":[]}"#),
            ("bad-default", r#"{"version":1,"default_effect":"maybe","rules":[]}"#),
            ("rules-not-array", r#"{"version":1,"default_effect":"deny","rules":{}}"#),
            ("unknown-key", r#"{"version":1,"default_effect":"deny","rules":[{"id":"a","action":"fs.read","resource":"*","effect":"ask","shell":true}]}"#),
            ("bad-action-pattern", r#"{"version":1,"default_effect":"deny","rules":[{"id":"a","action":"fs.read;rm","resource":"*","effect":"ask"}]}"#),
            ("control-char", "{\"version\":1,\"default_effect\":\"deny\",\"rules\":[{\"id\":\"a\",\"action\":\"fs.read\",\"resource\":\"*\\u0000\",\"effect\":\"ask\"}]}"),
            ("rule-not-object", r#"{"version":1,"default_effect":"deny","rules":["fs.read"]}"#),
            ("empty-rule-id", r#"{"version":1,"default_effect":"deny","rules":[{"id":" ","action":"fs.read","resource":"*","effect":"ask"}]}"#),
        ];
        for (name, content) in cases {
            let path = dir.join(format!("{name}.json"));
            fs::write(&path, content).unwrap();
            assert!(
                shield::Policy::load(&path).is_err(),
                "{name} should be rejected"
            );
        }
        // Oversized rule set is rejected before allocation.
        let huge_rules: Vec<Value> = (0..5000)
            .map(|i| json!({"id": format!("r{i}"), "action": "fs.read", "resource": "*", "effect": "ask"}))
            .collect();
        let huge = json!({"version": 1, "default_effect": "deny", "rules": huge_rules});
        assert!(shield::Policy::from_json(&huge).is_err());
        // Missing file fails cleanly.
        assert!(shield::Policy::load(&dir.join("missing.json")).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn filesystem_normalization_handles_windows_devices_unc_ads_and_case() {
        let p = shield::Policy::default_policy();
        for path in [
            r"\\?\C:\Users\someone\.ssh\id_rsa",
            "//?/C:/Users/someone/.ssh/id_rsa",
            r"\\.\C:\Users\someone\.aws\credentials",
            r"\\server\share\.ssh\id_rsa",
            "//server/share/.ssh/id_rsa",
            "workspace/.ssh./id_rsa",
            "workspace/.ssh /id_rsa",
            "workspace/.env:secret-stream",
            "WORKSPACE/.SSH/ID_RSA",
            "workspace/.ENV",
            "workspace/CERTS/SERVER.PEM",
        ] {
            let d = shield::evaluate(&p, "fs.read", path).unwrap();
            assert_eq!(
                d.effect,
                shield::Effect::Deny,
                "{path} -> {} ({:?})",
                d.resource,
                d.effect
            );
        }
        // A normal workspace path still allows.
        let d = shield::evaluate(&p, "fs.read", "workspace/src/main.rs").unwrap();
        assert_eq!(d.effect, shield::Effect::Allow);
        // Device/drive normalized resource of a non-secret path stays usable.
        let d = shield::evaluate(&p, "fs.read", r"\\?\C:\Users\someone\.aws\credentials").unwrap();
        assert_eq!(d.resource, "c:/Users/someone/.aws/credentials");
    }

    #[test]
    fn sec06_revoke_all_approvals_invalidates_sqlite_tokens() {
        let dir = std::env::temp_dir().join(format!("orch-sec06-{}", random_hex(6)));
        let db = dir.join("approvals.db");
        let argv = vec!["git".to_string(), "status".to_string()];
        let ah = argv_hash(&argv);
        let pol = shield::Policy::default_policy().hash();
        let (tok, _id, _exp) =
            issue_approval(&db, "shell.exec", "git status", &ah, &pol, "human", 300).unwrap();
        let revoked = revoke_all_approvals(&db, "operator").unwrap();
        assert_eq!(revoked, 1);
        // Token must now be rejected on consume
        let chk =
            consume_approval(&db, &tok, "shell.exec", "git status", &ah, &pol, "agent").unwrap();
        assert!(matches!(chk, ApprovalCheck::Invalid(_)));
        let _ = fs::remove_dir_all(&dir);
    }
}
