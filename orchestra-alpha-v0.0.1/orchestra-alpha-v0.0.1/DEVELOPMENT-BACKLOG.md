<!-- SPDX-License-Identifier: Apache-2.0 -->

# AI Orchestra 2.0 — Development Backlog

Status legend: `DONE` (implemented and verified as stated), `PARTIAL`, `TODO`, `BLOCKED`. Maturity labels are defined in `CURRENT-STATE.md`.

## Phase A — Audit, baseline, stabilization (this iteration)

| ID | Item | Status | Evidence / note |
|---|---|---|---|
| A-1 | Baseline inventory and test runs (Rust 76, Python 76/skipped=1) | DONE | `TEST-RESULTS.md` |
| A-2 | Phase A documents: `CURRENT-STATE.md`, `ARCHITECTURE-AUDIT.md`, `FEATURE-MATURITY.csv`, `DEVELOPMENT-BACKLOG.md`, `SECURITY-AUDIT.md` addendum | DONE | Project root |
| A-3 | Tracking files: progress, next tasks, blockers, decisions, test results, security status, resource usage, changelog | DONE | Project root |
| A-4 | Desktop CLI contract bug (`constrain-plan` args/profile path) fixed on both sides | DONE | CLI flag form smoke-tested; desktop tests pass |
| A-5 | Version identity unified to `2.0.0-alpha.1`; desktop hardcoded label removed | DONE | Cargo manifests/locks, desktop sidebar |
| A-6 | Desktop core discovery candidates + `ORCHESTRA_CORE_BIN` + bounded error reporting | DONE | Desktop unit tests pass |
| A-7 | CI: add `orchestra-2.0-dev` triggers and 2.0 CLI smoke step | PARTIAL | Workflow edited, not yet run on GitHub Actions |
| A-8 | Native Windows Rust build/test | BLOCKED | No native toolchain; WSL Ubuntu used |
| A-9 | Re-run `cargo-audit` for new dependency state | BLOCKED | No new dependencies added; `cargo-audit` not available offline; historical audit preserved |

## Phase B — Shield enforcement and policy operations (next)

| ID | Item | Status | Acceptance evidence required |
|---|---|---|---|
| B-1 | Ship `config/shield-policy.example.json` mirroring the built-in policy and a `shield lint` check (warn on allow rules shadowed by earlier rules / catch-all allows) | TODO | Unit tests for lint findings; README snippet |
| B-2 | Approval workflow for `ask` decisions: `shield evaluate --require-approval` returns a single-use approval token recorded in the audit chain; a later `shield authorize` verifies it | TODO | Tests: token reuse rejected, expiry, tampered token rejected |
| B-3 | `shield exec` gated runner: evaluate action/resource, refuse unless `allow` or a valid approval token, then spawn literal argv (never a shell) with stdout/stderr bounded and outcome appended to audit | TODO | Loopback/child-process tests with harmless commands; deny path spawns nothing |
| B-4 | Optional policy lint in `Policy::from_json` path via separate `lint_policy` (do not break existing custom policies silently) | TODO | Tests for ordering hazards |
| B-5 | CLI contract tests that invoke the built `orchestra-core` binary (shield/vex/governor/adapters/constrain-plan) from Rust integration tests | TODO | `tests/` or `#[test]` spawning `CARGO_BIN_EXE_orchestra-core` |
| B-6 | Document trust model + limitations for Shield in `SECURITY-STATUS.md` and user docs | PARTIAL | Section exists; add usage examples |

## Phase C — Verified Experience Engine hardening

| ID | Item | Status | Acceptance evidence required |
|---|---|---|---|
| C-1 | Retention/compaction command (`vex prune --older-than-days N --keep-verified`) that rebuilds the hash chain and reports what was removed | TODO | Unit tests verifying chain validity after prune and no removal of verified rows when `--keep-verified` |
| C-2 | External anchoring of chain heads (export signed/hashed checkpoint to a separate file or append-only log) | TODO | Tamper test: truncating DB detected via anchor mismatch |
| C-3 | Redaction rules for task/evidence text (deny-list patterns for keys/tokens before insert) + max DB size guard | TODO | Tests with synthetic secrets rejected/redacted |
| C-4 | Split `main.rs` into `cli.rs`, `transport.rs`, `pipeline.rs` modules without changing CLI behaviour | TODO | All existing tests still pass; main.rs < ~40 KB |
| C-5 | Record verifier exit codes/commands as structured evidence (not only free text) | TODO | Schema migration with backward-compatible verify |

## Phase D — Governor and multi-model orchestration

| ID | Item | Status | Acceptance evidence required |
|---|---|---|---|
| D-1 | Model registry input for Governor (choose among explicitly configured, present local models only; no fabricated names) | TODO | JSON input schema + tests with simulated model catalog |
| D-2 | Evidence-backed multi-model comparison: route classes to models using VEX verified outcomes and recorded token/latency, with minimum sample size | TODO | Offline tests on synthetic VEX DB; no claims without samples |
| D-3 | Wire Governor admission into `run`/service path behind an explicit flag, preserving current behavior by default | TODO | Existing tests unchanged; new flag tests |
| D-4 | Budget enforcement feedback loop: record actual tokens/latency into VEX only after verification | TODO | Requires live/mock harness with verification proof |
| D-5 | Document Governor profile table (eco/balanced/performance/deep) in `ADAPTIVE.md` or a new `GOVERNOR.md` | TODO | Docs match tests |

## Phase E — External adapters (OpenCode, NOCA, OpenShell, Colab MCP)

| ID | Item | Status | Acceptance evidence required |
|---|---|---|---|
| E-1 | OpenCode: documented HTTP client for session create/prompt/status using `/api/session` etc., Basic auth via env only; approval-gated tool use | TODO | Loopback mock server tests (401, 200, abort); no real credential logging |
| E-2 | OpenCode: map OpenCode permission/agent responses into Shield audit entries and VEX outcomes after independent verification | TODO | Integration test with mock server |
| E-3 | NVIDIA NOCA: install in an authorized disposable environment, record exact version/commit, verify one bounded task in an isolated target | BLOCKED (prerequisite) / TODO | Installation transcript + task evidence; no secrets in logs |
| E-4 | NVIDIA OpenShell: identify official package/release for the current repo, verify sandbox create/exec/delete with a harmless command | BLOCKED (prerequisite) / TODO | Version + command evidence |
| E-5 | Colab MCP: document uvx setup in an example OpenCode config (not enabled by default), verify browser handshake manually | TODO | Manual setup report; adapter status then reports configured |
| E-6 | Adapter status: optional `--json-schema-version` envelope and per-adapter maturity field | TODO | Tests |

## Phase F — Desktop productization

| ID | Item | Status | Acceptance evidence required |
|---|---|---|---|
| F-1 | Add "Trust & Evidence" tab (Shield evaluate input, VEX list/recommend) using the now-tested CLI contracts | TODO | Desktop tests + GUI screenshot on a real desktop session |
| F-2 | Move advisory subprocess calls off the UI thread via the existing mpsc channel pattern | TODO | Test that a slow command does not block `update` |
| F-3 | Replace `extract_json_u64` key scanning with a minimal dependency-free JSON number extractor that handles nested/escaped strings, or add `serde_json` to desktop | TODO | Unit tests for malformed/reordered JSON |
| F-4 | Show explicit backend/core diagnostics panel (binary path, version, missing-dependency guidance) | PARTIAL | Discovery + error strings exist; dedicated panel TODO |
| F-5 | Automated GUI click-through test (e.g. egui test harness) | BLOCKED / TODO | Screenshot/assertion evidence |
| F-6 | Native Windows desktop rebuild and run verification | BLOCKED | Requires Windows Rust toolchain |

## Phase G — Packaging, installer, release integrity

| ID | Item | Status | Acceptance evidence required |
|---|---|---|---|
| G-1 | Update `install.ps1`/`install.sh` messaging and checks for 2.0 binary version (`orchestra-core version` starts with `2.0.0-alpha.1`) | TODO | Dry-run output + PowerShell syntax check |
| G-2 | Regenerate `SBOM.cyclonedx.json` / `MANIFEST.sha256` for the 2.0 tree at release time | TODO | Reproducible generation script + diff review |
| G-3 | Decide whether `NOTICE` stays historical or gains a 2.0 line (legal review) | TODO | Decision recorded in `DECISIONS.md` |
| G-4 | Windows code-signing / macOS notarization | BLOCKED | Certificates/accounts not available |

## Phase H — Security verification

| ID | Item | Status | Acceptance evidence required |
|---|---|---|---|
| H-1 | `cargo-audit` JSON run on both lockfiles after 2.0 dependencies settle | TODO / BLOCKED offline | `validation-ci/rustsec-audit.json` style artifact |
| H-2 | Threat model doc for computer-use actions (filesystem, shell, desktop, network, MCP) with abuse cases for Shield rules | TODO | Reviewed markdown |
| H-3 | Fuzz/property tests for policy normalization (path traversal, unicode, Windows device paths `\\?\`, UNC) | TODO | Proptest-style deterministic cases in `shield.rs` |
| H-4 | Validate VEX/audit handling under concurrent writers (SQLite busy timeout, audit lock contention) | TODO | Multi-thread/process test |

## Phase I — Performance and resource measurement

| ID | Item | Status | Acceptance evidence required |
|---|---|---|---|
| I-1 | Size/latency benchmark of new CLI commands (startup overhead, SQLite insert/verify) | TODO | `benchmark_compare.py` extension or dedicated script with actual outputs |
| I-2 | Measure memory footprint of Governor/VEX on representative hardware | TODO | Recorded RSS in `TEST-RESULTS.md` |
| I-3 | Re-run historical comparative benchmarks after changes to confirm no regression | TODO | Same harness, both versions |

## Phase J — Release readiness and docs

| ID | Item | Status | Acceptance evidence required |
|---|---|---|---|
| J-1 | Promote maturity only when evidence exists; update `FEATURE-MATURITY.csv` with evidence IDs | TODO (ongoing) | Each upgrade cites test/smoke evidence |
| J-2 | User-facing 2.0 documentation: quickstart for Shield/Governor/VEX/adapters | TODO | Docs + commands verified |
| J-3 | Release notes and `v2.0.0-alpha.1` tag checklist | TODO | `RELEASE-STATUS-2.0.md` |
| J-4 | Preserve all historical v0.1.0-alpha evidence and binaries | DONE (ongoing rule) | No historical docs deleted; addenda only |
