# Project Omega — Reconciled Master Backlog (Post-Phase 7C.3)

> **Authoritative Branch:** `orchestra-2.0-stabilization` (`c7cdc76` baseline; `orchestra-2.0-dev` @ `a8ffa53` untouched)
> **Full-History Recovery Bundle:** `/home/rd/Downloads/orchestra-full-history-recovery-20261228/orchestra-full-history-c7cdc76.bundle` (`SHA-256: 27182ceec9aab0fa579183376e4e6629a62c6009fdf3b0601bf44faedda4c4c5`, clone-verified OK)

## Completed Stabilisation & Foundation Milestones
| ID | Track | Task | Status | Verified Evidence |
|---|---|---|---|---|
| 7A.1–7A.5 | Rust Core | Eliminate all 47 `windows(2)` CLI scans, extract `cli_args`/`http_transport`/`vault_cli`/`vex_cli`/`shield_cli`/`governor_cli`/`storage_cli`, contain `SEC-04` | **VERIFIED** | `238/238` Rust Core tests, `0` warnings (`e5deb36`) |
| 7B.1–7B.3 | Tauri Native | Extract `forge_fs` (`openat`/`O_NOFOLLOW`/hard-link), `process_control` (PID `starttime` + `identityMismatch`), `core_process` (bounded output/timeouts/git hook neutralization), `approval_control` (Emergency Stop generation barrier) | **VERIFIED** | `26/26` Tauri native tests, `0` warnings, `36/36` IPC commands preserved (`a34ed0d`) |
| 7C.1–7C.3 | Android | Recover pinned `llama.cpp` `b13712` (`0376b39f`), fix UTF-8 JNI + rebuild `liborchestra_llama_jni.so` (`arm64-v8a`), extract `ChatInferenceCoordinator`, request-scoped cancel, `USE_BIOMETRIC` + `OrchestraTileService` lint fixes, portable `mlkit-m2` | **VERIFIED (Host/Build)** | `62/62` Android JVM tests (`9` suites), host C++ tests PASS, `lintRelease --offline` 0 errors, `assembleRelease --offline` `22,401,148` B APK, `7/7` `.so` SHA-256 match (`c7cdc76`); physical Pixel 10 `DEFERRED` |
| GOOSE-EVAL | Research | Apache 2.0 Goose architecture audit (`250d77de`) | **VERIFIED (Research)** | `engineering/stabilization/GOOSE-EVALUATION-RECORD.md` (`ddc9484`); Strategy A+D approved for Phase 7G, Strategy B deferred to Phase 9, Strategy C rejected |

## Prioritized Omega Continuation Roadmap (Stages C–K)
| Stage | Priority | Objective | Current Status |
|---|---|---|---|
| **Stage C** | **P0** | Singularity end-to-end autonomous engineering acceptance (disposable repo, Git worktree isolation, plan → edit → build/test → diagnose → bounded self-correct → verify → checkpoint report) | **VERIFIED (Deterministic Rust Core + Sandbox)** / **PENDING (Live LLM)** | `rust-core/src/singularity.rs` (`7c9b385`) + `scripts/singularity_e2e_acceptance.py` (`fb3c90a`) |
| **Stage D** | **P0** | Security consolidation (Bubblewrap OS sandbox, restricted mounts, network isolation, credential filtering, fail-closed enforcement) | **VERIFIED (Host Linux bwrap 0.13.1)** | `rust-core/src/sandbox.rs` (`6e7910b`, `3/3` live `bwrap` security tests PASS) |
| **Stage E** | **P0** | Fully offline spoken JARVIS acceptance (desktop + Android airplane-mode voice E2E) | **BLOCKED BY HARDWARE** (Pixel 10 disconnected; desktop offline STT/TTS pending) |
| **Stage F** | **P1** | Basalt inference backend integration (first-class adapter alongside `llama.cpp`, NVFP4/DFlash 2/continuous batching/KV-cache/prefix reuse/64-agent single-model admission) | **FOUNDATIONS VERIFIED (Host/Loopback)** / **BLOCKED BY HARDWARE (Blackwell RTX 5090)** | `rust-core/src/basalt.rs` (`ae93f9f`, `4/4` unit + loopback mock tests PASS) |
| **Stage G** | **P1** | Heterogeneous computing (CUDA, Vulkan, Intel/AMD CPU/iGPU/NPU capability detection + graceful fallback) | **PARTIALLY IMPLEMENTED** (contracts in `quadBackend.ts`; PowerVR Vulkan `BLOCKED`, Tensor G5 TPU `UNSUPPORTED`, Intel/AMD NPU hardware unavailable) |
| **Stage H** | **P1** | Secure distributed intelligence (pairing, mutual auth, encrypted delegation, revocation) | **PARTIALLY IMPLEMENTED** (loopback bridge + Keystore token; Tailscale/remote `BLOCKED`) |
| **Stage I** | **P1** | Desktop & Android product consolidation + Observatory real telemetry + Benchmarking | **PARTIALLY IMPLEMENTED** (10 desktop workspaces, 187 Vitest tests; live GPU/NPU telemetry hardware-gated) |
| **Stage J** | **P2** | Multimodal intelligence (CameraX/OCR, screen intelligence, document understanding) & RTX 5090 optimization | **MISSING / BLOCKED BY HARDWARE** |
| **Stage K** | **P2** | Production readiness, reproducible cross-platform builds & release engineering | **PARTIALLY IMPLEMENTED** |
