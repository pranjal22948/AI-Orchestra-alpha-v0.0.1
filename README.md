<!-- SPDX-License-Identifier: Apache-2.0 -->

# AI Orchestra — Alpha v0.0.1

[![License](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.89.0-orange.svg)](orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/rust-core/Cargo.toml)

**AI Orchestra** is a local-first, resource-aware multi-agent intelligence runtime written in Rust (with Python evaluation, testing, and installation tooling).

---

## First Ideology — Agents Are Not Models

AI Orchestra is built on a core systems principle:

> **Agents are not models.** Multiple specialist agents share a single loaded inference model whenever appropriate.

Instead of loading sixteen separate models into RAM/VRAM for sixteen specialist agents, Orchestra coordinates its **16 specialist profiles** (`agents/*.md`) over a shared loaded model with on-demand residency, resource-aware scheduling, hybrid VRAM/RAM admission, and independent sandbox enforcement.

---

## Core Architecture & Capabilities

### Verified Capabilities (CI + Controlled Physical GPU Measurements)
- **Rust Runtime (`orchestra-core`):** Fast, low-overhead DAG orchestration, checkpointing, SQLite state persistence, loopback-only monitoring API (`GET /api/advisory`), and cancellable HTTP inference transport.
- **Adaptive Scheduler (`scheduler.rs`, `resource.rs`):** Continuous in-flight resource monitoring with interruptible condition-variable wakeups, hysteresis, elapsed-time recovery cooldowns, fail-closed telemetry, and bounded emergency cancellation.
- **Hybrid RAM + VRAM Admission & Offload Planner (`engine.rs`, `resource.rs`):** Joint accounting for available host RAM, OS reserve, GPU/CPU-resident weights, KV-cache, compute buffers, runtime overhead, and model-loading peaks—including **RTX 5080 Hardware-Constrained Mode** (`constrain-plan`) for testing 16 GiB VRAM / 32 GiB RAM memory envelopes on larger host GPUs.
- **Dynamic Specialist Routing (`routing.rs`, `--dynamic-routing`):** Classifies tasks and executes the minimal required specialist subset (e.g., 1 specialist instead of 10 on trivial tasks), emitting `routing-trace.json` and per-role adaptive output budgets.
- **Model Residency Manager (`residency.rs`):** Tracks loaded model memory, idle duration, eviction, and reuse across specialists (`residency-state.json`).
- **Thinking-Model Response Handling:** Separates `reasoning_content` from final answers with explicit states (`completed`, `reasoning-only`, `truncated`, `empty`, `failed`, `cancelled`) so incomplete reasoning-only outputs never satisfy downstream DAG dependencies.
- **Closed-Loop Advisory Optimizer (`optimizer.rs`, `orchestra-core tune`):** SQLite-backed `Observe → Propose → Validate → Apply → Compare → Promote/Rollback` loop with strict evidence classification (`physical-measured`, `operator-attested`, `mock`, `synthetic`) and hardware-identity provenance.
- **Host-Outside-Sandbox Benchmark Security (`benchmark_quality.py`):** Trusted evaluation controller runs completely outside Bubblewrap OS isolation on Linux; fails closed (`BLOCKED`) when OS isolation is unavailable.

### Experimental / Unverified Capabilities
- **Basalt Engine & Physical RTX 5080 (Blackwell `sm_120`):** Engine capability abstraction and memory-constrained profiles are implemented, but physical RTX 5080 Laptop and Basalt execution remain **UNVERIFIED** pending physical hardware.
- **Native Rust Desktop GUI (`ai-orchestra-desktop`):** Tabbed Control Center state transitions and advisory parsing are unit-tested in CI, while interactive native GUI rendering remains **BLOCKED** pending physical display verification.
- **Windows OS Sandbox for Generated Code:** Fails closed (`BLOCKED`) until Windows AppContainer / restricted Job Object isolation is physically verified.

---

## Physical Benchmark Evidence (Google Colab GPUs)

All physical measurements below were captured on actual GPUs with raw JSON preserved (never extrapolated to RTX 5080 performance equivalence):

1. **Fair Shared-Model Intelligence Study (`qwen3:8b`, Tesla T4, 128 tasks = 96 dev + 32 held-out):**
   - **Live Residency Lifecycle:** `0 MiB` → `7,301 MiB` loaded → explicit unload → **`0 MiB`** (`100%` VRAM reclaimed).
   - **Full 128-Task Accuracy & Efficiency:**
     - `single_direct`: `47.7%` (`61/128`, `0.886` tasks/s, `3,041` completion tokens)
     - `single_step_by_step`: **`95.3%`** (`122/128`, held-out `96.9%`, **`0.601`** tasks/s, `10,409` completion tokens)
     - `dynamic_orchestra_routing`: **`95.3%`** (`122/128`, Trial 2 held-out `93.8%`, `0.309` tasks/s, `20,146` completion tokens)
   - **Thinking-Model Budget Study (32 tasks):** Unbounded fixed thinking dropped to `43.8%` due to `18/32` `reasoning-only` budget exhaustions; adaptive thinking improved accuracy by `+18.7%` (`62.5%`), while explicit step-by-step non-thinking achieved `90.6%` and single-agent self-review hit `96.9%`.
2. **Live Server-Side Cancellation (`Qwen3-8B-Q4_K_M`, `llama-server` CUDA, Tesla T4):**
   - Physically verified `3/3` trials releasing the active GPU inference slot in **`0.052–0.053 s`** with server health intact afterward.
3. **RTX 5080 Hardware-Constrained Mode (`qwen2.5:32b`, NVIDIA L4 24 GiB, 16 tasks):**
   - **Unrestricted L4 baseline:** `21,008 MiB` VRAM, `68.75%` accuracy, `3.24 tok/s`.
   - **Strict `≤ 14.5 GiB` Calibrated (`num_gpu=44`):** **`14,440 MiB` (`14.10 GiB`)** VRAM (`within_14_5g_cap: true`), `1,472 MiB` RAM delta, `68.75%` accuracy, `2.30 tok/s`.
   - **Conservative `≤ 14.0 GiB` (`num_gpu=36`):** **`11,978 MiB` (`11.70 GiB`)** VRAM, `1,523 MiB` RAM delta, `68.75%` accuracy, `3.21 tok/s`.

---

## Supported Operating Systems

- **Linux (x86_64):** Native CI-verified (`ubuntu-latest`), including Bubblewrap OS sandbox support and headless server operation.
- **Windows (x86_64):** Native CI-verified (`windows-latest`) for Rust runtime, desktop build, and Python regression suite (generated-code sandbox fails closed until native OS isolation is configured).

---

## Quick Start & Installation

See [INSTALLATION.md](INSTALLATION.md) for full instructions, prerequisites, and troubleshooting.

```bash
# Build from source (requires Rust 1.89.0+ and Python 3.12+)
cd orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1
cargo build --release --locked --manifest-path rust-core/Cargo.toml
cargo build --release --locked --manifest-path desktop/Cargo.toml

# Run regression tests
cargo test --locked --manifest-path rust-core/Cargo.toml
cargo test --locked --manifest-path desktop/Cargo.toml
python -m unittest discover -s tests -v
```

---

## Documentation & Governance

- [ARCHITECTURE.md](ARCHITECTURE.md) — System architecture & component design
- [INSTALLATION.md](INSTALLATION.md) — Native Linux, Windows, and WSL installation guide
- [KNOWN-LIMITATIONS.md](KNOWN-LIMITATIONS.md) — Explicit hardware, engine, and sandbox limitations
- [CHANGELOG.md](CHANGELOG.md) — Release history for Alpha v0.0.1
- [SECURITY.md](SECURITY.md) — Vulnerability reporting & dependency security policy
- [CONTRIBUTING.md](CONTRIBUTING.md) & [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) — Contribution guidelines & community standards
- [THIRD-PARTY-NOTICES.md](orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/THIRD-PARTY-NOTICES.md) & [SBOM.cyclonedx.json](orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/SBOM.cyclonedx.json)

---

## License

AI Orchestra is licensed under the **Apache License, Version 2.0** (`SPDX-License-Identifier: Apache-2.0`).  
See [LICENSE](LICENSE) and [NOTICE](NOTICE) for full details.
