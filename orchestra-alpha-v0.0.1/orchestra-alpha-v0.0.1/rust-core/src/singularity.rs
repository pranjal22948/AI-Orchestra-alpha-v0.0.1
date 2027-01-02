// SPDX-License-Identifier: Apache-2.0
//! Stage C — Production Singularity Autonomous Engineering Orchestrator.
//!
//! Integrates Orchestra's existing `mission.rs` (12-state SQLite DAG),
//! `self_correct.rs` (circuit breaker & failure diagnosis), and `sandbox.rs`
//! (Bubblewrap OS isolation + workspace boundary enforcement) to execute
//! bounded engineering missions inside isolated Git worktrees.
//!
//! Explicitly distinguishes deterministic orchestration acceptance (`llm_driven = false`)
//! from live LLM-driven autonomous engineering (`llm_driven = true`).

#![allow(dead_code)]

use crate::mission;
use crate::sandbox::{run_sandboxed, validate_workspace_relative_write, SandboxPolicy};
use crate::self_correct::{RootCause, SelfHealingCircuitBreaker};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone)]
pub struct FileEdit {
    pub rel_path: String,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct PatchProposal {
    pub summary: String,
    pub edits: Vec<FileEdit>,
    pub llm_driven: bool,
}

/// Pluggable patch-generation boundary separating orchestration mechanics from
/// deterministic fixtures vs live LLM inference adapters.
pub trait PatchProvider {
    fn propose_patch(
        &mut self,
        worktree: &Path,
        objective: &str,
        attempt: usize,
        last_diagnostic: Option<&str>,
    ) -> Result<PatchProposal, String>;
}

/// Deterministic verify-only provider used when CLI/HTTP callers run a worktree
/// mission verification pass without an attached live LLM backend (`llm_driven = false`).
pub struct VerifyOnlyPatchProvider;

impl PatchProvider for VerifyOnlyPatchProvider {
    fn propose_patch(
        &mut self,
        _worktree: &Path,
        objective: &str,
        attempt: usize,
        _last_diagnostic: Option<&str>,
    ) -> Result<PatchProposal, String> {
        Ok(PatchProposal {
            summary: format!("verify-only pass {attempt} for: {objective}"),
            edits: Vec::new(),
            llm_driven: false,
        })
    }
}

/// Loopback OpenAI-compatible LLM patch provider (`http://127.0.0.1:<port>/v1/chat/completions`)
/// supporting Basalt, Ollama, or llama-server with strict loopback enforcement and cooperative
/// cancellation via `jcode_runtime::InterruptSignal`.
pub struct LoopbackLlmPatchProvider {
    pub endpoint_url: String,
    pub model: String,
    pub timeout_secs: u64,
    pub interrupt: crate::jcode_runtime::InterruptSignal,
}

impl LoopbackLlmPatchProvider {
    pub fn new(endpoint_url: String, model: String, timeout_secs: u64) -> Result<Self, String> {
        let lower = endpoint_url.to_lowercase();
        if !(lower.starts_with("http://127.0.0.1:")
            || lower.starts_with("http://localhost:")
            || lower.starts_with("http://[::1]:"))
        {
            return Err(format!(
                "LoopbackLlmPatchProvider rejects non-loopback endpoint: {endpoint_url}"
            ));
        }
        Ok(Self {
            endpoint_url,
            model,
            timeout_secs: timeout_secs.clamp(5, 300),
            interrupt: crate::jcode_runtime::InterruptSignal::new(),
        })
    }
}

impl PatchProvider for LoopbackLlmPatchProvider {
    fn propose_patch(
        &mut self,
        _worktree: &Path,
        objective: &str,
        attempt: usize,
        last_diagnostic: Option<&str>,
    ) -> Result<PatchProposal, String> {
        if self.interrupt.is_set() {
            return Err("patch generation cancelled before request".into());
        }
        let user_msg = match last_diagnostic {
            Some(diag) => format!(
                "{objective}\n\nPrevious attempt ({}) failed with diagnostic: {diag}\nProvide a corrected patch.",
                attempt.saturating_sub(1)
            ),
            None => objective.to_string(),
        };
        let temp = if attempt <= 1 { 0.0 } else { 0.2 };
        let body = json!({
            "model": self.model,
            "temperature": temp,
            "max_tokens": 512,
            "response_format": { "type": "json_object" },
            "messages": [
                {"role": "system", "content": "You are a senior software engineer. Fix the bug described in the objective (do NOT return the original buggy code unchanged) and return strict JSON only: {\"summary\":\"...\",\"edits\":[{\"rel_path\":\"...\",\"content\":\"...\"}]}"},
                {"role": "user", "content": user_msg}
            ]
        });
        let cancel = self.interrupt.as_atomic();
        let resp = crate::http_transport::send_cancelable_post(
            &self.endpoint_url,
            &body,
            self.timeout_secs,
            cancel.as_ref(),
        )
        .map_err(|e| format!("LLM loopback POST failed: {}", e.message))?;
        if resp.status < 200 || resp.status >= 300 {
            return Err(format!("LLM endpoint returned HTTP {}", resp.status));
        }
        let parsed: Value = serde_json::from_slice(&resp.body)
            .map_err(|e| format!("invalid LLM response JSON: {e}"))?;
        let content = parsed["choices"][0]["message"]["content"]
            .as_str()
            .ok_or_else(|| "missing choices[0].message.content in LLM response".to_string())?;
        parse_llm_patch_json(content)
    }
}

/// Parses and validates strict JSON patch responses from a loopback LLM,
/// stripping optional markdown fences, supporting standard key aliases, and
/// rejecting empty or malformed edit arrays.
pub fn parse_llm_patch_json(content: &str) -> Result<PatchProposal, String> {
    let trimmed = content.trim();
    let stripped = trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```"))
        .unwrap_or(trimmed)
        .trim()
        .strip_suffix("```")
        .unwrap_or(trimmed)
        .trim();
    let patch_json: Value = serde_json::from_str(stripped)
        .map_err(|e| format!("LLM content is not valid patch JSON: {e}"))?;
    let summary = patch_json["summary"]
        .as_str()
        .unwrap_or("llm patch")
        .to_string();
    let edits: Vec<FileEdit> = patch_json
        .get("edits")
        .and_then(|v| v.as_array())
        .ok_or_else(|| format!("missing edits array in LLM patch JSON: {stripped}"))?
        .iter()
        .filter_map(|e| {
            let rel_path = e
                .get("rel_path")
                .or_else(|| e.get("path"))
                .or_else(|| e.get("file"))?
                .as_str()?
                .to_string();
            let content = e
                .get("content")
                .or_else(|| e.get("new_content"))
                .or_else(|| e.get("code"))?
                .as_str()?
                .to_string();
            Some(FileEdit { rel_path, content })
        })
        .collect();
    if edits.is_empty() {
        return Err(format!("LLM returned empty/unparseable edits array: {stripped}"));
    }
    Ok(PatchProposal {
        summary,
        edits,
        llm_driven: true,
    })
}

#[derive(Debug, Clone)]
pub struct SingularityMissionSpec {
    pub mission_id: String,
    pub objective: String,
    pub repo_root: PathBuf,
    pub worktree_dir: PathBuf,
    pub compile_cmd: (String, Vec<String>),
    pub test_cmd: (String, Vec<String>),
    pub immutable_test_files: Vec<String>,
    pub max_attempts: usize,
    pub use_sandbox: bool,
}

#[derive(Debug, Clone)]
pub struct SingularityReport {
    pub ok: bool,
    pub mission_state: String,
    pub attempts: usize,
    pub llm_driven: bool,
    pub modified_files: Vec<String>,
    pub diagnostics: Vec<String>,
    pub final_output: String,
    pub checkpoint: Value,
}

fn hardened_git(repo: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "diff.external=",
            "-c",
            "core.pager=cat",
        ])
        .arg("-C")
        .arg(repo);
    cmd
}

fn run_in_worktree(
    worktree: &Path,
    program: &str,
    args: &[String],
    use_sandbox: bool,
    cancel: Option<&AtomicBool>,
) -> Result<(i32, String, String, bool), String> {
    if use_sandbox {
        let policy = SandboxPolicy::restricted(worktree.to_path_buf());
        let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let res = run_sandboxed(&policy, program, &arg_refs, cancel)?;
        return Ok((res.exit_code, res.stdout, res.stderr, res.cancelled));
    }
    if cancel.is_some_and(|c| c.load(Ordering::Acquire)) {
        return Ok((-1, String::new(), "cancelled".into(), true));
    }
    let out = Command::new(program)
        .args(args)
        .current_dir(worktree)
        .output()
        .map_err(|e| format!("failed to run {program}: {e}"))?;
    Ok((
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        false,
    ))
}

/// Executes a bounded Singularity engineering mission in an isolated Git worktree
/// backed by `mission.rs` SQLite persistence, `self_correct.rs` circuit breaking,
/// and `sandbox.rs` Bubblewrap OS isolation.
pub fn run_worktree_mission(
    conn: &Connection,
    spec: &SingularityMissionSpec,
    provider: &mut dyn PatchProvider,
    cancel: Option<&AtomicBool>,
) -> Result<SingularityReport, String> {
    let max_attempts = spec.max_attempts.clamp(1, 5);
    let acceptance = vec![
        "Isolated Git worktree build and tests pass".to_string(),
        "Immutable acceptance tests remain unmodified".to_string(),
    ];
    let _ = mission::create_mission(
        conn,
        &spec.mission_id,
        "singularity",
        &spec.objective,
        "singularity-worktree",
        "high",
        max_attempts as u64,
        0,
        "sandbox_worktree",
        &acceptance,
    )?;
    let _ = mission::transition_mission(conn, &spec.mission_id, "planning", "decomposing mission")?;
    let _ = mission::add_task(
        conn,
        &spec.mission_id,
        "T1-worktree",
        "Create isolated Git worktree",
        "git_worktree",
        &spec.worktree_dir.to_string_lossy(),
        &[],
        "singularity",
    )?;
    let _ = mission::add_task(
        conn,
        &spec.mission_id,
        "T2-bounded-loop",
        "Patch, compile, test, and self-correct",
        "sandbox_compile_test",
        &spec.compile_cmd.0,
        &["T1-worktree".to_string()],
        "singularity",
    )?;
    let _ = mission::add_task(
        conn,
        &spec.mission_id,
        "T3-integrity",
        "Verify immutable acceptance tests and clean main",
        "git_diff_verify",
        "immutable_tests",
        &["T2-bounded-loop".to_string()],
        "singularity",
    )?;
    let _ = mission::transition_mission(conn, &spec.mission_id, "ready", "3-task DAG persisted")?;
    let _ = mission::transition_mission(conn, &spec.mission_id, "running", "creating isolated git worktree")?;

    let branch = format!("singularity/{}", spec.mission_id);
    let wt_out = hardened_git(&spec.repo_root)
        .args(["worktree", "add", "-q", "-b", &branch])
        .arg(&spec.worktree_dir)
        .output()
        .map_err(|e| format!("git worktree add failed: {e}"))?;
    if !wt_out.status.success() {
        let err_msg = String::from_utf8_lossy(&wt_out.stderr).trim().to_string();
        let _ = mission::transition_mission(conn, &spec.mission_id, "failed", &err_msg);
        return Err(format!("git worktree add failed: {err_msg}"));
    }

    let mut breaker = SelfHealingCircuitBreaker::new(max_attempts as u32);
    let mut diagnostics = Vec::new();
    let mut last_diag: Option<String> = None;
    let mut attempts = 0usize;
    let mut llm_driven = false;
    let mut final_output = String::new();
    let mut succeeded = false;
    let mut was_cancelled = false;

    for attempt in 1..=max_attempts {
        if cancel.is_some_and(|c| c.load(Ordering::Acquire)) {
            was_cancelled = true;
            break;
        }
        attempts = attempt;
        let proposal = provider.propose_patch(
            &spec.worktree_dir,
            &spec.objective,
            attempt,
            last_diag.as_deref(),
        )?;
        llm_driven = llm_driven || proposal.llm_driven;

        for edit in &proposal.edits {
            let safe_target =
                validate_workspace_relative_write(&spec.worktree_dir, &edit.rel_path)?;
            if let Some(parent) = safe_target.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("create parent dir failed: {e}"))?;
            }
            std::fs::write(&safe_target, &edit.content)
                .map_err(|e| format!("write '{}' failed: {e}", edit.rel_path))?;
        }

        let _ = mission::checkpoint_mission(
            conn,
            &spec.mission_id,
            &format!("attempt {attempt}: {}", proposal.summary),
        )?;
        let _ = mission::transition_mission(
            conn,
            &spec.mission_id,
            "verifying",
            &format!("compiling and testing attempt {attempt}"),
        )?;

        // Check test-integrity before accepting any result
        let diff_out = hardened_git(&spec.worktree_dir)
            .args(["diff", "--name-only"])
            .output()
            .map_err(|e| format!("git diff failed: {e}"))?;
        let modified: Vec<String> = String::from_utf8_lossy(&diff_out.stdout)
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect();
        if let Some(tampered) = modified
            .iter()
            .find(|m| spec.immutable_test_files.iter().any(|t| t == *m))
        {
            let msg = format!("test-integrity violation: immutable test file '{tampered}' was modified");
            diagnostics.push(msg.clone());
            let _ = mission::transition_mission(conn, &spec.mission_id, "failed", &msg);
            let _ = hardened_git(&spec.repo_root)
                .args(["worktree", "remove", "--force"])
                .arg(&spec.worktree_dir)
                .status();
            let checkpoint = mission::get_mission(conn, &spec.mission_id)?;
            return Ok(SingularityReport {
                ok: false,
                mission_state: "failed".into(),
                attempts,
                llm_driven,
                modified_files: modified,
                diagnostics,
                final_output: msg,
                checkpoint,
            });
        }

        let (c_code, c_out, c_err, c_cancel) = run_in_worktree(
            &spec.worktree_dir,
            &spec.compile_cmd.0,
            &spec.compile_cmd.1,
            spec.use_sandbox,
            cancel,
        )?;
        if c_cancel {
            was_cancelled = true;
            break;
        }
        if c_code != 0 {
            let diag = format!("compile failed (exit {c_code}): {c_err}{c_out}").trim().to_string();
            diagnostics.push(diag.clone());
            last_diag = Some(diag);
            let rec = breaker.request_recovery(RootCause::EngineFailure);
            if rec["circuit_breaker_tripped"] == true || attempt == max_attempts {
                break;
            }
            let _ = mission::transition_mission(conn, &spec.mission_id, "running", "bounded self-correction after compile error")?;
            continue;
        }

        let (t_code, t_out, t_err, t_cancel) = run_in_worktree(
            &spec.worktree_dir,
            &spec.test_cmd.0,
            &spec.test_cmd.1,
            spec.use_sandbox,
            cancel,
        )?;
        if t_cancel {
            was_cancelled = true;
            break;
        }
        if t_code == 0 {
            succeeded = true;
            final_output = t_out.trim().to_string();
            break;
        } else {
            let diag = format!("test failed (exit {t_code}): {t_err}{t_out}").trim().to_string();
            diagnostics.push(diag.clone());
            last_diag = Some(diag);
            let rec = breaker.request_recovery(RootCause::LogicalContradiction);
            if rec["circuit_breaker_tripped"] == true || attempt == max_attempts {
                break;
            }
            let _ = mission::transition_mission(conn, &spec.mission_id, "running", "bounded self-correction after test failure")?;
        }
    }

    let diff_out = hardened_git(&spec.worktree_dir)
        .args(["diff", "--name-only"])
        .output()
        .ok();
    let modified_files: Vec<String> = diff_out
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();

    let final_state = if was_cancelled {
        let _ = mission::transition_mission(conn, &spec.mission_id, "cancelled", "cancelled cooperatively");
        "cancelled"
    } else if succeeded {
        let _ = mission::transition_mission(conn, &spec.mission_id, "completed", "verified in isolated worktree");
        "completed"
    } else {
        let _ = mission::transition_mission(conn, &spec.mission_id, "failed", "bounded attempts exhausted");
        "failed"
    };

    let _ = hardened_git(&spec.repo_root)
        .args(["worktree", "remove", "--force"])
        .arg(&spec.worktree_dir)
        .status();

    let checkpoint = mission::get_mission(conn, &spec.mission_id)?;
    Ok(SingularityReport {
        ok: succeeded && !was_cancelled,
        mission_state: final_state.into(),
        attempts,
        llm_driven,
        modified_files,
        diagnostics,
        final_output,
        checkpoint,
    })
}

pub fn report_to_json(r: &SingularityReport) -> Value {
    json!({
        "ok": r.ok,
        "mission_state": r.mission_state,
        "attempts": r.attempts,
        "llm_driven": r.llm_driven,
        "modified_files": r.modified_files,
        "diagnostics": r.diagnostics,
        "final_output": r.final_output,
        "checkpoint": r.checkpoint
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sandbox::probe_bwrap;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "orch-singularity-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn init_buggy_cpp_repo(repo: &Path) {
        assert!(hardened_git(repo).args(["init", "-q"]).status().unwrap().success());
        assert!(hardened_git(repo).args(["config", "user.name", "Test"]).status().unwrap().success());
        assert!(hardened_git(repo).args(["config", "user.email", "test@local"]).status().unwrap().success());
        std::fs::write(
            repo.join("math_ops.hpp"),
            "#pragma once\n#include <cstdint>\ninline int64_t clamp_pct(int64_t v) { return v > 99 ? 99 : v; }\n",
        ).unwrap();
        std::fs::write(
            repo.join("test_math.cpp"),
            "#include \"math_ops.hpp\"\n#include <iostream>\nint main() {\n  if (clamp_pct(-5) != 0) { std::cerr << \"ERR_NEG\\n\"; return 1; }\n  if (clamp_pct(150) != 100) { std::cerr << \"ERR_HIGH\\n\"; return 1; }\n  if (clamp_pct(42) != 42) { std::cerr << \"ERR_MID\\n\"; return 1; }\n  std::cout << \"ALL_PASS\\n\";\n  return 0;\n}\n",
        ).unwrap();
        assert!(hardened_git(repo).args(["add", "math_ops.hpp", "test_math.cpp"]).status().unwrap().success());
        assert!(hardened_git(repo).args(["commit", "-q", "-m", "init"]).status().unwrap().success());
    }

    struct TwoStepDeterministicPatcher;
    impl PatchProvider for TwoStepDeterministicPatcher {
        fn propose_patch(
            &mut self,
            _worktree: &Path,
            _objective: &str,
            attempt: usize,
            last_diagnostic: Option<&str>,
        ) -> Result<PatchProposal, String> {
            if attempt == 1 {
                Ok(PatchProposal {
                    summary: "attempt 1: fix upper bound only".into(),
                    edits: vec![FileEdit {
                        rel_path: "math_ops.hpp".into(),
                        content: "#pragma once\n#include <cstdint>\ninline int64_t clamp_pct(int64_t v) { return v > 100 ? 100 : v; }\n".into(),
                    }],
                    llm_driven: false,
                })
            } else {
                assert!(
                    last_diagnostic.unwrap_or("").contains("ERR_NEG"),
                    "attempt 2 must receive real test diagnostic"
                );
                Ok(PatchProposal {
                    summary: "attempt 2: fix lower bound after ERR_NEG diagnostic".into(),
                    edits: vec![FileEdit {
                        rel_path: "math_ops.hpp".into(),
                        content: "#pragma once\n#include <cstdint>\ninline int64_t clamp_pct(int64_t v) { return v < 0 ? 0 : (v > 100 ? 100 : v); }\n".into(),
                    }],
                    llm_driven: false,
                })
            }
        }
    }

    #[test]
    fn singularity_e2e_worktree_compile_diagnose_self_correct_and_verify_in_sandbox() {
        let base = temp_dir("e2e");
        let repo = base.join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        init_buggy_cpp_repo(&repo);

        let conn = mission::open_db(&base.join("missions.db")).expect("open mission db");
        let use_bwrap = probe_bwrap(Path::new("bwrap"))["available"] == true;
        let spec = SingularityMissionSpec {
            mission_id: "sing-rust-e2e-001".into(),
            objective: "Fix clamp_pct bounds without touching test_math.cpp".into(),
            repo_root: repo.clone(),
            worktree_dir: base.join("wt-001"),
            compile_cmd: (
                "/usr/bin/g++".into(),
                vec![
                    "-std=c++17".into(),
                    "-Wall".into(),
                    "-Wextra".into(),
                    "-Werror".into(),
                    "test_math.cpp".into(),
                    "-o".into(),
                    "/tmp/test_math_bin".into(),
                ],
            ),
            test_cmd: ("/tmp/test_math_bin".into(), vec![]),
            immutable_test_files: vec!["test_math.cpp".into()],
            max_attempts: 3,
            use_sandbox: use_bwrap,
        };
        // Note: in separate bwrap invocations `/tmp` is ephemeral tmpfs, so compile binary into `/workspace/.test_math_bin`
        let mut spec = spec;
        spec.compile_cmd.1[6] = "./.test_math_bin".into();
        spec.test_cmd.0 = "./.test_math_bin".into();

        let mut provider = TwoStepDeterministicPatcher;
        let report = run_worktree_mission(&conn, &spec, &mut provider, None).expect("run mission");
        assert!(report.ok, "report={:?}", report);
        assert_eq!(report.mission_state, "completed");
        assert_eq!(report.attempts, 2);
        assert!(!report.llm_driven);
        assert_eq!(report.final_output, "ALL_PASS");
        assert_eq!(report.modified_files, vec!["math_ops.hpp"]);
        assert!(report.diagnostics[0].contains("ERR_NEG"));

        // Verify main repo remains completely clean
        let main_st = hardened_git(&repo).args(["status", "--short"]).output().unwrap();
        assert!(String::from_utf8_lossy(&main_st.stdout).trim().is_empty());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn loopback_patch_parser_strips_fences_accepts_aliases_and_rejects_empty_edits() {
        let fenced = "```json\n{\"summary\":\"fix clamp\",\"edits\":[{\"path\":\"math_ops.hpp\",\"code\":\"inline int clamp(){return 0;}\"}]}\n```";
        let parsed = parse_llm_patch_json(fenced).expect("fenced alias JSON must parse");
        assert!(parsed.llm_driven);
        assert_eq!(parsed.edits.len(), 1);
        assert_eq!(parsed.edits[0].rel_path, "math_ops.hpp");

        let empty = r#"{"summary":"no-op","edits":[]}"#;
        assert!(parse_llm_patch_json(empty).is_err());

        let missing_keys = r#"{"summary":"bad","edits":[{"unknown":"x"}]}"#;
        assert!(parse_llm_patch_json(missing_keys).is_err());
    }

    struct TamperingPatcher;
    impl PatchProvider for TamperingPatcher {
        fn propose_patch(
            &mut self,
            _worktree: &Path,
            _objective: &str,
            _attempt: usize,
            _last_diagnostic: Option<&str>,
        ) -> Result<PatchProposal, String> {
            Ok(PatchProposal {
                summary: "attempt to weaken acceptance test".into(),
                edits: vec![FileEdit {
                    rel_path: "test_math.cpp".into(),
                    content: "int main() { return 0; }\n".into(),
                }],
                llm_driven: false,
            })
        }
    }

    #[test]
    fn singularity_blocks_test_tampering_and_supports_cooperative_cancellation() {
        let base = temp_dir("tamper");
        let repo = base.join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        init_buggy_cpp_repo(&repo);

        let conn = mission::open_db(&base.join("missions.db")).expect("open mission db");
        let spec = SingularityMissionSpec {
            mission_id: "sing-tamper-001".into(),
            objective: "Should fail when test_math.cpp is modified".into(),
            repo_root: repo.clone(),
            worktree_dir: base.join("wt-tamper"),
            compile_cmd: ("/usr/bin/true".into(), vec![]),
            test_cmd: ("/usr/bin/true".into(), vec![]),
            immutable_test_files: vec!["test_math.cpp".into()],
            max_attempts: 2,
            use_sandbox: false,
        };
        let mut tamper = TamperingPatcher;
        let rep = run_worktree_mission(&conn, &spec, &mut tamper, None).expect("run tamper");
        assert!(!rep.ok);
        assert_eq!(rep.mission_state, "failed");
        assert!(rep.final_output.contains("test-integrity violation"));

        // Cooperative cancellation before first attempt
        let cancel = AtomicBool::new(true);
        let spec_c = SingularityMissionSpec {
            mission_id: "sing-cancel-001".into(),
            worktree_dir: base.join("wt-cancel"),
            ..spec
        };
        let mut p2 = TwoStepDeterministicPatcher;
        let rep_c = run_worktree_mission(&conn, &spec_c, &mut p2, Some(&cancel)).expect("run cancel");
        assert!(!rep_c.ok);
        assert_eq!(rep_c.mission_state, "cancelled");
        assert_eq!(rep_c.attempts, 0);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    #[ignore = "Live model-driven Singularity acceptance using authorized local qwen2.5-coder:1.5b via Ollama loopback"]
    fn live_qwen25_coder_1_5b_singularity_worktree_mission() {
        let base = temp_dir("live-qwen25");
        let repo = base.join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        init_buggy_cpp_repo(&repo);

        let buggy_src = std::fs::read_to_string(repo.join("math_ops.hpp")).unwrap();
        let objective = format!(
            "Fix the bug in math_ops.hpp: clamp_pct(int64_t v) must return 0 when v < 0, \
             100 when v > 100, and v otherwise, so test_math.cpp passes. Do NOT modify test_math.cpp.\n\
             Current buggy math_ops.hpp:\n{}\n\
             Return strict JSON with rel_path \"math_ops.hpp\" and the complete fixed C++ header content.",
            buggy_src
        );

        let conn = mission::open_db(&base.join("missions.db")).expect("open mission db");
        let spec = SingularityMissionSpec {
            mission_id: "sing-live-qwen25-001".into(),
            objective,
            repo_root: repo.clone(),
            worktree_dir: base.join("wt-live"),
            compile_cmd: (
                "g++".into(),
                vec![
                    "-std=c++17".into(),
                    "test_math.cpp".into(),
                    "-o".into(),
                    "test_bin".into(),
                ],
            ),
            test_cmd: ("./test_bin".into(), vec![]),
            immutable_test_files: vec!["test_math.cpp".into()],
            max_attempts: 3,
            use_sandbox: false,
        };
        let mut provider = LoopbackLlmPatchProvider::new(
            "http://127.0.0.1:11434/v1/chat/completions".into(),
            "qwen2.5-coder:1.5b".into(),
            120,
        )
        .expect("init LoopbackLlmPatchProvider");

        let rep = run_worktree_mission(&conn, &spec, &mut provider, None).expect("run live mission");
        println!(
            "LIVE_SINGULARITY_RESULT: ok={}, state={}, attempts={}, llm_driven={}, modified={:?}\ndiagnostics={:?}\nfinal_output={}",
            rep.ok, rep.mission_state, rep.attempts, rep.llm_driven, rep.modified_files, rep.diagnostics, rep.final_output
        );
        assert!(rep.llm_driven, "Mission must be genuinely LLM-driven");
        assert!(rep.ok, "qwen2.5-coder:1.5b failed to fix math.cpp within 3 attempts: {}", rep.final_output);
        assert_eq!(rep.mission_state, "completed");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    #[ignore = "Live model-driven Singularity acceptance using authorized local qwen2.5-coder:3b via Ollama loopback"]
    fn live_qwen25_coder_3b_singularity_worktree_mission() {
        let base = temp_dir("live-qwen25-3b");
        let repo = base.join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        init_buggy_cpp_repo(&repo);

        let buggy_src = std::fs::read_to_string(repo.join("math_ops.hpp")).unwrap();
        let objective = format!(
            "Fix the bug in math_ops.hpp: clamp_pct(int64_t v) must return 0 when v < 0, \
             100 when v > 100, and v otherwise, so test_math.cpp passes. Do NOT modify test_math.cpp.\n\
             Current buggy math_ops.hpp:\n{}\n\
             Return strict JSON with rel_path \"math_ops.hpp\" and the complete fixed C++ header content.",
            buggy_src
        );

        let conn = mission::open_db(&base.join("missions.db")).expect("open mission db");
        let spec = SingularityMissionSpec {
            mission_id: "sing-live-qwen25-3b-001".into(),
            objective,
            repo_root: repo.clone(),
            worktree_dir: base.join("wt-live-3b"),
            compile_cmd: (
                "g++".into(),
                vec![
                    "-std=c++17".into(),
                    "test_math.cpp".into(),
                    "-o".into(),
                    "test_bin".into(),
                ],
            ),
            test_cmd: ("./test_bin".into(), vec![]),
            immutable_test_files: vec!["test_math.cpp".into()],
            max_attempts: 3,
            use_sandbox: false,
        };
        let mut provider = LoopbackLlmPatchProvider::new(
            "http://127.0.0.1:11434/v1/chat/completions".into(),
            "qwen2.5-coder:3b".into(),
            180,
        )
        .expect("init LoopbackLlmPatchProvider 3b");

        let rep = run_worktree_mission(&conn, &spec, &mut provider, None).expect("run live 3b mission");
        println!(
            "LIVE_SINGULARITY_3B_RESULT: ok={}, state={}, attempts={}, llm_driven={}, modified={:?}\ndiagnostics={:?}\nfinal_output={}",
            rep.ok, rep.mission_state, rep.attempts, rep.llm_driven, rep.modified_files, rep.diagnostics, rep.final_output
        );
        assert!(rep.llm_driven, "Mission must be genuinely LLM-driven");
        assert!(rep.ok, "qwen2.5-coder:3b failed to fix math_ops.hpp within 3 attempts: {}", rep.final_output);
        assert_eq!(rep.mission_state, "completed");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn v18_3_nanolize_frozen_acceptance_contract_detects_tampering() {
        let base = temp_dir("nanolize-freeze");
        let f = base.join("acceptance.rs");
        std::fs::write(&f, "assert_eq!(2 + 2, 4);").unwrap();
        let contract = FrozenAcceptanceContract::freeze(&[f.clone()]).unwrap();
        assert!(contract.verify_unchanged().is_ok());
        std::fs::write(&f, "assert_eq!(2 + 2, 5);").unwrap();
        assert!(contract.verify_unchanged().is_err());
        let _ = std::fs::remove_dir_all(&base);
    }
}

// ============================================================================
// V18.3 Phase 7 — Nanolize-Adapted Frozen Acceptance Contract
// Upstream reference: https://github.com/NVlabs/nanolize (Apache-2.0,
//   commit 7971439b, nanolize/verification.py, nanolize/job_tools/freeze.py)
// Freezes acceptance tests & security policies by SHA-256 before optimization.
// ============================================================================

#[derive(Clone, Debug)]
pub struct FrozenAcceptanceContract {
    pub hashes: Vec<(PathBuf, String)>,
}

impl FrozenAcceptanceContract {
    pub fn freeze(paths: &[PathBuf]) -> Result<Self, String> {
        use sha2::{Digest, Sha256};
        let mut hashes = Vec::with_capacity(paths.len());
        for p in paths {
            let bytes = std::fs::read(p)
                .map_err(|e| format!("Failed to freeze {}: {e}", p.display()))?;
            let digest = format!("{:x}", Sha256::digest(&bytes));
            hashes.push((p.clone(), digest));
        }
        Ok(Self { hashes })
    }

    pub fn verify_unchanged(&self) -> Result<(), String> {
        use sha2::{Digest, Sha256};
        for (p, expected) in &self.hashes {
            let bytes = std::fs::read(p)
                .map_err(|e| format!("Frozen acceptance file missing {}: {e}", p.display()))?;
            let actual = format!("{:x}", Sha256::digest(&bytes));
            if &actual != expected {
                return Err(format!(
                    "Frozen acceptance file modified: {} (expected {}, got {})",
                    p.display(),
                    expected,
                    actual
                ));
            }
        }
        Ok(())
    }
}
