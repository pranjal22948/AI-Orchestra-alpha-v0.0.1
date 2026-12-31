// SPDX-License-Identifier: Apache-2.0
//! Gate 2 Challenger Shard 2 regression suite:
//! - GGUF malformed/oversized boundary rejections & valid header fields
//! - AIE 6-profile, MoE & speculative bounds + invalid input rejections
//! - Workflow DAG cycles, 5-node branching, deadline timeout, approval gating & cooperative SIGTERM
//! - Governor deterministic execution & non-loopback Ollama URL rejections
//! - Relay handoff hidden reasoning & credential stripping

use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_orchestra-core")
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("{prefix}-{}-{nanos}-{seq}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run_cli(args: &[&str]) -> Output {
    Command::new(bin())
        .args(args)
        .output()
        .expect("spawn orchestra-core")
}

fn run_cli_stdin(args: &[&str], stdin_bytes: &[u8]) -> Output {
    let mut child = Command::new(bin())
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn orchestra-core with stdin");
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(stdin_bytes).expect("write stdin");
    }
    child.wait_with_output().expect("wait orchestra-core")
}

fn parse_stdout_json(out: &Output) -> Value {
    let stdout = String::from_utf8_lossy(&out.stdout);
    serde_json::from_str(&stdout).unwrap_or_else(|e| {
        panic!(
            "invalid JSON stdout ({e}):\nstdout={stdout}\nstderr={}",
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

fn push_gguf_str(buf: &mut Vec<u8>, s: &str) {
    let b = s.as_bytes();
    buf.extend_from_slice(&(b.len() as u64).to_le_bytes());
    buf.extend_from_slice(b);
}

#[test]
fn gguf_rejects_malformed_oversized_and_deeply_nested_headers_boundedly() {
    let tmp = TempDir::new("orch-chal-gguf");

    let write_case = |name: &str, bytes: Vec<u8>| -> PathBuf {
        let p = tmp.path().join(name);
        std::fs::write(&p, bytes).expect("write gguf fixture");
        p
    };

    // 1. Bad magic
    let mut bad_magic = Vec::from(*b"BAD!");
    bad_magic.extend_from_slice(&3u32.to_le_bytes());
    bad_magic.extend_from_slice(&0u64.to_le_bytes());
    bad_magic.extend_from_slice(&0u64.to_le_bytes());
    let p_bad_magic = write_case("bad_magic.gguf", bad_magic);

    // 2. Unsupported version 99
    let mut bad_ver = Vec::from(*b"GGUF");
    bad_ver.extend_from_slice(&99u32.to_le_bytes());
    bad_ver.extend_from_slice(&0u64.to_le_bytes());
    bad_ver.extend_from_slice(&0u64.to_le_bytes());
    let p_bad_ver = write_case("bad_ver.gguf", bad_ver);

    // 3. Huge kv_count = u64::MAX
    let mut huge_kv = Vec::from(*b"GGUF");
    huge_kv.extend_from_slice(&3u32.to_le_bytes());
    huge_kv.extend_from_slice(&0u64.to_le_bytes());
    huge_kv.extend_from_slice(&u64::MAX.to_le_bytes());
    let p_huge_kv = write_case("huge_kv.gguf", huge_kv);

    // 4. Huge tensor_count = u64::MAX
    let mut huge_ten = Vec::from(*b"GGUF");
    huge_ten.extend_from_slice(&3u32.to_le_bytes());
    huge_ten.extend_from_slice(&u64::MAX.to_le_bytes());
    huge_ten.extend_from_slice(&0u64.to_le_bytes());
    let p_huge_ten = write_case("huge_ten.gguf", huge_ten);

    // 5. Truncated string
    let mut trunc_str = Vec::from(*b"GGUF");
    trunc_str.extend_from_slice(&3u32.to_le_bytes());
    trunc_str.extend_from_slice(&0u64.to_le_bytes());
    trunc_str.extend_from_slice(&1u64.to_le_bytes());
    trunc_str.extend_from_slice(&100u64.to_le_bytes());
    trunc_str.extend_from_slice(b"abcd");
    let p_trunc_str = write_case("trunc_str.gguf", trunc_str);

    // 6. Truncated array
    let mut trunc_arr = Vec::from(*b"GGUF");
    trunc_arr.extend_from_slice(&3u32.to_le_bytes());
    trunc_arr.extend_from_slice(&0u64.to_le_bytes());
    trunc_arr.extend_from_slice(&1u64.to_le_bytes());
    push_gguf_str(&mut trunc_arr, "tok.arr");
    trunc_arr.extend_from_slice(&9u32.to_le_bytes()); // vtype = array
    trunc_arr.extend_from_slice(&4u32.to_le_bytes()); // elem_type = u32
    trunc_arr.extend_from_slice(&500u64.to_le_bytes()); // count = 500
    let p_trunc_arr = write_case("trunc_arr.gguf", trunc_arr);

    // 7. Deeply nested array (> 8)
    let mut deep_arr = Vec::from(*b"GGUF");
    deep_arr.extend_from_slice(&3u32.to_le_bytes());
    deep_arr.extend_from_slice(&0u64.to_le_bytes());
    deep_arr.extend_from_slice(&1u64.to_le_bytes());
    push_gguf_str(&mut deep_arr, "deep.arr");
    deep_arr.extend_from_slice(&9u32.to_le_bytes()); // vtype = array
    for _ in 0..9 {
        deep_arr.extend_from_slice(&9u32.to_le_bytes()); // elem_type = array
        deep_arr.extend_from_slice(&1u64.to_le_bytes()); // count = 1
    }
    deep_arr.extend_from_slice(&4u32.to_le_bytes());
    deep_arr.extend_from_slice(&0u64.to_le_bytes());
    let p_deep_arr = write_case("deep_arr.gguf", deep_arr);

    let cases: [(&Path, &str); 7] = [
        (&p_bad_magic, "invalid GGUF magic header"),
        (&p_bad_ver, "unsupported GGUF version 99"),
        (&p_huge_kv, "exceeds safety limit"),
        (&p_huge_ten, "exceeds safety limit"),
        (&p_trunc_str, "truncated GGUF header"),
        (&p_trunc_arr, "truncated GGUF header"),
        (&p_deep_arr, "nesting depth"),
    ];

    for (path, expected_err) in cases {
        let t0 = Instant::now();
        let out = run_cli(&["aie-gguf", path.to_str().unwrap()]);
        let elapsed = t0.elapsed();
        assert!(
            !out.status.success(),
            "malformed GGUF {:?} must fail",
            path.file_name()
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains(expected_err),
            "expected stderr containing '{expected_err}', got: {stderr}"
        );
        assert!(
            elapsed < Duration::from_secs(2),
            "GGUF rejection took too long: {elapsed:?}"
        );
    }

    // Valid crafted GGUF v3 returning head_dim and file_type
    let mut valid = Vec::from(*b"GGUF");
    valid.extend_from_slice(&3u32.to_le_bytes());
    valid.extend_from_slice(&0u64.to_le_bytes()); // tensor_count = 0
    valid.extend_from_slice(&3u64.to_le_bytes()); // kv_count = 3
    push_gguf_str(&mut valid, "general.architecture");
    valid.extend_from_slice(&8u32.to_le_bytes()); // string
    push_gguf_str(&mut valid, "qwen2");
    push_gguf_str(&mut valid, "general.file_type");
    valid.extend_from_slice(&4u32.to_le_bytes()); // u32
    valid.extend_from_slice(&15u32.to_le_bytes()); // Q4_K_M
    push_gguf_str(&mut valid, "qwen2.attention.head_length");
    valid.extend_from_slice(&4u32.to_le_bytes()); // u32
    valid.extend_from_slice(&64u32.to_le_bytes());
    let p_valid = write_case("valid.gguf", valid);

    let ok = run_cli(&["aie-gguf", p_valid.to_str().unwrap()]);
    assert!(
        ok.status.success(),
        "valid GGUF failed: {}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let v = parse_stdout_json(&ok);
    assert_eq!(v["version"], 3);
    assert_eq!(v["architecture"], "qwen2");
    assert_eq!(v["head_dim"], 64);
    assert_eq!(v["file_type"], "Q4_K_M");
    assert_eq!(v["file_type_id"], 15);
}

#[test]
fn aie_plan_covers_all_six_profiles_moe_speculative_and_rejects_invalid_inputs() {
    let targets = [
        "intel-iris-xe-16g",
        "rtx-5080-laptop-32g",
        "rtx-5080-laptop-64g",
        "rtx-5080-laptop-96g",
        "rtx-spark-64g",
        "rtx-spark-128g",
    ];
    for target in targets {
        let out = run_cli(&[
            "aie-plan",
            "--target",
            target,
            "--params-b",
            "7",
            "--quant",
            "q4_k_m",
            "--context",
            "8192",
            "--layers",
            "32",
        ]);
        assert!(
            out.status.success(),
            "target {target} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let v = parse_stdout_json(&out);
        assert_eq!(v["simulated"], true, "target {target} must be simulated");
        assert_eq!(v["measured"], false, "target {target} must not be measured");
    }

    // MoE + Speculative on RTX 5080 Laptop 64G
    let moe_out = run_cli(&[
        "aie-plan",
        "--target",
        "rtx-5080-laptop-64g",
        "--params-b",
        "47",
        "--quant",
        "q4_k_m",
        "--context",
        "8192",
        "--layers",
        "32",
        "--experts",
        "8",
        "--active-experts",
        "2",
        "--speculative-draft-b",
        "0.5",
    ]);
    assert!(
        moe_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&moe_out.stderr)
    );
    let mv = parse_stdout_json(&moe_out);
    assert_eq!(mv["simulated"], true);
    assert_eq!(mv["measured"], false);
    assert_eq!(mv["expert_sim"]["simulated"], true);
    assert_eq!(mv["expert_sim"]["measured"], false);
    assert_eq!(mv["expert_sim"]["routing_preserved"], true);
    assert_eq!(mv["expert_sim"]["total_experts_per_layer"], 8);
    assert_eq!(mv["expert_sim"]["active_experts_per_token"], 2);
    assert_eq!(mv["speculative_estimate"]["simulated"], true);
    assert_eq!(mv["speculative_estimate"]["measured"], false);

    // Dense speculative enabled
    let spec_out = run_cli(&[
        "aie-plan",
        "--target",
        "rtx-5080-laptop-64g",
        "--params-b",
        "14",
        "--speculative-draft-b",
        "0.5",
    ]);
    assert!(spec_out.status.success());
    let sv = parse_stdout_json(&spec_out);
    assert_eq!(sv["speculative_enabled"], true);
    assert_eq!(sv["simulated"], true);
    assert_eq!(sv["measured"], false);

    // Invalid inputs must be rejected cleanly
    let invalid_cases: [&[&str]; 5] = [
        &[
            "aie-plan",
            "--target",
            "rtx-5080-laptop-64g",
            "--params-b",
            "0",
        ],
        &[
            "aie-plan",
            "--target",
            "rtx-5080-laptop-64g",
            "--params-b",
            "14",
            "--experts",
            "4",
            "--active-experts",
            "10",
        ],
        &[
            "aie-plan",
            "--target",
            "rtx-5080-laptop-64g",
            "--params-b",
            "7",
            "--speculative-draft-b",
            "99",
        ],
        &[
            "aie-plan",
            "--target",
            "unknown-target-999g",
            "--params-b",
            "7",
        ],
        &[
            "aie-plan",
            "--target",
            "rtx-5080-laptop-64g",
            "--params-b",
            "NaN",
        ],
    ];
    for args in invalid_cases {
        let bad = run_cli(args);
        assert!(
            !bad.status.success(),
            "invalid aie-plan args {:?} must fail",
            args
        );
    }
}

#[test]
fn workflow_run_rejects_cycles_runs_branching_dag_enforces_deadline_and_approvals() {
    // 1. Cyclic DAG must fail with exit code 2
    let cyclic = serde_json::json!({
        "schema": "orchestra-workflow/2.1",
        "id": "chal-cycle",
        "name": "Cycle",
        "nodes": [
            {"id": "a", "label": "A", "node_type": "manual_trigger", "category": "trigger", "input_port": null, "output_port": "text"},
            {"id": "b", "label": "B", "node_type": "transform_upper", "category": "logic", "input_port": "text", "output_port": "text"},
            {"id": "c", "label": "C", "node_type": "transform_upper", "category": "logic", "input_port": "text", "output_port": "text"}
        ],
        "edges": [
            {"id": "e1", "from_node": "a", "to_node": "b"},
            {"id": "e2", "from_node": "b", "to_node": "c"},
            {"id": "e3", "from_node": "c", "to_node": "b"}
        ]
    });
    let cyc_out = run_cli_stdin(&["workflow-run", "-"], cyclic.to_string().as_bytes());
    assert_eq!(cyc_out.status.code(), Some(2));
    let cv = parse_stdout_json(&cyc_out);
    assert_eq!(cv["valid"], false);
    assert_eq!(cv["ok"], false);

    // 2. Valid 5-node branching DAG
    let branch5 = serde_json::json!({
        "schema": "orchestra-workflow/2.1",
        "id": "chal-branch-5",
        "name": "5-Node Branching DAG",
        "permissions_granted": true,
        "nodes": [
            {"id": "n1", "label": "Start", "node_type": "manual_trigger", "category": "trigger", "input_port": null, "output_port": "text", "config": {"payload": "Orchestra"}},
            {"id": "n2", "label": "Upper", "node_type": "transform_upper", "category": "logic", "input_port": "text", "output_port": "text"},
            {"id": "n3", "label": "Chars", "node_type": "transform_count_chars", "category": "logic", "input_port": "text", "output_port": "number"},
            {"id": "n4", "label": "Gt5", "node_type": "number_gt", "category": "logic", "input_port": "number", "output_port": "bool", "config": {"threshold": "5"}},
            {"id": "n5", "label": "Save", "node_type": "save_result", "category": "output", "input_port": "any", "output_port": null}
        ],
        "edges": [
            {"id": "e1", "from_node": "n1", "to_node": "n2"},
            {"id": "e2", "from_node": "n1", "to_node": "n3"},
            {"id": "e3", "from_node": "n3", "to_node": "n4"},
            {"id": "e4", "from_node": "n2", "to_node": "n5"},
            {"id": "e5", "from_node": "n4", "to_node": "n5"}
        ]
    });
    let b_out = run_cli_stdin(&["workflow-run", "-"], branch5.to_string().as_bytes());
    assert!(
        b_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&b_out.stderr)
    );
    let bv = parse_stdout_json(&b_out);
    assert_eq!(bv["valid"], true);
    assert_eq!(bv["ok"], true);
    assert_eq!(bv["records"].as_array().unwrap().len(), 5);
    assert_eq!(bv["records"][4]["output_preview"], "ORCHESTRA | true");

    // 3. --deadline-ms 1 timeout handling on delayed workflow
    let delayed = serde_json::json!({
        "schema": "orchestra-workflow/2.1",
        "id": "chal-delay",
        "name": "Delayed",
        "nodes": [
            {"id": "n1", "label": "Start", "node_type": "manual_trigger", "category": "trigger", "input_port": null, "output_port": "text"},
            {"id": "n2", "label": "Wait", "node_type": "delay_noop", "category": "logic", "input_port": "text", "output_port": "text", "config": {"sleep_ms": "500"}},
            {"id": "n3", "label": "Save", "node_type": "save_result", "category": "output", "input_port": "any", "output_port": null}
        ],
        "edges": [
            {"id": "e1", "from_node": "n1", "to_node": "n2"},
            {"id": "e2", "from_node": "n2", "to_node": "n3"}
        ]
    });
    let dl_out = run_cli_stdin(
        &["workflow-run", "-", "--deadline-ms", "1"],
        delayed.to_string().as_bytes(),
    );
    assert_eq!(dl_out.status.code(), Some(2));
    let dv = parse_stdout_json(&dl_out);
    assert_eq!(dv["ok"], false);
    assert_eq!(dv["timed_out"], true);

    // 4. Approval node without/with --approval-token (even if permissions_granted=true in JSON)
    let approval = serde_json::json!({
        "schema": "orchestra-workflow/2.1",
        "id": "chal-approval",
        "name": "Approval Gate",
        "permissions_granted": true,
        "nodes": [
            {"id": "n1", "label": "Start", "node_type": "manual_trigger", "category": "trigger", "input_port": null, "output_port": "text", "config": {"payload": "hi"}},
            {"id": "n2", "label": "Gate", "node_type": "shield_gate", "category": "security", "input_port": "any", "output_port": "any", "requires_approval": true},
            {"id": "n3", "label": "Save", "node_type": "save_result", "category": "output", "input_port": "any", "output_port": null}
        ],
        "edges": [
            {"id": "e1", "from_node": "n1", "to_node": "n2"},
            {"id": "e2", "from_node": "n2", "to_node": "n3"}
        ]
    });
    let no_tok = run_cli_stdin(&["workflow-run", "-"], approval.to_string().as_bytes());
    assert_eq!(no_tok.status.code(), Some(2));
    let ntv = parse_stdout_json(&no_tok);
    assert_eq!(ntv["ok"], false);
    assert_eq!(ntv["records"][1]["state"], "waiting_for_approval");
    assert_eq!(ntv["records"][2]["state"], "skipped");

    let with_tok = run_cli_stdin(
        &[
            "workflow-run",
            "-",
            "--approval-token",
            "orch-human-token-2026",
        ],
        approval.to_string().as_bytes(),
    );
    assert!(with_tok.status.success());
    let wtv = parse_stdout_json(&with_tok);
    assert_eq!(wtv["ok"], true);
    assert_eq!(wtv["records"][1]["state"], "completed");
    assert_eq!(wtv["records"][2]["state"], "completed");
}

#[cfg(unix)]
#[test]
fn workflow_run_cooperative_sigterm_cancellation() {
    extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    const SIGTERM: i32 = 15;

    let delayed = serde_json::json!({
        "schema": "orchestra-workflow/2.1",
        "id": "chal-sigterm",
        "name": "Slow",
        "nodes": [
            {"id": "n1", "label": "Start", "node_type": "manual_trigger", "category": "trigger", "input_port": null, "output_port": "text"},
            {"id": "n2", "label": "Wait", "node_type": "delay_noop", "category": "logic", "input_port": "text", "output_port": "text", "config": {"sleep_ms": "2000"}},
            {"id": "n3", "label": "Save", "node_type": "save_result", "category": "output", "input_port": "any", "output_port": null}
        ],
        "edges": [
            {"id": "e1", "from_node": "n1", "to_node": "n2"},
            {"id": "e2", "from_node": "n2", "to_node": "n3"}
        ]
    });

    let t0 = Instant::now();
    let mut child = Command::new(bin())
        .args(["workflow-run", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn workflow-run -");
    {
        let mut stdin = child.stdin.take().unwrap();
        stdin
            .write_all(delayed.to_string().as_bytes())
            .expect("write workflow");
    }
    std::thread::sleep(Duration::from_millis(80));
    let pid = child.id() as i32;
    let rc = unsafe { kill(pid, SIGTERM) };
    assert_eq!(rc, 0, "SIGTERM failed");
    let out = child.wait_with_output().expect("wait cancelled workflow");
    let elapsed = t0.elapsed();
    assert!(
        elapsed < Duration::from_millis(1200),
        "SIGTERM cancellation took too long: {elapsed:?}"
    );
    assert_eq!(out.status.code(), Some(2));
    let v = parse_stdout_json(&out);
    assert_eq!(v["ok"], false);
    assert_eq!(v["cancelled"], true);
    assert_eq!(v["records"][1]["state"], "cancelled");
}

#[test]
fn governor_run_deterministic_and_rejects_non_loopback_ollama_urls() {
    let det = run_cli(&[
        "governor-run",
        "Compute 42 * 13",
        "--scenario",
        "legion-32",
        "--profile",
        "balanced",
    ]);
    assert!(
        det.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&det.stderr)
    );
    let dv = parse_stdout_json(&det);
    assert_eq!(dv["status"], "completed");
    assert_eq!(dv["answer"], "546");
    assert_eq!(dv["plan"]["execution"]["mode"], "deterministic_zero_llm");
    assert_eq!(dv["verification"]["verified"], true);

    for bad_url in [
        "http://192.0.2.1:11434",
        "http://example.com:11434",
        "http://127.0.0.2:11434",
        "http://127.0.0.1@192.0.2.1:11434",
        "http://127.0.0.1.evil.com:11434",
        "https://127.0.0.1:11434",
    ] {
        let rej = run_cli(&[
            "governor-run",
            "Explain Rust ownership",
            "--scenario",
            "legion-32",
            "--local-ollama-url",
            bad_url,
        ]);
        assert!(
            !rej.status.success(),
            "non-loopback/unsafe URL {bad_url} must be rejected"
        );
    }
}

#[test]
fn relay_handoff_strips_hidden_reasoning_and_credentials() {
    let out = run_cli(&[
        "relay-handoff",
        "--objective",
        "Ship <think>secret</think> safely",
        "--state",
        "in_progress sk-test-12345678901234567890",
        "--test-summary",
        "api_key=my_secret_value ghp_abcdef12345678901234567890",
    ]);
    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v = parse_stdout_json(&out);
    assert_eq!(v["includes_hidden_reasoning"], false);
    assert_eq!(v["includes_credentials"], false);
    assert_eq!(v["secrets_redacted"], true);
    assert_eq!(v["objective"], "Ship [HIDDEN_REASONING_OMITTED] safely");
    let raw = String::from_utf8_lossy(&out.stdout);
    for leaked in [
        "<think>",
        "</think>",
        "sk-test-12345678901234567890",
        "ghp_abcdef12345678901234567890",
        "my_secret_value",
    ] {
        assert!(
            !raw.contains(leaked),
            "relay output leaked forbidden substring '{leaked}': {raw}"
        );
    }
}
