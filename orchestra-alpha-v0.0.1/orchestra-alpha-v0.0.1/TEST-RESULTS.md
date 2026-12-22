<!-- SPDX-License-Identifier: Apache-2.0 -->

# AI Orchestra 2.0 — Test Results

All results below were produced on 2026-12-22. Nothing in this file is projected or assumed; items not executed are listed under "Not run".

## 1. Environment

- Rust: WSL Ubuntu, `rustc 1.89.0 (29483883e 2025-08-04)`, `cargo 1.89.0 (c24e10642 2025-12-17)`.
- Python: Windows Python 3.12 (`python -m unittest discover -s tests`).
- Core tests use `CARGO_TARGET_DIR=$HOME/orchestra2-target` and `--locked --offline` with the cached registry.
- Desktop tests use `CARGO_TARGET_DIR=$HOME/orchestra2-desktop-target` and `--locked`; the GUI dependency crates were fetched from crates.io on first run because the offline cache only contained core dependencies.

## 2. Rust core (`rust-core`, version `2.0.0-alpha.1`)

| Check | Command (from `rust-core/`) | Actual result |
|---|---|---|
| Baseline tests (before new modules) | `cargo test --locked --offline` | `76 passed; 0 failed; 0 ignored` |
| Current tests | `cargo test --locked --offline` | **`93 passed; 0 failed; 0 ignored` in 0.47–0.48 s** |
| Formatting | `cargo fmt --check` | exit 0 (formatted on a writable WSL copy and copied back) |
| Lint | `cargo clippy --all-targets --locked --offline -- -D warnings` | exit 0; finished with no lint diagnostics |
| Debug build | `cargo build --locked --offline` | success; binary reports `orchestra-core 2.0.0-alpha.1` |
| Release build | `cargo build --release --locked --offline` | see section 5 |

New unit tests added this iteration (all passing):

- `shield::tests::default_policy_allows_workspace_and_asks_outside`
- `shield::tests::ordered_deny_rules_block_secrets_and_traversal`
- `shield::tests::shell_and_network_rules_are_conservative`
- `shield::tests::custom_policy_round_trips_and_validates`
- `shield::tests::audit_log_is_hash_chained_and_detects_tampering`
- `vex::tests::verified_success_requires_independent_evidence`
- `vex::tests::recommend_reuses_only_verified_similar_experience`
- `vex::tests::hash_chain_detects_database_tampering`
- `governor::tests::deterministic_task_uses_zero_llm_path_without_model`
- `governor::tests::gpu_and_cpu_profiles_select_matching_shared_model_mode`
- `governor::tests::profiles_scale_effort_within_ram_slot_ceiling`
- `governor::tests::low_disk_and_thermal_pressure_fail_closed`
- `adapters::tests::version_and_auth_helpers_are_deterministic`
- `adapters::tests::colab_mcp_config_detects_both_documented_layouts` (actual name: `colab_mcp_config_detection_accepts_both_documented_layouts`)
- `adapters::tests::opencode_probe_reports_auth_required_and_authenticated_info`
- `adapters::tests::local_inference_probes_parse_documented_model_lists`
- `adapters::tests::status_without_probe_makes_no_network_calls_and_stays_unverified`

## 3. CLI smoke tests (debug binary from WSL build)

| Command | Observed output summary |
|---|---|
| `orchestra-core version` | `orchestra-core 2.0.0-alpha.1` |
| `governor-plan "Fix the rust borrow checker error in controller.rs" --scenario legion-32 --reasoning-supported --loaded-model local/qwen3-8b` | `status: admitted`, `block_reasons: []`, `mode: local_gpu_shared_model`, `model_required: true`, `loaded_model: local/qwen3-8b`, `concurrency: 1`, `output_budget_tokens: 512`, `reasoning_budget_tokens: 256`, `require_independent_verification: true`, `measured: false`, routing nodes: 5 |
| `governor-plan "Compute 42 * 13" --scenario cpu-16` | `status: admitted`, `mode: deterministic_zero_llm`, `model_required: false`, cascade `deterministic_answer: "546"` |
| `shield evaluate fs.read workspace/src/main.rs` | `effect: allow`, `rule_id: allow-workspace-read`, resource unchanged |
| `shield evaluate fs.read "workspace/../.ssh/id_rsa"` | `effect: deny`, `rule_id: deny-ssh-keys`, normalized resource `.ssh/id_rsa` |
| `shield evaluate shell.exec "cargo test --locked" --actor smoke --audit <tmp>/audit.jsonl` then `shield evaluate shell.exec "rm -rf /" ...` then `shield audit-verify <tmp>/audit.jsonl` | `entries: 2`, `valid: true`, non-null `last_hash` |
| `vex add <tmp>/vex.sqlite --task "Add bearer auth and rate limiting to the loopback HTTP server" --model local/qwen3-8b --outcome verified_success --verifier cargo-test --evidence "93 rust tests passed" --tokens 900` | exit 0; row inserted |
| `vex add ... --outcome verified_success --verifier self --evidence "model says ok"` | rejected: `verifier 'self' is a self-claim; verified_success requires independent verification` |
| `vex recommend <tmp>/vex.sqlite "Add rate limiting and bearer auth to the loopback HTTP server"` | `reuse_recommended: true`, one match, `exact_task_match: false`, `similarity: 1.0`, `verified_only: true` |
| `vex stats <tmp>/vex.sqlite` | `total: 1`, `verified_success: 1`, `failed: 0`, `unverified: 0`, `verified_success_rate: 1.0`, chain valid `true` |
| `vex verify <tmp>/vex.sqlite` | `entries: 1`, `valid: true` |
| `adapters status --root <project> --no-probe` (WSL) | `probe_enabled: false`, `endpoints: {probed: false}`, `detected_tools: ["opencode"]`, `reachable_local_endpoints: []`, `verified_end_to_end: false` |
| `adapters status` (probe, WSL) | OpenCode `/api/info` at 127.0.0.1:4099 unreachable (no server running during smoke), Ollama `/api/tags` and `127.0.0.1:8080/v1/models` unreachable; summary lists `opencode` as detected tool only |
| `constrain-plan --profile rtx5080-constrained --topology dense --layers 64 --per-layer 180 --base 7600 --kv 1024` (WSL) | Returned a plan with `admitted: false` because the live WSL host reported `disk_free_gib: 1.73` (fail-closed storage guard); constraint reported `target_profile.profile_id: a100-40g-constrained-to-rtx5080`, `simulated_constraint: true` |

Note: the OpenCode probe was exercised against a mocked 401 and mocked 200 `/api/info` response inside `adapters::tests`; smoke against a real OpenCode server was not repeated this iteration (no server left running).

## 4. Python suite and desktop crate

| Check | Command | Actual result |
|---|---|---|
| Python tests | `python -m unittest discover -s tests` (project root) | `Ran 76 tests in 36.452s` — `OK (skipped=1)` (Linux Bubblewrap test skipped on Windows) |
| Desktop tests | `cargo test --locked` (WSL, `desktop/`) | **`8 passed; 0 failed; 0 ignored` in 0.22 s** (compiled in 1m 33s including first-time dependency download) |
| Desktop formatting | `cargo fmt --check` (WSL, `desktop/`) | exit 0 |
| Desktop lint | `cargo clippy --all-targets --locked -- -D warnings` (WSL, `desktop/`) | exit 0 (finished in 21.63 s) |
| Desktop release build | `cargo build --release --locked` | see section 5 |

New desktop test: `core_path_finds_binary_target_and_error_helpers_are_bounded`; existing desktop tests all still pass.

## 5. Release builds

| Crate | Command (WSL) | Actual result |
|---|---|---|
| `rust-core` | `cargo build --release --locked --offline` | exit 0, finished in 1m 11s; release binary reports `orchestra-core 2.0.0-alpha.1` |
| `desktop` | `cargo build --release --locked` (online fetch of GUI crates) | exit 0, finished in 1m 09s; produced `ai-orchestra-desktop` (9,747,728 bytes) |

Builds were executed from the `/mnt/d` checkout with `CARGO_TARGET_DIR` pointing at WSL home directories, so build outputs were not written into the Git working tree.

## 6. Not run / blocked in this environment

- GitHub Actions run of the updated `.github/workflows/rust-ci.yml` (including the new 2.0 smoke step) — not yet executed.
- Native Windows `cargo` build/tests — `cargo`/`rustc` are not available on the Windows PATH.
- `cargo-audit` — not available in the offline WSL registry; no dependency versions were changed in this iteration.
- Real AI inference through Ollama/llama.cpp/OpenCode — no engine or server running; no inference request was made.
- NVIDIA NOCA, NVIDIA OpenShell, Colab MCP installation and end-to-end tasks — not installed/performed.
- Interactive GUI launch, rendering and click-through — not performed; desktop tests are unit tests only.
- Physical RTX 5080 / Apple Silicon / macOS notarization — hardware unavailable.
- `validate_release.py --rust`, `benchmark_compare.py` and other historical validation runners were not re-run against this changed tree.
