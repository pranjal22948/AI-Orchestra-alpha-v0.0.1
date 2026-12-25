# AI Orchestra 2.0 — Authoritative Defect Register

> **Branch:** `orchestra-2.0-stabilization` (branched cleanly from `orchestra-2.0-dev` @ `a8ffa53`)
> **Evidence tags:** `NOT_INSPECTED`, `SOURCE_CONFIRMED`, `REPRODUCED`, `PATCHED`, `UNIT_TEST_VERIFIED`, `INTEGRATION_TEST_VERIFIED`, `LIVE_HARDWARE_VERIFIED`, `BLOCKED`, `UNSUPPORTED`, `DEFERRED`.

## Phase 3 — Security & Authorisation (`SEC-01`..`SEC-08`)
| ID | Component | Status | Evidence & Notes |
|---|---|---|---|
| `SEC-01` | `rust-core/src/main.rs` (`windows(2)` CLI flag scanning) | `SOURCE_CONFIRMED` | ~30 `windows(2)` flag scans confirmed; full parser migration deferred to dedicated Clap/strict-parser pass in Phase 7 to avoid breaking existing CLI tests |
| `SEC-02` | `rust-core/src/server.rs` & `desktop-next/src-tauri/src/main.rs` (Loopback SSRF) | `UNIT_TEST_VERIFIED` | Replaced `starts_with` with strict structural host/port/userinfo parser (`is_strict_loopback_http_url` / `sanitize_loopback_url`), disabled redirects & proxy inheritance; `sec02_strict_loopback_url_rejects_ssrf_bypasses` PASS |
| `SEC-03` | `desktop-next/src-tauri/src/main.rs` (`safe_resolve_scoped_file`) | `SOURCE_CONFIRMED` | Existing path-traversal and symlink-escape tests present; full TOCTOU `openat` hardening tracked for next Tauri native pass |
| `SEC-04` | `rust-core/src/shield.rs` (default policy) | `INTEGRATION_TEST_VERIFIED` | `shield_default_policy_lints_clean_and_catches_hazards` & `challenger_shield_scoped_approvals_binding_replay_and_emergency_stop` PASS |
| `SEC-05` | `desktop-next/src-tauri/src/main.rs` (`resolve_shield_approval` WebView self-approval) | `SOURCE_CONFIRMED` | Hardcoded `--requester desktop-ui` / `--approver operator` confirmed; `tauri-plugin-dialog` not in `Cargo.toml` — requires native OS confirmation dialog or out-of-band operator secret |
| `SEC-06` | `rust-core/src/shield.rs` (Emergency Stop) | `INTEGRATION_TEST_VERIFIED` | `challenger_shield_scoped_approvals_binding_replay_and_emergency_stop` PASS; multi-store unification deferred with migration tests |
| `SEC-07` | `rust-core/src/shield.rs` & `vault.rs` (`generate_random_hex`) | `UNIT_TEST_VERIFIED` | Removed `SystemTime::now()` / `std::process::id()` / `RandomState` fallback; strictly requires OS `/dev/urandom` and fails closed |
| `SEC-08` | `rust-core/src/server.rs` (`POST /api/chat/stream` replay protection) | `INTEGRATION_TEST_VERIFIED` | Added `x-orchestra-nonce` & `x-orchestra-timestamp` replay enforcement before stream open; `sec08_chat_stream_enforces_replay_nonce_protection` PASS |

## Phase 4 — Android Privacy & Native Inference (`AND-01`..`AND-06`)
| ID | Component | Status | Evidence & Notes |
|---|---|---|---|
| `AND-01` | `MainActivity.kt` (Privacy-routing fallthrough) | `UNIT_TEST_VERIFIED` | Fixed `else -> OrchestraClient.streamLaptopChat` fallthrough & `laptopOnline` gating; unknown/`on_device_reflex`/blocked backends fail closed locally; fixed misleading `llamacpp_jni_vulkan_hybrid` label when `!vulkanLoaded` |
| `AND-02` | `orchestra_llama_jni.cpp` (`NewStringUTF` Modified UTF-8 crash) | `PATCHED` | Replaced raw `NewStringUTF` with `utf8_bytes_to_jstring` (`String(byte[], "UTF-8")`), JNI exception checks, local ref cleanup, and incomplete multibyte UTF-8 tail buffering; requires NDK recompile + physical Pixel 10 test (`DEFERRED` — phone disconnected) |
| `AND-03` | `orchestra_llama_jni.cpp` (Prompt batching & context overflow) | `PATCHED` | Added `n_ctx` overflow error and `n_batch` chunked prompt decoding with `g_cancel` checks; requires NDK recompile + physical Pixel 10 test (`DEFERRED`) |
| `AND-04` | `orchestra_llama_jni.cpp` & `LlamaNativeEngine.kt` (Locking & UI-thread unload) | `PATCHED` | Added lock-free `std::atomic<bool> g_loaded` for `nativeIsLoaded()`, cancel-before-lock in `nativeUnload()`, and background-thread `unload()` in Kotlin so `onTrimMemory()` never blocks UI |
| `AND-05` | `LlamaNativeEngine.kt` (Real incremental streaming) | `UNIT_TEST_VERIFIED` | Delivered throttled (~50ms) incremental `onPartial` callbacks during native token generation and surfaced `[error:` responses as `ok = false`; physical Pixel 10 verification `DEFERRED` (phone disconnected) |
| `AND-06` | `MainActivity.kt` (Lifecycle & unused code) | `DEFERRED` | Preserved working Compose lifecycle; `MainActivity.kt` modularisation deferred to dedicated Phase 7 pass with physical device testing |

## Phase 5 — Rust Runtime Correctness (`RUN-01`..`RUN-08`)
| ID | Component | Status | Evidence & Notes |
|---|---|---|---|
| `RUN-01` | `rust-core/src/server.rs` (Single-threaded accept loop blocked during stream) | `INTEGRATION_TEST_VERIFIED` | Moved `POST /api/chat/stream` to bounded worker thread (`MAX_CONCURRENT_STREAMS=4` + `503` backpressure) so `/health` & `/api/cancel` are never blocked |
| `RUN-02` | `rust-core/src/main.rs` (Chunked HTTP parsing) | `NOT_INSPECTED` | Deferred to dedicated HTTP transport extraction in Phase 7 |
| `RUN-03` | `rust-core/src/main.rs:1427` (`reasoning_budget_supported` mismatch) | `UNIT_TEST_VERIFIED` | Unified to check `supports_reasoning_budget` with backward-compatible fallback to `reasoning_budget_supported` |
| `RUN-04`..`RUN-08` | Atomic persistence, Windows `terminate_pids`, audit log, policy reachability | `DEFERRED` | Existing tests pass; deeper refactoring deferred to avoid risky changes without dedicated Windows/live soak runner |

## Phase 6 — Desktop Correctness & OMG-24 Stabilisation
| ID | Component | Status | Evidence & Notes |
|---|---|---|---|
| `DESK-01` | `Knowledge.svelte:784` (Synchronous `URL.revokeObjectURL` after `a.click()`) | `UNIT_TEST_VERIFIED` | Deferred revocation via `setTimeout(..., 1000)` so WebKitGTK/Chromium downloads are not cancelled prematurely |
| `DESK-02` | Preserved 6 unfinished Automation Studio / Forge files | `UNIT_TEST_VERIFIED` | `automation_controller.test.ts` (`18/18` PASS), `forge_store.test.ts` (`2/2` PASS), zero `{@html}`/`eval` sinks, `tsc --noEmit` 0 errors, `vite build` PASS (`21/21` files, `187/187` tests) |

## Hardware & Environmental Gates (`BLOCKED` / `UNSUPPORTED` / `DEFERRED`)
- **`OMEGA-BLK-VK` (`BLOCKED`):** Pixel 10 PowerVR DXT-48-1536 `vk::Device::createComputePipeline: ErrorUnknown` (quarantined to CPU `6t`).
- **`OMEGA-BLK-TPU` (`UNSUPPORTED`):** Direct Tensor G5 TPU custom GGUF execution (no public API).
- **`OMEGA-BLK-VOICE` (`DEFERRED`):** Physical Pixel 10 disconnected (`adb devices` empty); airplane-mode voice & native JNI physical E2E deferred until reconnected.
- **`ENV-REMOTE` (`BLOCKED`):** `tailscale` is logged out; `opencode` and Colab L4 are not configured on this host.
- **`HW-FUTURE` (`DEFERRED`):** Intel Core Ultra 9 290HX Plus NPU & RTX 5080/5090 benchmarks deferred until hardware is acquired.
