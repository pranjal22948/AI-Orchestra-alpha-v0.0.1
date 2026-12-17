# Changelog — AI Orchestra

All notable changes to AI Orchestra are documented in this file.

## [0.0.1-alpha] — Initial Public Alpha Release Preparation

### Added
- **Apache License 2.0 (`Apache-2.0`)** (`LICENSE`, `NOTICE`, SPDX metadata in `README.md`, `rust-core/Cargo.toml`, `desktop/Cargo.toml`).
- **Rust Core Runtime (`orchestra-core`):** DAG orchestration, adaptive resource scheduler with interruptible in-flight monitoring, cancellable HTTP transport, SQLite checkpointing, loopback monitoring API (`/api/advisory`).
- **Hybrid RAM + VRAM Admission & RTX 5080 Hardware-Constrained Mode:** `plan_moe_offload()`, `plan_constrained_placement()`, `calibrate_layer_placement()`, `constrain-plan` CLI, and persistent hardware profiles (`16 GiB` ceiling / `14–14.5 GiB` usable VRAM cap / `26 GiB` RAM cap).
- **Dynamic Specialist Routing (`routing.rs`) & Model Residency (`residency.rs`):** Live `--dynamic-routing`, `routing-trace.json`, `residency-state.json`, preserving the First Ideology (*agents are not models*) across all 16 specialist profiles.
- **Closed-Loop Advisory Optimizer (`optimizer.rs`):** SQLite `tuning_decisions` with strict hardware/model provenance and automatic rollback guards.
- **Thinking-Model Response Classification:** Explicit `completed`, `reasoning-only`, `truncated`, `empty`, `failed`, and `cancelled` states preventing incomplete reasoning-only responses from satisfying DAG dependencies.
- **Host-Outside-Sandbox Quality Benchmark (`benchmark_quality.py`, `phase5_tournament.py`):** 128-task deterministic suite (96 dev + 32 held-out) with programmatic answer-key verification and OS-isolated Bubblewrap execution on Linux (fail-closed elsewhere).
- **Native Rust Desktop Control Center (`ai-orchestra-desktop`):** Tabbed advisory UI wired to live runtime state (non-GUI state transitions unit-tested in CI).
- **Supply-Chain & CI Automation:** 436-component CycloneDX SBOM, `THIRD-PARTY-NOTICES.md`, `cargo-audit` in CI, secret scanning in CI, standalone archive verification, and cross-platform Linux + Windows GitHub Actions builds.

### Security
- Upgraded `rust-core` to Rust `1.89.0` and `rusqlite 0.44` (`libsqlite3-sys 0.41.0`), resolving `RUSTSEC-2026-0459` (`0` vulnerabilities in `rust-core`).
- Documented remaining 2 transitive `quick-xml 0.30.0` advisories in `desktop` (`eframe 0.31` / `zbus_xml`).
