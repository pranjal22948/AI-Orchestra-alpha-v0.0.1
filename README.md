<!-- SPDX-License-Identifier: Apache-2.0 -->

# AI Orchestra — v0.1.0-alpha

[![License](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.89.0-orange.svg)](orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/rust-core/Cargo.toml)

**AI Orchestra** is a local-first, hardware-aware multi-agent intelligence runtime written in Rust (with Python evaluation, testing, and cross-platform installation tooling).

> **Pre-Release Notice:** `v0.1.0-alpha` is an experimental alpha pre-release, not a production-ready stable release. The earlier `v0.0.1-alpha` release remains preserved.

---

## First Ideology — Agents Are Not Models

AI Orchestra is built on a core systems principle:

> **Agents are not models.** Multiple specialist agents share a single loaded inference model whenever appropriate.

Instead of loading sixteen separate models into RAM/VRAM for sixteen specialist roles, Orchestra coordinates its **16 specialist profiles** (`agents/*.md`) over a shared loaded model with on-demand residency, predictive task grouping, resource-aware scheduling, hybrid VRAM/RAM admission, and independent sandbox enforcement.

---

## Core Architecture & Capabilities

### Verified Capabilities (CI + Controlled Physical GPU Measurements)
- **Unified Intelligence Controller (`controller.rs`, `orchestra-core unified-plan`):** Single authoritative decision plane selecting among 8 execution modes (`zero_llm_deterministic`, `direct_inference`, `single_specialist`, `tool_assisted`, `selective_verification`, `targeted_correction`, `multi_specialist`, `stronger_model_escalation`).
- **Stage 1 Zero-LLM Deterministic Execution (`cascade.rs`):** Solves exact arithmetic, unit conversions, JSON validation, SHA-256, statistics, topological sorting, and memory budgeting in microseconds with `0` LLM calls and `0` GPU energy.
- **Predictive Model Residency (`controller.rs`, `residency.rs`, `plan-residency --predictive`):** Groups mixed workloads onto the resident shared model while strictly respecting DAG dependencies and interactive deadlines.
- **Model-Specific Policies & Output-Type-Aware Verification:** Applies `direct_inference` (`none_direct_code`) for 14B+ pure-code prompts and blocks prose LLM verifiers from overwriting executable code, multi-file patches, or strict JSON.
- **Dynamic Concurrency & Gaming Coexistence (`compute_dynamic_concurrency`, `profile-policy`):** Adapts concurrency slots to model size, context length, KV precision, available RAM/VRAM, GPU temperature, queue depth, and p95 latency across 6 profiles (`gaming`, `eco`, `balanced`, `performance`, `deep`, `headless`) without terminating unrelated apps or modifying OS power plans.
- **Hybrid RAM + VRAM Admission & Offload Planner (`engine.rs`, `resource.rs`):** Joint accounting for host RAM, OS reserve, GPU/CPU-resident weights, KV-cache, compute buffers, and loading peaks—including RTX 5080 `<= 14.5 GiB` constrained profiles.
- **Autonomous Evidence-Derived Policy Learning (`learn-policy`):** Derives candidate policies strictly from `dev`/`validation` outcomes while rejecting `held_out` records and noisy/contradictory evidence, with atomic rollback snapshots.
- **Headless Loopback Service (`server.rs`, `orchestra-core serve`):** HTTP/1.1 JSON API bound to `127.0.0.1` by default, failing closed on non-loopback binds without a Bearer token.
- **Host-Outside-Sandbox Benchmark Security:** Untrusted generated code is evaluated inside Linux Bubblewrap (`bwrap --unshare-all`) and fails closed (`BLOCKED`) on Windows and macOS where equivalent OS isolation is unavailable.

### Experimental / Unverified / Blocked Capabilities
- **Physical RTX 5080 & Basalt Blackwell (`sm_120`):** Memory constraints (`<= 14.5 GiB` VRAM) were validated on physical NVIDIA L4 (`23 GiB`); physical RTX 5080 hardware and Basalt inference remain **UNVERIFIED**.
- **Physical Apple Silicon Metal / MLX:** Native macOS ARM64 binaries and unsigned `AI Orchestra.app` compile and pass unit tests on CI (`macos-latest` virtualized M1), while physical Metal/MLX GPU inference remains **BLOCKED**.
- **macOS Code Signing & Notarization:** Distributed macOS binaries and `AI Orchestra.app` are **unsigned and un-notarized**.
- **Interactive Desktop Click-Through:** Model-free native Windows desktop launch (`ai-orchestra-desktop.exe`, `88.41 MB` RSS) and graceful shutdown are verified; automated interactive GUI click-through tests remain unverified.

---

## Supported Operating Systems

- **Linux (x86_64):** CI-verified (`ubuntu-latest`), Bubblewrap OS sandbox support, headless service, desktop build.
- **Windows (x86_64):** CI-verified (`windows-latest`), native Rust runtime, desktop binary, headless service (generated-code execution fails closed `BLOCKED`).
- **macOS (ARM64 / Apple Silicon):** CI-verified (`macos-latest`), native ARM64 binaries + unsigned `AI Orchestra.app` + `macos_mem()` unified memory accounting (Metal/MLX physical inference `BLOCKED`).

---

## Quick Start

See [BEGINNER-QUICK-START.md](BEGINNER-QUICK-START.md) for a step-by-step walkthrough and [INSTALLATION.md](INSTALLATION.md) for all platforms.

```bash
# 1. Verify prebuilt binary version
./orchestra-core --version   # orchestra-core 0.1.0-alpha

# 2. Run a Stage 1 Zero-LLM deterministic task
./orchestra-core unified-plan --task "Compute 16384 - 2048 - 1536" --resident-model qwen3:8b

# 3. Run the headless loopback service (127.0.0.1:8787)
./orchestra-core serve --bind 127.0.0.1:8787 --auth-token "your-secret-token-min-16-chars"
```

---

## Documentation

- [BEGINNER-QUICK-START.md](BEGINNER-QUICK-START.md) — Beginner-friendly quick-start guide
- [BENCHMARK-RESULTS.md](BENCHMARK-RESULTS.md) — Honest physical, isolated, and synthetic benchmark evidence
- [ARCHITECTURE.md](ARCHITECTURE.md) — Unified Rust architecture & module overview
- [INSTALLATION.md](INSTALLATION.md) — Windows, Linux, and macOS ARM64 installation
- [KNOWN-LIMITATIONS.md](KNOWN-LIMITATIONS.md) — Honest hardware, signing, and sandbox limitations
- [CHANGELOG.md](CHANGELOG.md) — Release history (`v0.0.1-alpha` → `v0.1.0-alpha`)
- [SECURITY.md](SECURITY.md) & [SECURITY-AUDIT.md](orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/SECURITY-AUDIT.md) — Security policy & RustSec audit (`0` vulnerabilities)
- [CONTRIBUTING.md](CONTRIBUTING.md) & [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)
- [LICENSE](LICENSE), [NOTICE](NOTICE), [THIRD-PARTY-NOTICES.md](orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/THIRD-PARTY-NOTICES.md), [SBOM.cyclonedx.json](orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/SBOM.cyclonedx.json)

---

## License

Licensed under the **Apache License, Version 2.0** (`SPDX-License-Identifier: Apache-2.0`). See [LICENSE](LICENSE) and [NOTICE](NOTICE).
