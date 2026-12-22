<!-- SPDX-License-Identifier: Apache-2.0 -->

# Changelog — AI Orchestra

## [2.0.0-alpha.1] — 2026-12-22 (Development prerelease, branch `orchestra-2.0-dev`)

Everything below this section is the preserved `v0.1.0-alpha` history and was not modified.

### Iteration 2 — Enforcement and live integration (2026-12-22, same version `2.0.0-alpha.1`)

#### Added
- **Shield enforcement (`rust-core/src/enforce.rs`, `shield approve` / `shield exec`):** single-use, short-TTL SQLite-backed approval tokens bound to exact literal argv + policy hash (stored hashed only); fail-closed gated literal-argv runner (no shell) with deny/ask-without-token spawning nothing, interpreter/shebang/script-wrapper escalation to approval, absolute-program resolution, stripped injection env vars, timeout + kill, bounded output with redaction. Audit chain gained backward-compatible optional hashed `event`/`outcome`/`detail` fields and redaction; policy loading hardened (size/rule/field limits, unknown-key and action-pattern validation, control-char rejection); Windows device/UNC/ADS/trailing-dot-space normalization and case-insensitive fs matching.
- **VEX lifecycle and safety (`vex`):** `quarantine`, `delete` (re-chains remaining rows), `expire`; status columns migrated backward-compatibly; `recommend` refuses chain-invalid stores and returns advisory-only matches with provenance; task/evidence redaction; expanded self-claim verifier rejection. 2 new tests.
- **OpenCode HTTP adapter (`adapters opencode create|prompt|interrupt|get|messages|delete`):** documented v2.6 loopback routes, env-only Basic auth, strict `ses...` id validation, bounded responses, auth errors without credential leakage. 3 mock-server tests.
- **MCP stdio client (`rust-core/src/mcp.rs`, `mcp probe` / `mcp call`):** JSON-RPC 2.0 newline transport over an explicitly absolute server command (no PATH lookup, no shell), handshake, `tools/list`, advertised-only `tools/call`, timeout/kill, 1 MiB line cap. 3 mock-server tests.
- **Governor execution (`governor-run`):** executes deterministic zero-LLM tasks with recompute verification, refuses model-backed execution fail-closed, records VEX only when verified with an independent `--verifier`. 2 new tests.

#### Verification (Iteration 2)
- `rust-core`: `cargo test --locked --offline` → **111 passed, 0 failed**; clippy `-D warnings` and `cargo fmt --check` clean; debug build succeeded; release build succeeded (12.10 s, `orchestra-core 2.0.0-alpha.1`); new CLI smokes passed (see `TEST-RESULTS.md` section 7).
- OpenCode 2.6.6 loopback contract checked with Python urllib (create/get/messages/delete, 401 without or with wrong auth); Rust adapter live binary check blocked by WSL↔Windows loopback limitation (BLOCKERS B-14).
- Re-run on final tree: desktop `cargo test --locked` → 8 passed; Python suite → 76 tests OK (skipped=1). Desktop clippy/fmt/release build and `cargo-audit` were **not** re-run in Iteration 2 (BLOCKERS B-13).

#### Not claimed (Iteration 2)
- Shield literal-argv runner is **not a sandbox**; approved interpreters run unrestricted, children can escape policy, no OS isolation. Audit/VEX chains are tamper-evident only. No live Colab MCP, no real LLM prompt/completion, no NOCA/OpenShell work, no desktop panel work, no Windows packaging/CI.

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
