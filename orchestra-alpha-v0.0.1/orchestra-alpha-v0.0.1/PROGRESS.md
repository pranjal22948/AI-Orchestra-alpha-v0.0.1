<!-- SPDX-License-Identifier: Apache-2.0 -->

# AI Orchestra 2.0 — Progress Log

Branch: `orchestra-2.0-dev` (from `0fd3834`, one commit past tag `v0.1.0-alpha` at `0d6f423`).
Canonical checkout: `D:\AI-Orchestra-Dev\workspace\AI-Orchestra`, nested project root `orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/`.
The unversioned byte-copy at `D:\AI-Orchestra-Windows-Test` was left untouched.

## Iteration 1 — 2026-12-22 (Phase A: audit, baseline, first 2.0 slice)

### Done

- Baseline recorded before edits: Rust core `76 passed; 0 failed`; Python `76 tests OK (skipped=1)`.
- Investigated external sources through primary pages (GitHub API/raw): `ai-openshell/openshell` (Apache-2.0), `NVIDIA/NOCA` (Apache-2.0), `googlecolab/colab-mcp` (`uvx git+https://github.com/googlecolab/colab-mcp`), OpenCode server HTTP API (`/api/info`, `/api/openapi.json`, Basic auth; 401 without credentials). Web search provider was unavailable (HTTP 402), so no search-engine results were cited.
- Added four modules to `rust-core`:
  - `shield.rs` — ordered first-match-wins policy engine (`allow`/`ask`/`deny`, default deny), lexical path/URL/shell normalization, credential-path and destructive-command denials, SHA-256 hash-chained locked JSONL audit log with verification. 5 unit tests.
  - `vex.rs` — SQLite Verified Experience Engine with hash chain; `verified_success` requires a non-empty independent verifier and evidence; self-claim verifiers rejected; similarity retrieval (token Jaccard ≥ 0.5 or exact task hash) over verified successes only. 3 unit tests.
  - `governor.rs` — hardware-aware planner combining `resource::evaluate_budget`, `cascade::predict_and_cascade`, `routing::classify_and_plan`; profiles eco/balanced/performance/deep; execution mode selection; fail-closed block reasons; `measured: false` always. 4 unit tests.
  - `adapters.rs` — loopback-only discovery for OpenCode HTTP API, Ollama, OpenAI-compatible local endpoints, plus presence/config checks for NVIDIA NOCA, OpenShell and Colab MCP. `verified_end_to_end` is always `false`. 5 unit tests with loopback `TcpListener` stubs.
- Wired CLI commands in `main.rs`: `shield`, `vex`, `governor-plan`, `adapters`; extended `constrain-plan` with a named-flag form while keeping positional compatibility.
- Fixed a real desktop bug: the "RTX 5080 Constrained Plan" button sent flags the CLI could never accept. CLI now accepts matching flags; desktop button updated.
- Desktop stabilization: "AI Orchestra 2.0" doc/product label, version shown from `CARGO_PKG_VERSION`, crate versions bumped to `2.0.0-alpha.1` (both manifests + both lockfile root entries), `core_path` candidates (`ORCHESTRA_CORE_BIN`, `rust-target/release`, `rust-core/target/release`, `target/release`, `bin/`, exe dir), missing-binary and exit-code/stderr diagnostics, new Governor/Adapter/VEX advisory buttons, one new unit test.
- Ran `cargo fmt` on a writable WSL copy and copied formatted sources back (the `/mnt/d` tree is not writable from WSL).
- Verification actually run:
  - rust-core: `cargo fmt --check` exit 0; `cargo clippy --all-targets --locked --offline -- -D warnings` exit 0; `cargo test --locked --offline` **93 passed, 0 failed**; debug and release builds succeeded; release binary reports `2.0.0-alpha.1`.
  - CLI smoke tests (debug binary): shield allow/deny/audit, vex add/reject-self-claim/recommend/stats/verify, governor-plan deterministic and GPU profiles, adapters `--no-probe` and live probe, `constrain-plan` flag form — all behaved as recorded in `TEST-RESULTS.md`.
  - desktop: `cargo fmt --check` exit 0; `cargo clippy --all-targets --locked -- -D warnings` exit 0; `cargo test --locked` **8 passed, 0 failed**; `cargo build --release --locked` succeeded (GUI crates fetched online from crates.io).
  - Python: `python -m unittest discover -s tests` → 76 tests OK (skipped=1) re-run after edits.
- Wrote Phase A documents: `CURRENT-STATE.md`, `ARCHITECTURE-AUDIT.md`, `FEATURE-MATURITY.csv`, `DEVELOPMENT-BACKLOG.md`, `TEST-RESULTS.md`, plus this file, `NEXT-TASKS.md`, `BLOCKERS.md`, `DECISIONS.md`, `SECURITY-STATUS.md`, `RESOURCE-USAGE.json`; added 2.0 sections to `CHANGELOG.md` and `SECURITY-AUDIT.md` without touching history.
- CI: added `orchestra-2.0-dev` branch triggers, a Linux "CLI smoke tests for 2.0 commands" step after the core build, and updated the macOS bundle plist version to `2.0.0-alpha.1`. Not yet executed on GitHub Actions.

### Not done / remains open

- Phase B–J work in `DEVELOPMENT-BACKLOG.md` (nothing beyond Phase A has been started).
- Push/commit of this iteration is performed as the final step; check `git log -1` on `orchestra-2.0-dev` for the commit hash.
- No real model inference, no external computer-use adapter end-to-end run, no GUI interactive session, no native Windows rebuild, no `cargo-audit` re-run (see `BLOCKERS.md`).

## Iteration template for next sessions

```
## Iteration N — YYYY-MM-DD (Phase X: short title)
### Done (with evidence commands/results)
### Changed maturity labels (feature: old -> new, evidence)
### Not done / blockers
### Exact next task
```
