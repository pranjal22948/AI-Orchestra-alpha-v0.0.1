# AI Orchestra 2.0 Core Alpha — Release Readiness Matrix

Updated from live CachyOS / isolated Xvfb verification on `orchestra-2.0-dev`.

## Classification Legend
- **Live-verified:** Executed end-to-end against real binaries/UI with independent assertions.
- **Integration-tested:** Exercised across crate/CLI boundaries with real subprocesses.
- **Mock-tested:** Verified using controlled fixtures or loopback test servers.
- **Simulated:** Mathematical/policy modeling only (not real GPU/hardware measurements).
- **Blocked:** Deferred due to safety floor, hardware absence, or pending approval.

## Feature Maturity Matrix

| Subsystem | Status | Evidence | Remaining Notes |
|---|---|---|---|
| Governor deterministic routing (`Compute 42 * 13` → `546`) | **Live-verified** | `scripts/qa_gui_functional.sh` (`deterministic_zero_llm`, `26 ms`, `verified (deterministic-recompute)`) | Operation-specific storage admission updated so bounded zero-LLM tasks run even on `< 5 GiB`-free tmpfs. |
| Desktop Chat persistence (`XDG_DATA_HOME` / `ORCHESTRA_DATA_ROOT`) | **Live-verified** | `scripts/qa_gui_functional.sh` restart test (`Conversation History (1)` reloaded) | Structured top-level JSON status parser prevents `admitted` shadowing `completed`. |
| Desktop multi-resolution UI & `Ctrl+K` palette (`1366×768`, `1920×1080`) | **Live-verified** | `scripts/qa_gui.sh` (`20/20 PASS`, all attempt 1, SHA-256 frame verified) | Software-rendered Xvfb (`llvmpipe`); native GPU frame times not yet benchmarked. |
| Automation Studio (`workflow-run -` stdin DAG execution) | **Live-verified** | `scripts/qa_gui_functional.sh` (`04-automation-after.png`, `ai_tokens_used: 0`, `n1-trigger` `5 µs`, `n2-upper` `11 µs`) | Mouse-driven node drag/connect Xvfb automation pending next QA expansion. |
| Shield policy engine, audit chain, literal-argv | **Integration-tested** | `rust-core` unit + `cli_2_0.rs` + adversarial CLI probes | Authorization mechanism only — not a complete OS sandbox. |
| VEX experience store (SQLite + provenance) | **Integration-tested** | `rust-core` tests + Xvfb workspace visual check | Live multi-session learning study pending. |
| Ollama loopback adapter (`ollama.rs`) | **Live-verified (metadata)** | `ollama-models` & `ollama-show qwen3.5:latest` (`ollama 0.34.2`) | Loading `qwen3.5:latest` (`6.14 GiB`) blocked by `4 GiB` RAM safety floor. |
| `llama.cpp` adapter (`llamacpp.rs`) | **Integration-tested** | Arg builder + capability validation tests | Live inference pending approved lightweight model. |
| AIE memory planner & dense/MoE models | **Simulated** | `rust-core/src/aie.rs` + desktop proportional memory-tier bar | RTX 5080 / Spark profiles are hypothetical targets, not detected hardware. |
| Bubblewrap rootless canary | **Live-verified (canary)** | `FS_ISOLATION_OK`, `NET_ISOLATED` | Strict OS sandbox mode remains disabled until integrated across all execution paths. |
| Live discrete GPU inference benchmarks | **Blocked** | Host is Intel Iris Xe (`0x8086:0x46a8`, `i915`) | Requires target RTX 5080 / discrete GPU hardware. |

## Core Alpha Release Blockers
1. **Unverified Btrfs original repo:** Keep `/mnt/btrfs-top/AI-Orchestra-Dev/workspace/AI-Orchestra` read-only forensic evidence; do not repair unattended (`corruption_errs=1817`).
2. **Strict OS sandbox integration:** Remains disabled by default pending full execution-path isolation.
3. **Live local LLM generation test:** Deferred until owner approves a lightweight model fitting the `4 GiB` RAM safety floor.
4. **Cross-platform release CI:** Windows/macOS compilation and packaging deferred to final release-candidate push on GitHub Actions.
