<!-- SPDX-License-Identifier: Apache-2.0 -->

# Changelog — AI Orchestra

## [0.1.0-alpha] — 2026-12-19 (Pre-release)

### Added
- **Unified Intelligence Controller (`rust-core/src/controller.rs`):** Authoritative runtime controller across 8 execution modes, model-specific policies, dynamic concurrency (`compute_dynamic_concurrency`), predictive dependency/deadline residency (`plan_predictive_residency`), and evidence-derived policy learning (`learn-policy`).
- **Output-Type-Aware Verification Guard:** Classifies `ExecutableCode`, `MultiFilePatch`, `StructuredJson`, `MathematicalAnswer`, `TechnicalExplanation`, and `NaturalLanguage`; blocks prose LLM verifiers from overwriting code/patches/JSON.
- **Stage 1 Zero-LLM Deterministic Fast-Path (`cascade.rs`):** Checked arithmetic, unit conversions, JSON validation, SHA-256, stats, topological sort, and memory budgeting.
- **Headless Loopback Service (`server.rs`):** Loopback-default HTTP/1.1 JSON API (`serve`) with fail-closed non-loopback auth, rate limiting, and job cancellation.
- **macOS ARM64 Support (`apple_silicon.rs`):** Unified memory accounting, native ARM64 CI builds, and unsigned `AI Orchestra.app` bundle.
- **Six Operating Profiles & Gaming Coexistence (`profile-policy`):** `gaming`, `eco`, `balanced`, `performance`, `deep`, `headless`.
- **CLI Version Reporting:** `orchestra-core --version` and desktop window title `AI Orchestra v0.1.0-alpha`.

### Security & Verification
- **0 RustSec vulnerabilities** across `rust-core` (131 dependencies) and `desktop` (318 dependencies; 2 unmaintained crate warnings `paste` and `ttf-parser` documented).
- **3-Platform CI Green:** `ubuntu-latest`, `windows-latest`, and `macos-latest`.
- **Isolated Bubblewrap Evaluation:** Linux `bwrap --unshare-all` for untrusted code evaluation; Windows and macOS fail closed (`BLOCKED`).

---

## [0.0.1-alpha] — 2026-12-17 (Preserved Pre-release)

Initial public alpha release with Rust runtime (`orchestra-core`), adaptive scheduler, hybrid VRAM+RAM MoE offload planner, SQLite WAL checkpoints, advisory optimizer, and Material 3 desktop prototype.
