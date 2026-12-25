# AI Orchestra 2.0 — Authoritative Defect Register

> **Branch:** `orchestra-2.0-stabilization` (branched cleanly from `orchestra-2.0-dev` @ `a8ffa53`; original branch untouched)
> **Evidence tags:** `NOT_INSPECTED`, `SOURCE_CONFIRMED`, `REPRODUCED`, `PATCHED`, `UNIT_TEST_VERIFIED`, `INTEGRATION_TEST_VERIFIED`, `LIVE_HARDWARE_VERIFIED`, `BLOCKED`, `UNSUPPORTED`, `DEFERRED`.

## Phase 3 & 3B — Critical Security & Authorisation (`SEC-01`..`SEC-08`)
| ID | Status | Root Cause | Files Modified | Regression Test | Commit | Remaining Limitations |
|---|---|---|---|---|---|---|
| `SEC-01` | `UNIT_TEST_VERIFIED` | Unrestricted `a.windows(2)` scanning interpreted positional `model`/`prompt` args as trusted `--url`/`--policy` flags in `ollama-stream`, `governor-run`, `shield approval-*`, `vault`, and `vex` | `rust-core/src/cli_args.rs`, `rust-core/src/vault_cli.rs`, `rust-core/src/vex_cli.rs`, `rust-core/src/main.rs` | `cli_args::tests::*`, `vault_cli::tests::*`, `vex_cli::tests::*` | `81c952e`, `d6fbd19`, `5dd4e94`, `05bb5b3`, `64a4849`, `d160d65` | 38 remaining legacy `windows(2)` sites in `main.rs` classified for incremental cleanup |
| `SEC-02` | `UNIT_TEST_VERIFIED` | String-prefix `starts_with("http://127.0.0.1")` / `starts_with("http://localhost")` allowed `http://localhost.evil.com` and `http://127.0.0.1:11434@evil.com` SSRF + redirects/proxy | `rust-core/src/server.rs`, `desktop-next/src-tauri/src/main.rs` | `sec02_strict_loopback_url_rejects_ssrf_bypasses`, `sec02_and_sec03_tauri_loopback_and_forge_boundaries` | `5c0765f` + Tauri commit | Remote Tailscale inference path remains separate (`BLOCKED` — Tailscale logged out) |
| `SEC-03` | `UNIT_TEST_VERIFIED` | `safe_resolve_scoped_file()` computed `root.join(trimmed).parent().join(seg)` instead of cumulative component walk (missing nested symlinked parent dirs), omitted `is_forbidden_forge_credential_rel_path()` for `forge_git_diff`, and `read_scoped_forge_file()` called unbounded `fs::read()` before truncating | `desktop-next/src-tauri/src/main.rs` | `sec02_and_sec03_tauri_loopback_and_forge_boundaries` (nested symlink dir, `.env`, 200 KiB bounded read to 128 KiB) | Tauri commit | Full POSIX `openat(O_NOFOLLOW)` TOCTOU hardening deferred to Phase 7 |
| `SEC-04` | `UNIT_TEST_VERIFIED` | Wildcard `git diff*`, `cargo test*`, `cargo check*` rules auto-allowed `--no-index`, `--output`, `--ext-diff`, `-c`, `--config`, `--manifest-path`, unbounded `cargo test`, and `;`/`&&` shell chaining | `rust-core/src/shield.rs`, `config/shield-policy.example.json` | `shell_and_network_rules_are_conservative` + `example_policy_file_matches_builtin_default` | `458a0bd` | Locked `cargo test --locked` still executes local `build.rs` inside trusted workspace |
| `SEC-05` | `PATCHED` (CONTAINED) | `resolve_shield_approval()` allowed WebView JS to call `decision="approve"` with hardcoded `--approver operator` | `desktop-next/src-tauri/src/main.rs` | Compile-verified (`16/16` Tauri unit tests PASS) | Tauri commit | **Contained, not permanently fixed:** WebView `"approve"` fails closed unless out-of-band `ORCHESTRA_OPERATOR_APPROVAL_SECRET` matches; native OS dialog (`tauri-plugin-dialog`) deferred |
| `SEC-06` | `UNIT_TEST_VERIFIED` | Emergency Stop revoked JSON approvals in `shield.rs` without a SQLite revocation primitive in `enforce.rs` | `rust-core/src/enforce.rs` | `sec06_revoke_all_approvals_invalidates_sqlite_tokens` + `scoped_approval_revocation_emergency_stop_and_persisted_audit_chain` | `904bd1b` + test commit | Full JSON+SQLite store consolidation deferred with migration tests |
| `SEC-07` | `UNIT_TEST_VERIFIED` | `generate_random_hex` / `random_hex` fell back to `SystemTime::now()` + `process::id()` + `RandomState` | `rust-core/src/shield.rs`, `rust-core/src/vault.rs`, `rust-core/src/enforce.rs` | Existing Shield/Vault/Enforce token suites + fail-closed Unix `/dev/urandom` | `5c0765f`, `904bd1b` | Windows runtime CSPRNG (`BCryptGenRandom`) not tested on Windows (`DEFERRED`) |
| `SEC-08` | `INTEGRATION_TEST_VERIFIED` | `POST /api/chat/stream` skipped `x-orchestra-nonce` / `x-orchestra-timestamp` replay checks | `rust-core/src/server.rs` | `sec08_chat_stream_enforces_replay_nonce_protection` | `5c0765f` | Rate limiting remains single-process in-memory |
| `TASK-7` | `UNIT_TEST_VERIFIED` | Single `Option<Arc<AtomicBool>>` overwrote cancel handle across concurrent streams | `rust-core/src/server.rs` | `task7_independent_stream_cancellation_does_not_cancel_sibling` | `279e1dc` + test commit | Real live Ollama concurrent streaming test deferred until local model test |

## Phase 4 — Android Privacy & Native Inference (`AND-01`..`AND-06`)
| ID | Status | Root Cause / Notes | Commit |
|---|---|---|---|
| `AND-01` | `UNIT_TEST_VERIFIED` | Fixed `else -> streamLaptopChat` fallthrough & `!vulkanLoaded` label in `MainActivity.kt` (`50/50` JVM tests + fresh `22M` APK PASS) | `70aba3a` |
| `AND-02..04` | `PATCHED` | Fixed `orchestra_llama_jni.cpp` UTF-8 conversion, `n_batch` chunking, lock-free `g_loaded`, cancel-before-lock; **NDK recompile of `.so` requires re-fetching `llama.cpp` headers/libs (previously reclaimed for `/tmp` space); physical Pixel 10 verification `DEFERRED`** | `70aba3a` |
| `AND-05` | `UNIT_TEST_VERIFIED` | Added throttled ~50 ms incremental `onPartial` streaming in `LlamaNativeEngine.kt`; physical Pixel 10 verification `DEFERRED` | `70aba3a` |
| `AND-06` | `DEFERRED` | `MainActivity.kt` lifecycle modularisation deferred to Phase 7 | — |

## Phase 5 & 5B — Runtime Reliability, Persistence & Efficiency
| ID | Status | Root Cause / Notes | Files Modified | Regression Test |
|---|---|---|---|---|
| `RUN-01` | `INTEGRATION_TEST_VERIFIED` | Non-blocking worker thread (`MAX_CONCURRENT_STREAMS = 4`) + per-stream cancel IDs | `rust-core/src/server.rs` | `task7_independent_stream_cancellation_does_not_cancel_sibling` |
| `RUN-02` | `UNIT_TEST_VERIFIED` | Replaced `buf[end..].ends_with(b"0\r\n\r\n")` with stateful `chunked_body_is_complete()` handling embedded sentinels, trailers, fragmented reads & malformed chunk sizes | `rust-core/src/main.rs` | `run02_chunked_framing_handles_embedded_sentinel_trailers_and_malformed_chunks` |
| `RUN-03` | `UNIT_TEST_VERIFIED` | Unified `supports_reasoning_budget` key in `rust-core/src/main.rs:1427` with backward-compatible fallback | `rust-core/src/main.rs` | Existing routing/main suites |
| `RUN-04` | `UNIT_TEST_VERIFIED` | Replaced fixed `{name}.tmp` / `with_extension("tmp")` with exclusive `create_new(true)` `.{name}.{pid}.{rand}.tmp` + `sync_all()` + atomic replace + failure cleanup | `rust-core/src/storage.rs`, `rust-core/src/main.rs` | `run04_atomic_write_handles_concurrency_same_basename_and_failure_cleanup` |
| `RUN-06` | `DEFERRED` | Non-Unix process supervision verified absent (`#[cfg(not(unix))]` fails closed on CSPRNG/sentinel; Windows runtime test `DEFERRED`) | — | — |
| `RUN-07` | `UNIT_TEST_VERIFIED` | Replaced O(N) full-file parse in `shield::append_entry` with O(1) 16 KiB tail-seek (measured 1,000 entries: `115.24s` = ~`115 ms`/append dominated by per-entry `fsync` + regex compilation; verified 100% chain integrity) and replaced permanent >2 MiB failure in Tauri `get_audit_log` with bounded 256 KiB tail-read | `rust-core/src/shield.rs`, `desktop-next/src-tauri/src/main.rs` | `run07_audit_append_200_entries_o1_tail_seek_and_verify` |
| `SEC-06` (CLI) | `UNIT_TEST_VERIFIED` | Wired `shield emergency-stop` CLI to use `parse_cli_flags` (`SEC-01`) and invoke `enforce::revoke_all_approvals` on sibling `approvals.db` alongside JSON store | `rust-core/src/main.rs` | `sec06_revoke_all_approvals_invalidates_sqlite_tokens` |
| `DESK-01` | `UNIT_TEST_VERIFIED` | Deferred `URL.revokeObjectURL` + reactive `$effect` re-binding `ResizeObserver` on `Knowledge.svelte` graph mode switch | `desktop-next/src/workspaces/Knowledge.svelte` | `187/187` Vitest + `tsc` 0 err + `vite build` PASS |
| `DESK-02` | `UNIT_TEST_VERIFIED` | Integrated verified Automation Studio + `forge_store.test.ts` (`187/187` Vitest PASS) | `desktop-next/` | `automation_controller.test.ts` (`18/18`), `forge_store.test.ts` (`2/2`) |

## Phase 7A & 7A.2 — Rust Core Architectural Simplification
| Item | Status | Summary | Files | Verification | Commits |
|---|---|---|---|---|---|
| `ARCH-7A-01` | `UNIT_TEST_VERIFIED` | Extracted strict CLI flag parser (`cli_args.rs`) + `require()` helper & edge-case tests; hardened `shield approval-*`, `vault`, and `vex` CLI parsing | `rust-core/src/cli_args.rs`, `rust-core/src/vault_cli.rs`, `rust-core/src/vex_cli.rs`, `rust-core/src/main.rs` | `227/227` Rust Core tests PASS (`0` warnings) | `d6fbd19`, `5dd4e94`, `05bb5b3`, `64a4849`, `d160d65` |
| `ARCH-7A-02` | `UNIT_TEST_VERIFIED` | Extracted loopback HTTP transport (`http_transport.rs`), consolidated `evaluate_operating_profile` into `scheduler.rs`, and moved `run_self_correction_benchmark` into `self_correct.rs` (`main.rs` reduced from `7,276` → `6,129` lines) | `rust-core/src/http_transport.rs`, `rust-core/src/scheduler.rs`, `rust-core/src/self_correct.rs`, `rust-core/src/main.rs` | `227/227` Rust Core tests PASS (`0` warnings) | `6349489`, `d2fb739`, `2b927a7` |
| `WARN-01` | `UNIT_TEST_VERIFIED` | Removed unused `std::hash::{BuildHasher, Hasher}` import in `enforce.rs:16` (leftover after `SEC-07`); formatted touched modules with `rustfmt 1.8.0` | `rust-core/src/enforce.rs`, `rust-core/src/cli_args.rs`, `rust-core/src/vex_cli.rs` | `cargo check --all-targets`: `0` warnings | `dd8a0cc` |

## Deferred Physical / Remote Verification Gates
- **Pixel 10 physical hardware (`DEFERRED`):** Native JNI inference, streaming, cancellation, airplane-mode privacy, thermal/battery, microphone/voice (device disconnected).
- **Pixel 10 accelerators:** PowerVR Vulkan (`BLOCKED`: `createComputePipeline: ErrorUnknown`), Direct Tensor G5 TPU (`UNSUPPORTED`).
- **Remote compute (`BLOCKED`):** Tailscale logged out; Colab L4, Devstral Small 2 24B, remote OpenCode unavailable.
- **Future hardware (`DEFERRED`):** Intel Core Ultra 9 290HX Plus NPU & RTX 5080/5090 benchmarks.
