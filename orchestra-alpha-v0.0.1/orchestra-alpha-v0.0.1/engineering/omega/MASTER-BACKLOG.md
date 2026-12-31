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

## Global Technology Discovery & Acquisition Roadmap (Post-`5296a8e` Audit)
> Canonical source: `engineering/research/GLOBAL-TECHNOLOGY-REGISTRY.md`, `TECHNOLOGY-REGISTRY.json`, and `SOURCE-ACQUISITION-MATRIX.md` (`239` core technologies + `6,128` MCP servers + `1,786` skills + `2,654` tools + `1,326` apps; `231` repos SHA-verified; `133` license audits; `23` actual source-code files inspected; `12` deep source trees; `BEST-OF-THE-BEST-COMPARISON.md`).

| Order | ID | Priority | Target Acquisition / Integration | Target Subsystem | Status |
|---:|---|---|---|---|---|
| 1 | `ACQ-01` | **P0** | Wire `sandbox.rs` (`bwrap`) into `shield exec` + integrate `pydantic/monty` (`14ddf4b87f`, MIT) | `rust-core/src/sandbox.rs`, `enforce.rs` | **READY** |
| 2 | `ACQ-02` | **P0** | Link `asg017/sqlite-vec` (`04d28bd217`, Apache-2.0/MIT) into `rusqlite` & Android SQLite | `vex.rs`, `memory_fabric.rs`, `LocalMemoryDb` | **READY** |
| 3 | `ACQ-03` | **P0** | Integrate `VirusTotal/yara-x` (`4d30e6e62e`, BSD-3) + `NVIDIA/SkillSpector` (`01e8c1d51f`, Apache-2.0) rules | `rust-core/src/shield.rs` (Skill Shield) | **READY** |
| 4 | `ACQ-04` | **P0** | Unified offline voice: `sherpa-onnx` + `Moonshine` + `Kokoro-82M` + `Silero VAD` (replaces GPL `Piper`) | Desktop + Android Voice (Stage E) | **READY (Needs Model Approval)** |
| 5 | `ACQ-05` | **P0** | `tree-sitter` + Aider RepoMap + Goose Phase 7G.2 `StructuredSummary` + `Ponytail` YAGNI gate | `context.rs`, `singularity.rs` | **READY** |
| 6 | `ACQ-06` | **P0** | Selective Kotlin `AccessibilityService` adaptation from `notef-neighbor/musedive-android` (`7aceac2de2`, Apache-2.0) | `mobile-android` (strip Meta relay, add Shield overlay) | **READY** |
| 7 | `ACQ-07` | **P0** | `n0-computer/iroh` (`8c8b4be4f9`, Apache-2.0/MIT) encrypted P2P QUIC transport | `rust-core/src/relay.rs` (Stage H) | **READY** |
| 8 | `ACQ-08` | **P0** | `google-research/harness2` (`6868817518`) Propose–Probe–Compose + `1jehuang/jcode` patterns + `Harbor` eval | `singularity.rs`, `self_correct.rs` | **READY** |
| 9 | `ACQ-09` | **P0** | Evaluate `google-ai-edge/LiteRT-LM` (`fc17a81321`, Apache-2.0) on Pixel 10 GPU/NPU | `mobile-android` (`NanoFusionEngine`) | **DEFERRED (Pixel 10 USB)** |
| 10 | `ACQ-10` | **P1** | `cedar-policy/cedar` + `proptest` + `kani` + `cargo-mutants` + `hotpath` + `mold` | `rust-core` security & perf verification | **READY** |
| 11 | `ACQ-11` | **P1** | `NVIDIA/hyperflare-inference` (`73a95ac8c2`, Apache-2.0) vs `Basalt` head-to-head on RTX 5090 Laptop | `rust-core/src/basalt.rs`, `adapters.rs` | **DEFERRED (RTX 5090 HW)** |
| 12 | `ACQ-12` | **P1** | Orchestra Technology Scout + `Trafilatura` + `Docling` + `GLiNER` + `Graphiti` bi-temporal SQLite KG | Web Intelligence Engine | **DESIGNED (`WEB-INTELLIGENCE-RESEARCH.md`)** |
