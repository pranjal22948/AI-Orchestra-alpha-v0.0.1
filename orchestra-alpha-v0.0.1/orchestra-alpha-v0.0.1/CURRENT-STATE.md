<!-- SPDX-License-Identifier: Apache-2.0 -->

# AI Orchestra 2.0 — Current State (Phase A audit snapshot)

Snapshot date: 2026-12-22. Branch: `orchestra-2.0-dev` (based on `origin/generation-xx-xxi` at `0fd3834`, one commit ahead of tag `v0.1.0-alpha` at `0d6f423`).

This document describes what actually exists and what was actually verified. Historical release documents for `v0.1.0-alpha` remain in place as evidence and were not rewritten.

## 1. Repository layout

- The canonical project tree is the nested `orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/` directory inside the Git checkout.
- Rust workspace crates: `rust-core/` (`orchestra-core` CLI/runtime, 22 historical modules + 4 new modules) and `desktop/` (`ai-orchestra-desktop`, `eframe`/`egui` 0.31).
- Python runtime and validation scripts remain at the project root (`orchestra.py`, `adaptive.py`, `monitor.py`, `validate_release.py`, `benchmark_*.py`, `windows_sandbox.py`, `tests/`).
- CI lives in the repository-level `.github/workflows/rust-ci.yml`; a historical nested `.github/workflows/validate.yml` is unchanged.
- New 2.0 tracking documents live at the project root: `PROGRESS.md`, `NEXT-TASKS.md`, `BLOCKERS.md`, `DECISIONS.md`, `TEST-RESULTS.md`, `SECURITY-STATUS.md`, `RESOURCE-USAGE.json`, `FEATURE-MATURITY.csv`, `DEVELOPMENT-BACKLOG.md`, `CURRENT-STATE.md`, `ARCHITECTURE-AUDIT.md`, plus a 2.0 addendum in `SECURITY-AUDIT.md`.

## 2. Version and identity

- `rust-core` and `desktop` crate versions were bumped from `0.1.0-alpha` to `2.0.0-alpha.1` together with their `Cargo.lock` root package entries. This is a development prerelease identifier, not a production release.
- The desktop window title already used `env!("CARGO_PKG_VERSION")`; the sidebar's hardcoded "Generation II" label was replaced with the package version.
- Historical documents (`README.md`, `NOTICE`, `RELEASE-STATUS.md`, `KNOWN-LIMITATIONS.md`, prior changelog entries) still describe the `v0.1.0-alpha` / "Generation II" era and are preserved verbatim; `CHANGELOG.md` and `SECURITY-AUDIT.md` received new, clearly separated 2.0 sections at the top.

## 3. Environment used for verification

| Item | Observed state |
|---|---|
| Host | Windows, PowerShell; native `cargo`/`rustc` not on PATH |
| Rust build/test | WSL Ubuntu, `rustc 1.89.0`, `cargo 1.89.0`, offline registry cache, `CARGO_TARGET_DIR=$HOME/orchestra2-target` |
| Rust formatting | `cargo fmt` run on a writable copy under the WSL home directory and copied back (the `/mnt/d` checkout is not writable from WSL) |
| Python | Windows Python 3.12 |
| OpenCode | Local CLI detected (`opencode v2.6.6`); `serve` exposes an authenticated OpenAPI document at `/openapi.json` and `/api/info` behind HTTP Basic (`opencode:<password>`) |
| Local inference | No Ollama / llama.cpp server listening on loopback during the audit |
| Web search | `websearch` provider unavailable (HTTP 402, payment required); primary sources were read via `webfetch` against GitHub APIs/raw files |

## 4. Test baseline and current results

| Suite | Baseline (before this iteration) | Current |
|---|---|---|
| Rust `cargo test --locked --offline` | 76 passed, 0 failed | **93 passed, 0 failed** |
| Python `python -m unittest discover -s tests` | 76 tests, OK (skipped=1) | 76 tests, OK (skipped=1) |
| `cargo clippy --all-targets --locked --offline -- -D warnings` | clean | clean |
| `cargo fmt --check` | clean | clean |
| Desktop `cargo test` | historically verified on CI, not runnable offline in WSL (GUI crates/system libraries absent) | see `TEST-RESULTS.md` for the result of the online attempt |
| Native Windows Rust build | blocked (no `cargo`/`rustc`) | blocked |

The single skipped Python test is the Linux Bubblewrap sandbox test, which cannot run on Windows.

## 5. What exists today (2.0 implementation status)

| Capability | Status | Where |
|---|---|---|
| Shield policy evaluation (`allow` / `ask` / `deny`, first-match-wins, path traversal normalization, secret-path and destructive-command denials) | Implemented, unit-tested, CLI smoke-tested | `rust-core/src/shield.rs`, `shield` CLI |
| Shield tamper-evident audit log (SHA-256 hash chain, locked append, verify) | Implemented, unit-tested, CLI smoke-tested | `shield.rs`, `shield evaluate --audit`, `shield audit-verify` |
| Verified Experience Engine (SQLite, independent-verifier enforcement, hash chain, similarity retrieval over verified successes only) | Implemented, unit-tested, CLI smoke-tested | `rust-core/src/vex.rs`, `vex` CLI |
| Hardware-Aware Governor planning (resource guard, cascade fast path, routing plan, profile-scaled budgets, concurrency, fail-closed block reasons) | Implemented, unit-tested, CLI smoke-tested with simulated profiles | `rust-core/src/governor.rs`, `governor-plan` CLI |
| External adapter discovery (OpenCode, NVIDIA NOCA, NVIDIA OpenShell, Colab MCP, Ollama, OpenAI-compatible local endpoints) | Implemented, unit-tested with loopback stubs; **discovery only, no end-to-end integration** | `rust-core/src/adapters.rs`, `adapters status` CLI |
| `constrain-plan` named-flag form | Implemented, CLI smoke-tested | `rust-core/src/main.rs` |
| Desktop stabilization (version label, binary discovery candidates + `ORCHESTRA_CORE_BIN`, bounded stderr/exit diagnostics, correct `constrain-plan` arguments, Governor/Adapter/VEX buttons) | Code changed, **desktop compile/tests not yet confirmed in this environment** | `desktop/src/main.rs` |
| CI branch coverage for `orchestra-2.0-dev` and 2.0 CLI smoke step | Workflow edited, **not yet executed on GitHub Actions** | `.github/workflows/rust-ci.yml` |

### Maturity label legend (used in `FEATURE-MATURITY.csv`)

- `VERIFIED_LOCAL` — executed and passed in this development environment with tests and/or CLI smoke evidence recorded in `TEST-RESULTS.md`.
- `VERIFIED_HISTORICAL` — verified in earlier preserved CI/release evidence; the current iteration only re-ran it where stated (for example the 93-test Rust suite still includes these modules).
- `IMPLEMENTED_UNVERIFIED` — code exists but could not be compiled/run in this environment.
- `EXPERIMENTAL` — implemented with deliberate limits (discovery-only, simulated, or advisory); limits are stated in the notes.
- `BLOCKED` — cannot be validated until an external prerequisite exists.
- `PLANNED` — not implemented yet.

## 6. Explicit non-claims

- No real LLM inference was performed; no model quality or performance claim is made.
- No NVIDIA NOCA, NVIDIA OpenShell or Colab MCP installation was performed or verified; no end-to-end computer-use task ran.
- Shield is a decision/audit layer, not OS sandboxing. VEX is tamper-evident, not tamper-proof.
- Desktop GUI rendering, interactive click-through, native Windows builds and physical RTX 5080 / Apple Silicon validation remain blocked or unverified as recorded in `BLOCKERS.md`.
- Azure for Students and Microsoft Copilot Studio were not used; access is unconfirmed and they remain out of scope until confirmed.

## 7. Exact next task

Compile and test the desktop crate in an environment with its GUI dependencies (`cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `cargo build --release --locked` under `desktop/`), fix any compile diagnostics from the stabilization edits, and record the result in `TEST-RESULTS.md`. Then continue Phase B with a Shield policy-file sample plus a gated executor design (see `NEXT-TASKS.md`).
