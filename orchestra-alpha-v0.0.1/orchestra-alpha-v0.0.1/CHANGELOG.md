<!-- SPDX-License-Identifier: Apache-2.0 -->

# Changelog — AI Orchestra

## [2.0.0-alpha.1] — 2026-12-22 (Development prerelease, branch `orchestra-2.0-dev`)

Everything below this section is the preserved `v0.1.0-alpha` history and was not modified.

### Added
- **Shield authorization layer (`rust-core/src/shield.rs`, `orchestra-core shield`):** ordered first-match-wins `allow`/`ask`/`deny` policy evaluation with fail-closed default deny, lexical path/URL/shell normalization, credential-path and destructive-command denials, and a locked SHA-256 hash-chained JSONL audit log (`shield evaluate`, `shield audit-verify`, `shield default-policy`). Decision/audit layer only — not an OS sandbox.
- **Verified Experience Engine (`rust-core/src/vex.rs`, `orchestra-core vex`):** SQLite experience store with hash chain; `verified_success` requires an independent verifier and evidence (self-claim verifiers rejected); similarity retrieval (`add`, `list`, `recommend`, `stats`, `verify`) reuses verified successes only.
- **Hardware-Aware Governor planner (`rust-core/src/governor.rs`, `orchestra-core governor-plan`):** combines the existing resource guard, deterministic cascade and routing plan with eco/balanced/performance/deep profiles, explicit admission/block reasons, execution mode, concurrency and budgets; always reports `measured: false` and never launches inference.
- **External adapter discovery (`rust-core/src/adapters.rs`, `orchestra-core adapters status`):** loopback-only probes for OpenCode HTTP API, Ollama and OpenAI-compatible local endpoints plus presence/config checks for NVIDIA NOCA, OpenShell and Colab MCP; `verified_end_to_end` is always `false`.
- **`constrain-plan` named-flag form** (`--profile NAME --topology ... --layers ... --per-layer ... --base ... --kv ... [--actual-vram ...]`) alongside the existing positional form.
- Phase A and 2.0 tracking documents: `CURRENT-STATE.md`, `ARCHITECTURE-AUDIT.md`, `FEATURE-MATURITY.csv`, `DEVELOPMENT-BACKLOG.md`, `TEST-RESULTS.md`, `PROGRESS.md`, `NEXT-TASKS.md`, `BLOCKERS.md`, `DECISIONS.md`, `SECURITY-STATUS.md`, `RESOURCE-USAGE.json`, plus a dated 2.0 addendum in `SECURITY-AUDIT.md`.
- Desktop advisory buttons for Governor (live hardware), Adapter Status (no probe) and VEX Statistics.
- CI: `orchestra-2.0-dev` branch triggers and a Linux CLI smoke step for the 2.0 commands (not yet executed on GitHub Actions at the time of writing).

### Changed
- Crate identity bumped to `2.0.0-alpha.1` (`rust-core`, `desktop` manifests and `Cargo.lock` root entries); desktop sidebar shows `CARGO_PKG_VERSION` instead of hardcoded "Generation II".
- Desktop "RTX 5080 Constrained Plan" button now calls `constrain-plan` with the CLI-supported named flags (previously could never succeed); CLI flags and profile name corrected together.
- Desktop `core_path` adds candidates `ORCHESTRA_CORE_BIN`, `target/release`, `bin/` and the executable directory; missing binaries and non-zero exits now report path, exit code and bounded stderr/stdout instead of one generic message.
- macOS CI bundle plist version updated to `2.0.0-alpha.1`.

### Verification
- `rust-core`: `cargo test --locked --offline` → 93 passed, 0 failed; `cargo clippy --all-targets --locked --offline -- -D warnings` clean; `cargo fmt --check` clean; debug and release builds succeeded; CLI smoke tests passed (see `TEST-RESULTS.md`).
- `desktop`: `cargo test --locked` → 8 passed, 0 failed; `cargo clippy --all-targets --locked -- -D warnings` clean; `cargo fmt --check` clean; release build succeeded in WSL (GUI crates fetched online).
- Python: `python -m unittest discover -s tests` → 76 tests OK (skipped=1, Linux Bubblewrap only).

### Not included / not claimed
- No real LLM inference or multi-model comparison; no end-to-end NVIDIA NOCA / OpenShell / Colab MCP tasks; no interactive GUI evidence; no native Windows rebuild; no local `cargo-audit` re-run; no Azure for Students or Copilot Studio use. See `BLOCKERS.md`.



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
