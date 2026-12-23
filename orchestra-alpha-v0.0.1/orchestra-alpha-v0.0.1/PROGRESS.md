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

## Iteration 2 — 2026-12-22 (Enforcement and live integration)

### Done (with evidence)

- **Shield enforcement (commit `3aeb3ff`)** — new `rust-core/src/enforce.rs` and hardened `shield.rs`:
  - `shield approve [flags] -- PROGRAM [ARGS...]` issues a short-lived, single-use SQLite-backed approval token (default TTL 300 s, clamped 5–3600 s) bound to the SHA-256 of the literal argv, the policy hash, the canonical command text and the approver. Only the token hash is stored and the raw token never enters audit logs.
  - `shield exec [flags] -- PROGRAM [ARGS...]` evaluates the policy first; a `deny` decision (or an invalid/missing `ask` token) returns `executed: false, spawned: false` without resolving or spawning anything. `allow` runs the literal argv directly (`Command::new`, no shell); interpreters, shebang scripts and `.bat/.cmd/.ps1` wrappers require approval or are refused. Relative program paths, PATH-relative entries and non-`.exe` Windows targets are refused; symlink targets are classified for interpreter/shell risk while the symlink path is executed (so `rustc`/`rustup` shims work). Injection env vars (`LD_PRELOAD`, `LD_LIBRARY_PATH`, `DYLD_*`, `PYTHONPATH`, `NODE_OPTIONS`, `PROMPT_COMMAND`, etc.) are stripped. Timeout kills the child; stdout/stderr are bounded (default 64 KiB, max 1 MiB); output previews are redacted. Exit codes: 0 success, 124 timeout, child code on failure, 2 refused/invalid/spawn failure.
  - Audit chain extended with backward-compatible optional hashed `event`, `outcome`, `detail` fields (old logs still verify) plus `redact_sensitive` applied to appended entries; append is `fs2`-locked and corruption-safe on unlock. Policy loading now rejects files over 1 MiB, >4096 rules, fields >1024 chars, unknown keys, invalid action patterns and control characters. Normalization strips Windows device prefixes (`\\?\`, `\\.\`, `//?/`, `//./`), UNC prefixes, per-segment trailing dots/spaces and NTFS ADS streams; filesystem matching is case-insensitive.
  - 9 new unit tests in `enforce.rs` (single-use + argv-substitution binding, expiry/tamper/policy-change, deny-spawns-nothing + canary, interpreter escalation, wrapper/relative/shebang refusal, timeout + output bound, concurrent audit writes + redaction, malformed policies, Windows path normalization/ADS/case) and updated `shield.rs` tests.
- **VEX lifecycle & safety** — `vex.rs`: status lifecycle (`active`/`expired`/`quarantined`) with backward-compatible schema migration; `vex quarantine DB ID --reason R`, `vex delete DB ID` (re-chains remaining rows), `vex expire DB --older-than-secs N [--keep-verified]`; `recommend` refuses a store whose hash chain fails verification (`chain_valid: false`, no matches); `advisory_only: true`, `policy_authority: "shield"` and per-match `provenance` added; task/evidence text redacted via `shield::redact_sensitive` before persistence; self-claim verifier list expanded (`assistant`, `agent`, `ai`, `gpt`, `claude`, `gemini`, self-claim variants). 2 new tests.
- **OpenCode HTTP adapter** — `adapters.rs`: loopback-only client for the documented v2.6 HTTP API (`POST /api/session`, `POST /api/session/{id}/prompt`, `/interrupt`, `GET /api/session/{id}`, `/message`, `DELETE /api/session/{id}`) with `Authorization` from `OPENCODE_SERVER_PASSWORD` or `ORCHESTRA_OPENCODE_AUTH` (never echoed), strict `ses...` session-id validation (path-injection refused), control-char/size validation, bounded responses, 401/403 reported as auth-required without secrets, non-loopback refused before network. CLI: `adapters opencode create|prompt|interrupt|get|messages|delete`. 3 new mock-server tests. Live contract check against real `opencode serve` 2.6.6 on loopback (via Python urllib, not the Rust binary): create 200 `data.id` `ses_...`, get 200, message list 200, delete 204, wrong/no auth 401.
- **MCP stdio client** — new `rust-core/src/mcp.rs`: JSON-RPC 2.0 newline-delimited stdio transport; explicit absolute server command only (bare names never resolved via PATH), no shell, argument/control-char/size validation; `initialize` + `notifications/initialized` handshake; `tools/list`; `tools/call` only for server-advertised tools; per-request timeouts kill the child; 1 MiB line cap; stderr discarded; max skipped notifications bound. CLI: `mcp probe --command ABS [--arg A ...]` and `mcp call ... --tool NAME [--args JSON]`. 3 tests against a Python mock stdio server (handshake, notifications, calls, unknown tool refusal, unresponsive-server timeout/kill). Live Colab MCP (`uvx git+https://github.com/googlecolab/colab-mcp`) not run — `uvx` unavailable.
- **Governor execution** — `governor.rs::run_governor` + CLI `governor-run TASK [--scenario NAME] [--profile P] [--output N] [--reasoning-supported] [--loaded-model M] [--vex DB --verifier V]`: blocked admission executes nothing (exit 2); deterministic zero-LLM tasks recompute the answer and report `verification.method: deterministic-recompute` (exit 0); model-backed tasks are refused (`refused_runtime_unavailable`, exit 2, no inference launched); optional VEX recording only when verified and an independent `--verifier` is supplied (self-claim verifier is rejected by VEX). 2 new tests.
- **Verification run (after all edits):** WSL `cargo fmt --check` exit 0; `cargo clippy --all-targets --locked --offline -- -D warnings` exit 0; `cargo test --locked --offline` **111 passed, 0 failed, 0 ignored** (~5.7 s); debug build succeeded (needed `CARGO_INCREMENTAL=0` once after a transient `rustc` SIGBUS in WSL). CLI smokes: `shield approve`/`exec` (deny canary untouched, ask without token not spawned, approve+run `rustc --version`, replay rejected `token-already-used`, interpreter blocked without token, audit valid 7 entries, token absent from audit), `adapters opencode` against a loopback Python mock, `mcp probe`/`call` against mock stdio server, `governor-run` deterministic + VEX record/list/quarantine/delete/verify, model task refused exit 2.
- **Also re-run after docs/code freeze:** `rust-core` release build succeeded in 12.10 s (`orchestra-core 2.0.0-alpha.1`); desktop `cargo test --locked` **8 passed, 0 failed**; Python suite `Ran 76 tests in 28.803s — OK (skipped=1)`. Desktop clippy/fmt/release build and `cargo-audit` were not re-run (desktop sources unchanged since Iteration 1; audit offline).

### Not done / blockers

- Priority 2 NOCA/OpenShell investigation and Priority 7 desktop panels / off-UI async work were not started this iteration (budget went to enforcement, adapters, MCP, Governor execution, VEX).
- Priority 8 Windows packaging/CI not started; origin is a local WSL repo, so GitHub Actions still cannot be executed (BLOCKERS B-10).
- Live OpenCode prompt/completion not executed (no model quota/paid usage); live Colab MCP not executed (`uvx` missing); no real inference.
- Shield literal-argv runner is **not a sandbox**: allowed non-interpreter programs can still spawn children and access anything the user can; interpreters are approval-gated but an approved interpreter runs unrestricted. Audit chain remains tamper-evident, not tamper-proof; anyone who can write the DB/log can rewrite the chain. Child-process containment is not implemented.

### Exact next task

**Phase B-1/B-4/B-5**: add `config/shield-policy.example.json` + `shield lint` (shadowed allow rules/ordering hazards) and Rust integration tests that spawn the built `orchestra-core` binary for the 2.0 CLI (`shield`, `vex`, `governor-run`, `adapters`, `mcp`), then wire Shield approval into MCP server spawn and desktop panels.

## Iteration 3 — 2026-12-23 (Shield lint, CLI integration tests, opt-in Governor OpenCode path)

### Done (with evidence)

- **Shield policy example & linter (`shield.rs`, `main.rs`, `config/shield-policy.example.json`)**:
  - Generated `config/shield-policy.example.json` verbatim from `orchestra-core shield default-policy` (SHA-256 `910E375103BBD788E353160D9210FFE3D0AEC924B215FA4E2A7707E86C316BFB`), replacing the previous invalid draft.
  - Added `shield lint POLICY` detecting `shadowed_allow` (error), `catch_all_before_specific` (error), and `unreachable_rule` (warning), exiting `2` when invalid. Verified `shield lint config/shield-policy.example.json` → `valid: true, error_count: 0, warning_count: 0, rule_count: 35`.
  - Added unit tests `lint_detects_shadowed_allow_unreachable_and_catchall_hazards` and `example_policy_file_matches_builtin_default`.
- **OpenCode bounded wait polling (`adapters.rs`, `main.rs`)**:
  - Added `opencode_prompt_and_wait` and `--wait-ms N` on `adapters opencode prompt`. Polls `GET /api/session/{id}` + `GET /api/session/{id}/message` up to `wait_ms` (250 ms interval) and returns `completed: false, timed_out: true` honestly on timeout.
- **Opt-in OpenCode backend execution on `governor-run` (`governor.rs`, `main.rs`)**:
  - Added `OpencodeBackend` and `--opencode-url`, `--opencode-provider`, `--opencode-model`, `--wait-ms`, `--timeout-ms`, `--policy`, `--audit`, `--actor` flags on `governor-run`.
  - Default behavior without `--opencode-url` remains strictly fail-closed (`refused_runtime_unavailable`, exit `2`).
  - When `--opencode-url` is provided, Shield evaluates `net.request` against the policy (default allows loopback only, denies metadata endpoints, asks for non-loopback) and audits if `--audit` is set. Only `Effect::Allow` proceeds; `Deny`/`Ask` fail closed (`shield_denied` / `shield_approval_required`).
  - Creates an ephemeral OpenCode session, runs `opencode_prompt_and_wait`, best-effort deletes the session, and honestly sets `verification: { performed: false, verified: false, method: "none" }` so unverified LLM outputs cannot be misrepresented as verified.
- **Rust CLI integration tests (`rust-core/tests/cli_2_0.rs`)**:
  - Added 7 end-to-end tests spawning the built `orchestra-core` binary covering `shield default-policy`/`lint`, `shield evaluate`/`audit-verify` + tampering, single-use `shield approve`/`exec`, `vex add`/`verify` (self-verifier rejection), `governor-run` deterministic + fail-closed LLM refusal, `adapters opencode prompt --wait-ms` completion and honest timeout, and `governor-run --opencode-url` Shield enforcement + unverified honesty against a loopback mock server.
- **Verification run (WSL Ubuntu, `rustc 1.100.1`, `--offline --locked`)**:
  - `cargo build --release --offline --locked`: pass (`8.75s`).
  - `cargo test --offline --locked` unit tests: **`113 passed; 0 failed; 0 ignored`** (`5.53s`).
  - `cargo test --offline --locked --test cli_2_0`: **`7 passed; 0 failed; 0 ignored`** (`1.43s`).
  - Total Rust core tests: **`120 passed; 0 failed; 0 ignored`**.

### Not done / blockers

- Live OpenCode LLM inference was NOT executed (mock loopback server only; no active local model endpoint or paid API call).
- Desktop 2.0 panels and off-UI async wiring, native Windows rebuild, `cargo-audit`, and remote GitHub Actions remain open (`BLOCKERS.md`).

### Exact next task

Run live `governor-run --opencode-url http://127.0.0.1:<port>` against an authorized local model server (e.g. Ollama/OpenCode in WSL) when available, and wire `governor-run`, `shield exec` approval flow, and `adapters opencode` status into `desktop/src/main.rs` off the UI thread.

## Iteration template for next sessions

```
## Iteration N — YYYY-MM-DD (Phase X: short title)
### Done (with evidence commands/results)
### Changed maturity labels (feature: old -> new, evidence)
### Not done / blockers
### Exact next task
```
