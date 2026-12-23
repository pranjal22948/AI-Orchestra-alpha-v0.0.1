<!-- SPDX-License-Identifier: Apache-2.0 -->

# AI Orchestra 2.0 — Test Results

All results below were produced on 2026-12-22. Nothing in this file is projected or assumed; items not executed are listed under "Not run".

> **Iteration 3 update:** see **section 8** at the end for the latest results (`113` unit + `7` CLI integration = `120 passed`, release build clean, `shield lint` clean).
>
> **Iteration 2 update:** sections 1–6 record Iteration 1 (commit `c330702`). The current tree was re-verified in Iteration 2 — see **section 7** at the end for the latest results (`111 passed`, fmt/clippy clean, new CLI smokes) and for what was *not* re-run.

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

## 7. Iteration 2 results (enforcement and live integration) — 2026-12-22

Environment: WSL Ubuntu, `rustc`/`cargo 1.89.0`, `CARGO_TARGET_DIR=$HOME/orchestra2-target`, `--locked --offline`; Python 3.14 in WSL for smoke mock servers; Windows Python 3.12 for the OpenCode contract check.

| Check | Command | Actual result |
|---|---|---|
| Formatting | `cargo fmt --check` | exit 0 (formatted on WSL-home copy, copied back) |
| Lint | `cargo clippy --all-targets --locked --offline -- -D warnings` | exit 0, no diagnostics |
| Tests | `cargo test --locked --offline` | **`111 passed; 0 failed; 0 ignored`** in ~5.7 s |
| Debug build | `cargo build --locked --offline` (with `CARGO_INCREMENTAL=0`) | success; one earlier attempt failed with `rustc` SIGBUS in WSL and succeeded after disabling incremental compilation |
| Release build (`rust-core`) | `CARGO_INCREMENTAL=0 cargo build --release --locked --offline` | exit 0, finished in 12.10 s; `orchestra-core version` → `orchestra-core 2.0.0-alpha.1` |
| Desktop tests | `cargo test --locked` (WSL, `desktop/`, cached target dir) | **`8 passed; 0 failed; 0 ignored`** in 0.07 s; desktop sources unchanged since Iteration 1 |
| Python suite | `python -m unittest discover -s tests` (Windows) | `Ran 76 tests in 28.803s` — `OK (skipped=1)` (Linux Bubblewrap only); no Python files changed |
| Desktop clippy/fmt/release build | not re-run in Iteration 2 | desktop sources unchanged; results in sections 4–5 remain from Iteration 1 commit `c330702` |

New tests added in Iteration 2 (all passing):

- `enforce::tests::approval_token_is_single_use_and_bound_to_exact_argv`
- `enforce::tests::expired_tampered_and_policy_changed_tokens_are_rejected`
- `enforce::tests::denied_actions_spawn_no_process_and_interpreter_requires_approval`
- `enforce::tests::wrapper_extensions_relative_paths_and_path_substitution_are_refused`
- `enforce::tests::timeout_bounds_output_and_kills_child`
- `enforce::tests::concurrent_audit_writes_form_one_valid_chain_and_redact_secrets`
- `enforce::tests::malformed_policies_are_rejected_safely`
- `enforce::tests::filesystem_normalization_handles_windows_devices_unc_ads_and_case`
- `shield::tests::*` (hardening additions: oversized/unknown-key/control-char policies, redaction, old-log compatibility)
- `vex::tests::lifecycle_quarantine_delete_expire_and_provenance`
- `vex::tests::malicious_records_tampering_and_secret_redaction`
- `governor::tests::governor_run_executes_only_deterministic_tasks_and_fails_closed_otherwise`
- `governor::tests::governor_run_records_vex_only_with_independent_verifier`
- `adapters::tests::opencode_adapter_lifecycle_uses_documented_routes_and_envelopes`
- `adapters::tests::opencode_adapter_rejects_injection_non_loopback_and_bad_input_before_network`
- `adapters::tests::opencode_adapter_auth_failures_and_errors_never_leak_credentials`
- `mcp::tests::command_validation_requires_absolute_existing_path_without_control_chars`
- `mcp::tests::protocol_handshake_tool_listing_calls_and_notifications` (Python mock stdio server)
- `mcp::tests::unresponsive_mcp_server_times_out_and_is_killed` (Python mock stdio server)

### CLI smoke tests (debug binary, `/tmp` scratch dirs, WSL)

| Scenario | Actual observed result |
|---|---|
| `shield exec -- rm -rf <tmp>/canary` | JSON `{"executed": false, "status": "denied", "spawned": false}`, exit 2, canary file still present |
| `shield exec -- python3 -c "print(1)"` (no token) | `status: approval_required`, `spawned: false` |
| `shield approve --actor smoke-approver --ttl-secs 60 -- rustc --version` then `shield exec --approval TOKEN --actor smoke -- rustc --version` | `status: success`, `authorization: approval`, `approved_by: smoke-approver`, stdout first line `rustc 1.100.1 ...` (WSL rustup shim; first run printed rustup 1.29.4) |
| replay same token | `status: approval_invalid`, `spawned: false`, `reason: approval token rejected: token-already-used` |
| `shield exec -- sh -c "echo hi"` (no token, even though `sh` is allowed by default policy) | `status: approval_required`, `spawned: false` |
| `shield audit-verify <audit>` | `valid: true`, `entries: 7`; `grep` for the raw approval token in the audit file found nothing |
| `adapters opencode create|prompt|interrupt|get|delete` against a loopback Python mock on `127.0.0.1:4111` | `session.create True ses_mock0001 {'id': 'mock', 'providerID': 'local'}`, `session.prompt queued`, `session.interrupt True`, `session.get smoke`, `session.delete 204` |
| `adapters opencode get --session '../etc'` / `--url http://example.com:4111` | rejected before network: invalid session id / `refusing non-loopback HTTP destination: example.com` |
| Real `opencode serve` 2.6.6 on Windows loopback 127.0.0.1:4099 (contract check with Python urllib, not the Rust binary) | `GET /api/info` 200; `POST /api/session` 200 with `data.id` starting `ses_`; `GET /api/session/{id}` 200 title matched; `GET .../message` 200 list; `DELETE` 204; wrong password 401; no password 401. Server stopped afterwards |
| `mcp probe --command <abs python3> --arg mock_mcp_smoke.py` | `protocol_version 2025-06-18`, `tool_count 1`, tool `echo`; `verified_end_to_end: false` |
| `mcp call ... --tool echo --args '{"text":"mcp smoke ok"}'` | `is_error: False`, content text `mcp smoke ok` |
| `mcp probe --command python3` (bare name) | rejected: `MCP server command must be an explicit absolute path (bare names are not resolved through PATH)` |
| `governor-run "Compute 42 * 13" --scenario legion-32 --profile balanced --vex <db> --verifier smoke-verifier` | `status completed`, `executed True`, `answer 546`, `verification.verified True`, `vex_record.recorded True`, `simulated_hardware True` |
| `vex list <db>` after above | `count 1`, outcome `verified_success`, verifier `smoke-verifier` |
| `governor-run "Fix the rust borrow checker error in controller.rs" --scenario legion-32` | exit 2, `status refused_runtime_unavailable`, `executed False`, reason: model-backed execution not wired; refuses to launch inference |
| `vex quarantine <db> 1 --reason smoke` → `vex delete <db> 1` → `vex verify <db>` | `quarantined`/`reusable False`; `deleted 1`, `rehashed 0`; `chain valid True`, `entries 0` |

### Not run / caveats in Iteration 2

- `adapters opencode` Rust binary was not exercised against the real OpenCode server: WSL cannot reach the Windows loopback listener and no native Windows Rust toolchain is available (BLOCKERS B-1, B-14). Real-server contract verified with Python only.
- No real prompt/completion was sent to OpenCode (avoids model quota/paid usage); `opencode_prompt` is verified only against the loopback stub and the real server's route/schema via OpenAPI.
- Colab MCP live handshake not run (`uvx` missing, BLOCKERS B-15); only protocol tests with a Python mock server.
- Desktop `cargo clippy`/`fmt --check`/release build were not re-run in Iteration 2 (desktop sources unchanged since Iteration 1); `cargo-audit` was not re-run (offline). See section 6 and BLOCKERS B-13.


## 8. Iteration 3 results (Shield lint, CLI integration tests, opt-in Governor OpenCode path) — 2026-12-23

Environment: WSL Ubuntu, `rustc 1.100.1 (20ddd0171 2026-11-25)`, `cargo 1.100.1 (3acc79c0c 2026-11-05)`, `CARGO_TARGET_DIR=$HOME/orch20-target`, `--offline --locked`.

| Check | Command | Actual result |
|---|---|---|
| Release build (`rust-core`) | `cargo build --release --offline --locked` | exit 0 (`8.75s`) |
| Default policy lint | `orchestra-core shield lint config/shield-policy.example.json` | `valid: true`, `error_count: 0`, `warning_count: 0`, `rule_count: 35` |
| Unit tests (`rust-core`) | `cargo test --offline --locked -- --test-threads=4` | **`113 passed; 0 failed; 0 ignored`** (`5.53s`) |
| CLI integration tests | `cargo test --offline --locked --test cli_2_0` | **`7 passed; 0 failed; 0 ignored`** (`1.43s`) |

New tests added in Iteration 3 (all passing):

- `shield::tests::lint_detects_shadowed_allow_unreachable_and_catchall_hazards`
- `shield::tests::example_policy_file_matches_builtin_default`
- `cli_2_0::shield_default_policy_lints_clean_and_catches_hazards`
- `cli_2_0::shield_audit_chain_verifies_and_detects_tampering`
- `cli_2_0::shield_approve_and_exec_is_single_use`
- `cli_2_0::vex_rejects_self_verifier_and_verifies_independent_record`
- `cli_2_0::governor_run_executes_deterministic_and_fails_closed_for_llm_task`
- `cli_2_0::adapters_opencode_prompt_wait_completes_and_times_out_honestly`
- `cli_2_0::governor_run_opt_in_opencode_enforces_shield_and_does_not_fake_verification`

Not run in Iteration 3: live OpenCode/Ollama LLM inference (loopback mock only), desktop clippy/fmt/build/tests, Python test suite, `cargo-audit`, GitHub Actions, native Windows Rust build.


## 9. Iteration 4 results (Functional Desktop 2.0 & Async Execution) — 2026-12-23

Environment: WSL Ubuntu, `rustc 1.100.1`, `cargo 1.100.1`, `CARGO_TARGET_DIR=$HOME/orchestra2-desktop-target`, `--offline --locked` (reused cached crates; zero downloads).

| Check | Command | Actual result |
|---|---|---|
| Desktop clippy | `cargo clippy --all-targets --offline --locked -- -D warnings` | exit 0 (`3.29s`) |
| Desktop unit tests | `cargo test --offline --locked -- --test-threads=2` | **`11 passed; 0 failed; 0 ignored`** (`0.07s`) |
| Desktop release build | `cargo build --release --offline --locked` | exit 0 (`1m 15s`) |
| Windows OpenCode probe | `opencode.cmd --version` + port check | `opencode v2.6.6`; ports `4096, 4099, 11434, 8080, 8765` closed |
| Windows `uvx.exe` check | `Test-Path %USERPROFILE%\AppData\Roaming\Python\Python312\Scripts\uvx.exe` | `True` |

New desktop unit tests added in Iteration 4 (all passing):

- `tests::material3_dark_and_light_palettes_have_distinct_hierarchy`
- `tests::vram_display_does_not_mislabel_non_nvidia_gpu_as_cpu_only`
- `tests::governor_args_and_result_parser_are_honest`
- `tests::async_runner_handles_missing_binary_and_bounded_output`

Not run in Iteration 4: interactive GUI click-through/screenshots, live LLM inference (no local server running), native Windows Rust build/package, `cargo-audit`, GitHub Actions.
