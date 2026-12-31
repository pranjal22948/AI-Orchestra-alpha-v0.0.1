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

## Iteration 4 — 2026-12-23 (Functional Desktop 2.0, Async Runner, Compatibility & Packaging Docs)

### Done (with evidence)

- **Storage audit (Windows + WSL)**:
  - `C:` free: **`0.43 GB`** (critical); `D:` free: **`19.67 GB`**.
  - WSL `Ubuntu` VHDX: `D:\WSL\Ubuntu\ext4.vhdx` (`9.58 GB`); WSL `Debian` VHDX: `%LOCALAPPDATA%\wsl\{158b5025-180a-4169-93c2-d5acfda14f0c}` (untouched).
  - WSL Cargo cache `~/.cargo`: `279M`; `~/orch20-target`: `936M`; `~/orchestra2-target`: `487M`; `~/orchestra2-desktop-target`: `1.6G` (all reused offline, zero downloads).
  - Native Windows `uvx.exe` confirmed present at `%USERPROFILE%\AppData\Roaming\Python\Python312\Scripts\uvx.exe`.
- **Upgraded native Rust egui desktop (`desktop/src/state.rs`, `desktop/src/main.rs`)** — zero extra dependencies:
  - Material Design 3 **Dark & Light theme toggle** with distinct tonal palettes.
  - 8-tab navigation rail: **`AI Chat`**, **`Observatory`**, **`Shield Center`**, **`OpenCode`**, **`VEX Experience`**, **`Compute & GPU`**, **`Kernel & Optimizer`**, **`Diagnostics`**.
  - **Asynchronous background execution (`spawn_async_command`)** using `mpsc::channel`, `AtomicBool` cancel flag, timeout, child kill, and 64 KiB bounded output — no blocking subprocess calls on the GUI thread.
  - **AI Chat Workspace**: wired directly to `governor-run` (deterministic zero-LLM + opt-in Shield-gated OpenCode), conversation history, Stop Local Wait button (explicitly distinguished from remote OpenCode session interrupt), and explicit notice that context/reasoning overrides are unavailable on `governor-run`.
  - **Live Agent Observatory**: real reported events only (`Task Submitted`, `Governor Decision`, `Shield Authorization`, `OpenCode Session`, `Outcome`, `Cancelled`, `Timeout`, `Error`); zero invented progress bars or reasoning traces.
  - **Shield Center**: inspect default policy, lint, evaluate action, verify audit chain; strict OS sandbox checkbox explicitly disabled; honest banner that Shield is process authorization, not an OS sandbox.
  - **OpenCode Panel**: endpoint config, status probe, create/get/messages/interrupt/delete session, direct prompt (`--wait-ms`), auth env-var only.
  - **VEX Workspace**: stats, list, verify hash chain, recommend, quarantine, delete, expire unverified; honest banner forbidding auto-promotion of LLM output.
  - **Compute & GPU**: live RAM sparkline, KPI tiles, and honest `vram_display()` that never mislabels non-NVIDIA GPUs as `"CPU-Only"`.
- **OpenCode probe (Windows)**: `opencode v2.6.6` present; ports `4096, 4099, 11434, 8080, 8765` all closed (`False`). No live LLM inference was attempted.
- **Docs added**: `NOCA-OPENSHELL-COMPATIBILITY.md` (Apache-2.0 facts, platform support, security notes, Colab MCP `uvx.exe` clarification) and `WINDOWS-PACKAGING-2.0.md` (reproducible single-commit packaging procedure without overwriting `D:\AI-Orchestra-Windows-Test`).
- **Verification run (WSL Ubuntu, `rustc 1.100.1`, `--offline --locked`)**:
  - Desktop `cargo clippy --all-targets --offline --locked -- -D warnings`: **exit 0** (`3.29s`).
  - Desktop `cargo test --offline --locked`: **`11 passed; 0 failed; 0 ignored`** (`0.07s`).
  - Desktop `cargo build --release --offline --locked`: **exit 0** (`1m 15s`).

### Not done / blockers

- Interactive GUI rendering/click-through & screenshots were not executed (no interactive desktop display test for the WSL-built binary; native Windows `cargo`/`rustc` absent).
- Live OpenCode LLM inference was not run (no local server running on ports `4096/4099/11434/8080`).
- Persistent Colab MCP session/cell-ID extraction, `cargo-audit`, and remote GitHub Actions remain open.

### Exact next task

When an authorized local inference server (or native Windows Rust toolchain) is available: (1) start `opencode serve` on loopback or an Ollama endpoint and run one bounded live task via `governor-run --opencode-url`, and (2) build the native Windows 2.0 release package following `WINDOWS-PACKAGING-2.0.md` on `D:`.

## Iteration 5 — 2026-12-23 (Persistent MCP Notebook Workflow, Remote Compute, Git Workspace, Usage Tracker & Code Blocks)

### Done (with evidence)

- **Stable promotion completed**: PR #3 merged `integration/stable-improvements` (`b43125e`, CI `51373837084` green) into `main` → **`382a64f`** (post-merge CI `51377928296` **SUCCESS** across Ubuntu, Windows, macOS).
- **Orchestra 2.0 cross-platform CI green**: fixed Windows audit lock `os error 33` (`shield.rs`), cross-platform `mcp.rs` test binary, and CI smoke key in **`2b24775`** (CI `51381702895` **SUCCESS** across all 3 OSes). Native Windows 2.0 artifact downloaded & verified at `D:\AI-Orchestra-2.0-Test`.
- **Persistent MCP notebook workflow & automatic cell-ID extraction (`rust-core/src/mcp.rs`, `main.rs`)**:
  - Handles `notifications/tools/list_changed` and auto-refreshes via `refresh_tools_if_changed()`.
  - Added `extract_cell_id()` (supports `cell_id`/`cellId`/`id`, `structuredContent`, `result`, `data`, and JSON-encoded `content[].text`).
  - Added `run_notebook_cell_workflow()` keeping one persistent `McpClient` session across `connect -> tools/list -> create_cell -> extract_cell_id -> execute_cell -> shutdown`.
  - Exposed `mcp notebook-run --command ABS [--arg A ...] --code PY [--create-tool T] [--exec-tool T] [--timeout-ms N]`.
  - Added unit test `extract_cell_id_and_persistent_notebook_workflow`.
- **Desktop Workspace Upgrade (`desktop/src/state.rs`, `desktop/src/main.rs`)** — zero extra crate deps:
  - Expanded navigation rail from 8 to **10 functional tabs**: added **`Remote Compute`** (wired to `mcp probe` & `mcp notebook-run` with explicit absolute command path) and **`Git Workspace`** (async read-only `git status|branch|diff --stat|diff|log`).
  - Added **`UsageTracker`** displaying real request/completed/zero-LLM/blocked/cancelled/error counts and explicitly marking unknown provider token/cost quotas as `Unknown` (never fabricated).
  - Added **fenced Markdown code block rendering (`split_markdown_blocks`)** with per-block **`Copy code`**, **`Copy response`**, **`Regenerate`**, and **`Edit & resend`** controls in AI Chat.
  - Added unit test `usage_tracker_and_markdown_code_blocks_are_accurate`.
- **Format check passed** before push: `CORE_FMT_OK`, `DESKTOP_FMT_OK`.

### Not done / still open

- True SSE/chunked response streaming from OpenCode, multi-agent session manager tab, interactive PTY terminal, persistent multi-session chat storage, cloud–local supervision execution, and NVIDIA NOCA / OpenShell live sandbox testing remain open.
- Live Colab MCP cell execution against a real Google-authorized browser session has not been automated in CI (mock stdio server tested only).

### Exact next task

After the Iteration 5 3-OS GitHub Actions run passes, download the new Windows artifact to `D:\AI-Orchestra-2.0-Iter5-Test` (preserving `D:\AI-Orchestra-2.0-Test`), verify `mcp notebook-run` and the new **Remote Compute** / **Git Workspace** tabs interactively, then implement streaming OpenCode SSE + multi-session chat persistence.

## Iteration 5 Slice 2 & Slice 3 — 2026-12-23 (Colab `newCellId`, Live SSE Transport, Persistent Chat, Enforced Budgets, Agents & Terminal)

### Done (with evidence)

- **Slice 2 (`9a84af4`, 3-OS CI `51391509233` SUCCESS)**:
  - `extract_cell_id()` strictly prioritizes `newCellId` → `cell_id` → `cellId` (bare `id` rejected); optional `--connect-tool` (`open_colab_browser_connection`) refreshes tools before `add_code_cell` / `run_code_cell`.
  - Added `OpencodeSseStreamState` (session-filtered, bounded event-ID dedup) before `mod tests`.
  - Downloaded verified Windows artifact to `D:\AI-Orchestra-2.0-Iter5-Slice2-Test`.
- **Slice 3 (connected user-facing execution)**:
  - **Live HTTP SSE transport (`adapters.rs`, `main.rs`)**: `opencode_stream_session_events()` connects to loopback `GET {base}/api/event` using `reqwest::blocking::Client`, reads chunked/multiline SSE frames incrementally, filters to `session_id`, deduplicates event IDs, prints flushed NDJSON per event via `adapters opencode stream`, and includes a real TCP chunked SSE loopback test (`opencode_live_sse_stream_delivers_incremental_deltas`).
  - **Persistent chat storage (`desktop/src/state.rs`, `desktop/src/main.rs`)**: atomic JSONL persistence (`save_chat_history_jsonl` / `load_chat_history_jsonl` at `<root>/data/chat-history.jsonl`), skips malformed lines cleanly on startup with an Observatory warning, no plaintext credentials.
  - **Enforced request budgets**: `submit_chat()` blocks dispatch when `UsageTracker::budget_exhausted()` is true; added `Cap +5` / `Clear cap` buttons in AI Chat.
  - **12-tab Material 3 workspace**: added **`Agents`** tab (real `governor-run` independent agents with **`MAX_CONCURRENT_AGENTS = 2`**, Start/Retry/Archive, zero recursive spawning) and **`Terminal`** tab (user-controlled command runner with cwd, copy output, honest non-sandbox banner).
  - Added unit test `persistent_chat_store_and_budget_enforcement`.
- **Format check passed** before push: `CORE_FMT_OK`, `DESKTOP_FMT_OK`.

### Not done / still open

- Live Colab MCP cell execution against a real browser-authorized Google session and live OpenCode SSE against a real running `opencode serve` endpoint (mock/loopback tested in CI).
- True PTY interactive terminal (current Terminal tab executes bounded user commands via `cmd.exe /C` or `/bin/sh -c`), multi-conversation rename/switch sidebar, and approval-gated Git write/commit operations remain open.

### Exact next task

After Slice 3 CI passes, download the Windows artifact to `D:\AI-Orchestra-2.0-Iter5-Slice3-Test`, verify persistent chat across restarts + Agents + Terminal interactively, then wire live `adapters opencode stream` incremental rendering into the AI Chat tab.

## Iteration 6 — 2026-12-23 (Live NDJSON SSE Streaming in GUI, Atomic Budget Reservations, Windows-Safe Replace & Computer Use Tab)

### Done (with evidence)

- **Slice 3 verified GREEN**: commit `7368327`, 3-OS CI `51397211770` **SUCCESS** (Ubuntu `8m56s`, macOS `11m31s`, Windows `12m59s`), artifact verified at `D:\AI-Orchestra-2.0-Iter5-Slice3-Test`.
- **Live NDJSON SSE streaming wired into GUI (`desktop/src/state.rs`, `desktop/src/main.rs`)**:
  - Added `StreamEvent` + `spawn_streaming_command()` forwarding stdout lines immediately via `BufRead::read_line`.
  - Added **`Stream Session (SSE)` / `Stop SSE`** controls in OpenCode tab displaying incremental `text_delta` tokens in real time before stream completion.
- **Shared atomic request-budget reservations**:
  - Added `UsageTracker::in_flight`, `try_reserve()`, and `release()` — enforced across **both** `submit_chat()` and `start_agent()` so concurrent agents cannot overshoot `budget_max_requests`.
- **Windows-safe chat file replacement**:
  - Updated `save_chat_history_jsonl()` with `#[cfg(windows)]` existing-file replacement before `rename`, verified by overwriting an existing file in unit tests.
- **13-tab Material 3 workspace**:
  - Added **`Computer Use`** tab displaying honest NVIDIA NOCA / OpenShell status (strict OS isolation explicitly `UNAVAILABLE`, zero simulated screenshots or mouse/keyboard events).
- **Format check passed** before push: `DESKTOP_FMT_OK`.

### Not done / still open

- Live OpenCode SSE against a real running `opencode serve` instance, live Colab MCP cell execution against a real browser-authorized Google session, multi-conversation rename/switch sidebar, true interactive PTY crate evaluation, NOCA/OpenShell live sandbox installation, and hybrid cloud–local supervision remain open.

### Exact next task

After Iteration 6 CI passes, download the Windows artifact to `D:\AI-Orchestra-2.0-Iter6-Test`, verify the new **Computer Use** tab + **Stream Session (SSE)** + atomic budget enforcement, and then implement the multi-conversation sidebar + hybrid cloud–local verification workflow.

## Iteration 7 — 2026-12-24 (Hybrid Supervision, Crash-Safe Persistence, Windows Loopback Fix & Unified Budget Gate)

### Done (with evidence)

- **Iteration 6 verified GREEN**: commit `9fcfc30`, 3-OS CI `51400721150` **SUCCESS** (Ubuntu `6m36s`, macOS `12m45s`, Windows `13m10s`), artifact verified at `D:\AI-Orchestra-2.0-Iter6-Test`.
- **Root-cause fix for Windows loopback flake (`rust-core/tests/cli_2_0.rs`)**: accepted sockets on Windows inherit nonblocking mode from the listener; switched accepted stream back to blocking with a 2 s read timeout, `flush()`, and `shutdown(Shutdown::Write)`.
- **Crash-safe chat persistence (`desktop/src/state.rs`, `desktop/src/main.rs`)**: writes & `sync_all()`s `.jsonl.tmp`, moves existing file to `.jsonl.bak` before swap, rolls back if rename fails, and automatically recovers from `.jsonl.bak` if primary is missing after an interrupted swap (unit-tested).
- **Hybrid cloud–local supervision (`rust-core/src/governor.rs`, `rust-core/src/main.rs`)**:
  - Added `HybridMode` (`local-only`, `cloud-only`, `local-first`, `cloud-supervised-local`, `quality-first`, `efficiency-first`) and `plan_hybrid_supervision()`.
  - Zero-LLM tasks execute locally with 0 escalations; cloud-only refuses without explicit authorization; escalation requires independent verification failure (`--primary-verified false`), explicit `--cloud-authorized`, and `--max-requests >= 2`.
  - Exposed CLI: `governor-hybrid TASK [--mode M] [--scenario NAME] [--max-requests N] [--cloud-authorized] [--primary-verified true|false]`.
- **Unified request-budget enforcement**: extended `UsageTracker::try_reserve()` / `release()` to direct OpenCode **`Send Prompt`** in addition to AI Chat and Agents.
- **Format check passed** before push: `CORE_FMT_OK`, `DESKTOP_FMT_OK`.

### Not done / still open

- Live verification against an actual running `opencode serve` / browser-authorized Colab MCP / NOCA / OpenShell sandbox (no external service active during CI run).
- Multi-conversation sidebar, true interactive PTY, and approval-gated Git write operations remain open.

### Exact next task

After Iteration 7 CI passes, download the Windows artifact to `D:\AI-Orchestra-2.0-Iter7-Test`, verify `governor-hybrid` and live integrations against authorized services, and execute the first matched local-vs-hybrid evaluation.

## Iteration 8 — 2026-12-24 (Real Hybrid Execution Coordinator & Live Adapter Probe)

### Done (with evidence)

- **Iteration 7 verified GREEN**: commit `cadb2a4`, 3-OS CI `51407174261` **SUCCESS** on first attempt across Ubuntu, Windows, and macOS. Artifact verified at `D:\AI-Orchestra-2.0-Iter7-Test` (`Launch-Orchestra-2.0-Iter7.ps1`); native Windows `governor-hybrid` smoke returned `status: "escalate_to_cloud_supervisor"`, `escalate: true`, `requests_planned: 2`.
- **Live Windows adapter probe** (`D:\AI-Orchestra-2.0-Iter7-Test\orchestra-core.exe adapters status`):
  - `opencode`: `available: true` (`opencode v2.6.6`), server NOT running on `127.0.0.1:4099` (`reachable: false`).
  - `uvx`: `available: true` (`uvx 0.14.0 x86_64-pc-windows-msvc`).
  - `ollama` (`11434`), `llama_server` (`8080`), `basalt`, `noca`, `openshell`: NOT running / NOT installed.
- **Real two-tier hybrid execution coordinator (`rust-core/src/governor.rs`, `rust-core/src/main.rs`)**:
  - Added `HybridRunConfig<'a>`, `invoke_shield_gated_opencode()`, and `run_hybrid_supervision()` enforcing `max_requests` directly in the backend before every HTTP dispatch.
  - Checks Shield `net.request` authorization on both primary and supervisor endpoints; never silently escalates to paid/cloud providers; never treats second-model agreement as verification.
  - Wired `governor-hybrid` to `run_hybrid_supervision()` with opt-in flags: `--primary-url`, `--primary-provider`, `--primary-model`, `--supervisor-url`, `--supervisor-provider`, `--supervisor-model`, `--wait-ms`, `--timeout-ms`, `--policy`, `--audit`, `--actor` (without `--primary-url`, preserves fail-closed planning).
  - Added two-server loopback TCP test `hybrid_supervision_executes_primary_and_escalates_within_backend_budget`.
- **Pre-push format check**: `rustfmt --edition 2021 --config skip_children=true` applied in-place to `rust-core/src/governor.rs` and `rust-core/src/main.rs`; SPDX header verified on line 1 of both files.

### Not done / still open

- Live end-to-end inference against a running authenticated `opencode serve` endpoint (no server running during probe).
- Live browser-authorized Google Colab MCP `notebook-run` (`open_colab_browser_connection` + `newCellId`), NVIDIA NOCA computer-use, and OpenShell OS isolation (not installed/authorized).
- Multi-conversation sidebar, true interactive PTY crate, and approval-gated Git write operations remain open.

### Exact next task

After Iteration 8 3-OS GitHub Actions CI passes, download the Windows artifact to `D:\AI-Orchestra-2.0-Iter8-Test` (preserving all previous test folders), smoke-test `governor-hybrid`, and run live OpenCode / Colab MCP validation once those external services are started and authorized.

## Iteration 9 — 2026-12-24 (D: Storage Layout, Volume-Aware Guard, Memory Fabric & Multi-Conversation GUI)

### Done (with evidence)

- **Iteration 8 verified GREEN**: commit `433d96d`, 3-OS CI `51411534714` **SUCCESS** across Ubuntu (`8m51s`), Windows (`11m44s`), and macOS (`13m04s`). Windows artifact verified at `D:\AI-Orchestra-2.0-Iter8-Test`.
- **D: drive storage directory structure created** (zero deletions, zero duplicate copies):
  - `D:\AI-Orchestra-Data\{Chats,VEX,Cache,Logs,Audit,Models,Sessions,Temp,Config,Memory-Fabric}`
  - `D:\AI-Orchestra-Builds`, `D:\AI-Orchestra-Backups` (reused existing `D:\AI-Orchestra-Dev`).
- **New `rust-core/src/storage.rs`** (zero extra crate dependencies):
  - Configurable `StorageConfig` (`ORCHESTRA_DATA_ROOT`, `ORCHESTRA_DEV_ROOT`, `ORCHESTRA_BUILDS_ROOT`, `ORCHESTRA_BACKUPS_ROOT`, JSON atomic save/load via `.tmp` + `sync_all()` + `.bak` rollback).
  - Never silently falls back to `C:` when a configured data root is unavailable.
  - Intelligent **volume-aware resource guard** (`evaluate_volume_guard`) using `fs2::available_space` / `total_space` to inspect the system volume AND actual destination volume independently: blocks everything on critical system-volume floor (`0.15 GiB`), blocks `system_write` below `2.0 GiB`, and allows safe `data_write` / `cache_write` / `remote` operations when target volume has `reserve + required_bytes`.
  - Documented process-local environment override map (`process_env_overrides`) + honest list of tools that may still touch the system volume.
  - CLI: `orchestra-core storage status|init|env|guard --op OP --path P [--required-bytes N]`.
  - Unit tests covering volume differentiation, missing target rejection, config round-trip, init, and bounded directory usage.
- **New `rust-core/src/memory_fabric.rs`** (DeepSeek 3FS-inspired lightweight L3 SSD cache, zero extra crate dependencies):
  - Honest 4-tier architecture (L1 VRAM & L2 RAM remain engine-managed; L3 SSD active bounded store under `Memory-Fabric`; L4 remote disabled).
  - Separate `metadata/index.json` (exclusive `fs2` lock + atomic swap) and `payloads/<sha256>.bin`.
  - Full compatibility key (`model_id`, `model_revision`, `quantization`, `tokenizer_id`, `backend`, `cache_kind`, `context_hash`, `scope`).
  - SHA-256 integrity verification with corruption quarantine, TTL expiration, bounded LRU eviction, explicit delete, and volume-guard check before writes.
  - CLI: `orchestra-core memory-fabric status|evict|verify|delete KEY_HASH|put ...`.
  - Unit tests covering hit/miss, cross-quant/cross-scope isolation, tamper rejection, bounded eviction, and `verify_all`.
- **Desktop 14-tab Material 3 upgrade (`desktop/src/state.rs`, `desktop/src/main.rs`)**:
  - Added **`Storage & Fabric`** tab wired to `storage status|init|env|guard` and `memory-fabric status|verify|evict`.
  - Added **multi-conversation management** in AI Chat (`New / Open`, `Rename`, `Switch`, `Delete Conv`) backed by crash-safe JSONL under `configured_chats_dir()` (`D:\AI-Orchestra-Data\Chats` on Windows when present, or `ORCHESTRA_DATA_ROOT/Chats`).

### Not done / still blocked on external services

- Live OpenCode inference/SSE against a running authenticated `opencode serve`, browser-authorized Colab MCP `notebook-run` (`open_colab_browser_connection` + `newCellId`), NVIDIA NOCA computer use, and OpenShell OS isolation remain blocked without those external services/approvals.
- True interactive PTY crate evaluation and approval-gated Git write operations remain open.

### Exact next task

After Iteration 9 3-OS GitHub Actions CI passes, download the Windows artifact to `D:\AI-Orchestra-2.0-Iter9-Test` (preserving all previous test folders), run `storage status` / `storage init` / `storage guard` / `memory-fabric status` smoke checks, and proceed to live OpenCode/Colab validation when those external services are started and authorized.

## Iteration 10 — 2026-12-24 (Live OpenCode v2.6.6 Contract Fix & Approval-Gated Git Workspace)

### Done (with evidence)

- **Iteration 9 verified GREEN**: commit `36f5655`, 3-OS CI `51419284243` **SUCCESS** across Ubuntu, Windows (`12m30s`), and macOS (`12m54s`). Live Windows package verified at `D:\AI-Orchestra-2.0-Iter9-Test` (`storage init`, `storage guard` blocking `C:` & allowing `D:`/`remote`, `memory-fabric put`/`get`/`verify`/`delete`).
- **Real authenticated loopback `opencode serve` v2.6.6 integration test executed** (ephemeral random `OPENCODE_SERVER_PASSWORD`, loopback `127.0.0.1:4099`, `TEMP`/`TMP` on `D:`):
  - `opencode.cmd models` confirmed real configured providers (including `groq/openai/gpt-oss-20b`, `github-copilot/*`, `openai/*`, `ollama/qwen3:gpu-8960`, `colab/devstral-small-2-24b`).
  - Unauthenticated `adapters opencode create` correctly failed (`HTTP 401`, `UNAUTH_EXIT=1`).
  - Authenticated `session.create` (`ses_d5b8ef53effeDPhBt0N5Zy5k79`), `session.prompt`, and `session.delete` (`HTTP 204`) all returned real HTTP `200`/`204`.
  - Shield-gated `governor-run --opencode-url http://127.0.0.1:4099` wrote hash-chained audit record `D:\AI-Orchestra-Data\Audit\iter10-live-opencode.jsonl` (`rule_id: "allow-loopback-ipv4"`).
  - **Real v2.6.6 schema bugs discovered & fixed in `rust-core/src/adapters.rs`**:
    1. `GET /api/session/{id}` reports busy state via `data.time.busy` (no `data.status` field).
    2. `GET /api/session/{id}/message` returns newest-first messages with `type: "assistant"` and `content: [{type:"text", text:"..."}]` (not `role: "assistant"` / `parts`).
    3. Provider failures appear under `retry.error.message` (now surfaced as `provider_error`, marking `completed: false` honestly).
    4. Forwarded real `tokens` and `cost` fields from `GET /api/session/{id}`.
- **Approval-gated Git operations added in existing `Git Workspace` tab** (`desktop/src/main.rs`, zero new tabs):
  - Individual **`File Diff`**, **`Stage File`**, **`Unstage File`**.
  - **`Commit Staged`** requires an explicit **`Approve local commit`** checkbox that resets after every commit (remote pushes, merges, and destructive ops remain blocked).
  - **`Create Branch`** (`git checkout -b`).

### Not done / requires owner action

- **OpenCode live model reply**: `opencode serve` defaulted to `colab/devstral-small-2-24b` (unreachable `ECONNREFUSED` when no Colab backend is running). Owner should select a live reachable provider/model in OpenCode config (or start Ollama / Colab tunnel) to complete an end-to-end non-error assistant completion.
- **Colab MCP live cell execution**: `uvx 0.14.0` is verified present; requires interactive browser authorization (`open_colab_browser_connection`).
- **NVIDIA NOCA & OpenShell OS isolation**: Not installed/authorized on this host (Shield remains process authorization, **not** an OS sandbox; Strict Mode remains disabled).
- **Still open**: true interactive PTY crate, native `llama.cpp` KV-cache backend hook, and matched multi-model live evaluation pilot.

### Exact next task

After Iteration 10 3-OS GitHub Actions CI passes, download the Windows artifact to `D:\AI-Orchestra-2.0-Iter10-Test`, re-run the live `opencode serve` v2.6.6 test to confirm `provider_error` / `session_status` / `tokens` extraction on real responses, and test `File Diff`/`Stage`/`Unstage` in the Git Workspace tab.

## Iteration 11 — 2026-12-24 (First Live Shield-Gated Single-Model & Two-Model Hybrid Execution!)

### Done (with evidence)

- **Iteration 10 verified GREEN**: commit `9d1c2c5`, 3-OS CI `51423104363` **SUCCESS** (`ubuntu 9m14s`, `windows 13m15s`, `macos 13m4s`). Package verified at `D:\AI-Orchestra-2.0-Iter10-Test`.
- **Audited every stored OpenCode provider live (`opencode.cmd auth list` + `run`)**:
  - `opencode/deepseek-v4.1-flash-free`: **LIVE OK (`EXIT=0`)**.
  - `opencode/mimo-v2.6-flash-free`: **LIVE OK (`EXIT=0`)**.
  - `groq/openai/gpt-oss-20b`: `Error: Invalid API Key` (`EXIT=1`).
  - `github-copilot/claude-haiku-4.5`: `Error: You have exceeded your monthly quota` (`EXIT=1`).
  - `github-copilot/gpt-5.4-mini` & `github-copilot/auto`: `Model unavailable` (`EXIT=1`).
  - `openai/gpt-5.4-mini`: misconfigured Groq key in OpenAI slot (`EXIT=1`).
- **FIRST LIVE Shield-gated `governor-run` through `orchestra-core.exe`** (loopback `127.0.0.1:4099`, ephemeral password, `opencode/deepseek-v4.1-flash-free`):
  - Returned real assistant output: **`"answer": "VERIFIED"`**.
  - Session created (`ses_d58c9ffd7ffeuTPj3mQaqqx2Kk`) and deleted (`"session_deleted": true`).
  - Shield audit seq 1 logged to `D:\AI-Orchestra-Data\Audit\iter11-live-success.jsonl` (`rule_id: "allow-loopback-ipv4"`).
- **FIRST LIVE two-model `governor-hybrid` execution** (`deepseek-v4.1-flash-free` → `mimo-v2.6-flash-free`, `max_requests: 2`, `HYBRID_EXIT=0`, `61,529 ms`):
  - `"escalated": true`, `"requests_used": 2`, both sessions deleted, hash-chained Shield audit seq 2 & seq 3.
  - Primary returned real explanation; supervisor returned real tightened correction.
  - Verification honestly stayed `"performed": false, "verified": false` (second-model agreement is never treated as independent verification).
- **Completion-detection fix (`rust-core/src/adapters.rs`)**: OpenCode v2.6.6 keeps `data.time.busy` populated even after emitting final assistant text, causing 30s timeout polls after receiving the full answer. Added 2-poll unchanged-text stabilization (`stable_text_polls >= 2`) so live turns return `completed: true, timed_out: false, session_status: "completed"` cleanly.
- **Disposable Git repository verification passed**: verified `diff --`, `add --`, `restore --staged --`, `checkout -b`, and `commit -m` inside `D:\AI-Orchestra-Data\Temp\iter11-git-disposable` (cleaned up afterward).

### Not done / still open

- **Colab MCP live browser execution**: `uvx 0.14.0` verified present; requires interactive browser approval (`open_colab_browser_connection`).
- **NVIDIA NOCA & OpenShell OS isolation**: Not installed/authorized on this host (Shield remains process authorization, **not** an OS sandbox; Strict Mode remains disabled).
- **True interactive PTY crate** and **native `llama.cpp` KV-cache backend hook** remain open.

### Exact next task

After Iteration 11 3-OS GitHub Actions CI passes, download the Windows artifact to `D:\AI-Orchestra-2.0-Iter11-Test` and re-run live `governor-run` + `governor-hybrid` to measure the new completion-detection latency drop (expected from ~34s/call to ~3–8s/call) and `status: "completed"`.

## Iteration 12 — 2026-12-24 (Remote Btrfs Recovery, Automation Engine & Optional OpenClaw Adapter)

### Done (with evidence)

- **Zero local writes performed** after confirming NTFS/Btrfs CRC read error on local D:\...\PROGRESS.md (WinBtrfs v1.10.0 on shared Samsung MZAL8512HDLU-00BL2 512 GB NVMe SSD; physical SMART reports Healthy/OK, filesystem integrity NOT assumed healthy).
- **All 5 readable uncommitted Rust files recovered byte-for-byte directly via GitHub Git Data API** to branch ecovery/iter12-automation-openclaw (commit 5a1717da5e592df2d1bbcd308fee14060fceaf4, parent ed3167ed9d356ba0903a4d07d8c1066916acc682), with all 5 source/destination SHA-256 hashes verified MATCH=True:
  - ust-core/src/automation.rs — 1E781014CC3595DD727BF48D9E9817EF857A143F9086207E1D7B4D871A0907BA
  - ust-core/src/openclaw.rs — 91E67342F3D5B00220BE9A3E9B913DD13EEEE343031F881BC82D4E3B74BB6E31
  - ust-core/src/main.rs — E51E74983D913C19EA2CC80ECE7ED97C2F921BF0E7F46864327312312F1627DD
  - desktop/src/state.rs — DA21D9738AB60F77E4263ACD7209C287369906071160F0C1DC8DE90D1402D439
  - desktop/src/main.rs — 6512B81DD77D54D2022A780E7185A19B2B051F1F328B7E0468359EBD62D940BA
- **Reconstructed PROGRESS.md remotely** from clean committed ed3167e copy without reading or modifying the corrupted local file.
- **Note on Iteration 11 latency wording**: the reduction from 34,136 ms / 61,529 ms to 12,188 ms / 21,594 ms was a completion-detection fix (avoiding 30s timeout polls on lingering data.time.busy), **not** an improvement in underlying model inference speed.
- **Note on Iteration 11 hybrid execution**: opencode/deepseek-v4.1-flash-free → opencode/mimo-v2.6-flash-free exercised two cloud-hosted models; it is **not** a verified cloud-local experiment.

### Not done / blocked

- Local D: (Btrfs via WinBtrfs v1.10.0) and C: (<1 GB free) remain off-limits for active development writes and artifact downloads until the owner independently resolves filesystem integrity.
- OpenClaw live execution, Google Colab MCP browser-authorized 
otebook-run, NVIDIA NOCA computer use, OpenShell OS isolation, interactive PTY crate, and native llama.cpp KV-cache integration remain open.

## Iteration 17 — 2026-12-25 (Native CachyOS Foundation: Cross-Platform Storage, Linux GPU/Swap Detection & Local Runtime Audit)

### Done (with evidence)

- **Clean RAM-backed workspace:** `/tmp/orchestra-work` (`tmpfs`, `3.8 MiB` used / `7.7 GiB` free) shallow-cloned from `origin/orchestra-2.0-dev` at `d455b73` with zero writes to the affected Btrfs partition (`/dev/nvme0n1p2`, `corruption_errs=1817` after read-only forensic scan).
- **Local Python verification (native CachyOS, Python 3.14.10):** root suite `10/10 OK`; nested suite `76 tests OK (skipped=1)`.
- **Cross-platform storage (`rust-core/src/storage.rs` + `config/storage-config.linux.example.json`):**
  - Added `StorageConfig::validate_storage_path()` rejecting empty, relative, NUL-byte, and `..` traversal paths (enforced in `load_or_default()` and env overrides).
  - Refactored `default_platform()` into testable `resolve_platform_config()` honoring `XDG_DATA_HOME`, `XDG_CONFIG_HOME`, `XDG_CACHE_HOME`, `XDG_STATE_HOME` on Linux/Unix, `~/Library/*` on macOS, and explicit `ORCHESTRA_*` per-directory overrides.
  - Added 3 unit tests.
- **Native Linux hardware detection (`rust-core/src/platform.rs`):**
  - Added `detect_linux_drm_gpu()` (honest Intel/AMD/NVIDIA vendor detection via `/sys/class/drm`, reporting `dedicated_vram_reported: false` and `cuda_available: false` for integrated Intel Iris Xe `0x8086:0x46a8`).
  - Added `parse_swap_meminfo_mib()` reading `/proc/meminfo` swap totals/usage.
  - Added 2 unit tests.
- **Honest native audit & documentation:** Added `NATIVE-LINUX-INTEGRATION.md`, `LOCAL-INFERENCE-RESULTS.md` (live Ollama `0.34.2` discovery; `qwen3.5:latest` 9.7B Q4_K_M safely deferred due to RAM floor), and `OWNER-ACTIONS.md`.

### Not done / deferred

- Live local Ollama inference deferred until a small 1B–3B model is approved (existing `qwen3.5:latest` requires `6.14 GiB` weights out of `8.32 GiB` available RAM).
- OpenClaw live gateway test, OpenShell/NOCA disposable container validation, Colab MCP live browser handshake, interactive PTY crate, and native `llama.cpp` KV-cache hook remain open in `OWNER-ACTIONS.md`.

### Exact next task

Verify GitHub Actions 3-OS Rust CI run for Iteration 17, then proceed to Iteration 18 (genuine small-model local inference + cloud-supervised-local hybrid test once approved, and Shield/automation follow-ups).

## Iteration 18/19 Security Slice — 2026-12-25 (OpenClaw Loopback URL Hardening)

### Done (with evidence)

- **DEFECT FIXED (MEDIUM, Security) in `rust-core/src/openclaw.rs`:**
  - `is_loopback_http()` previously parsed hosts via string splitting (`rsplit_once(':')`), allowing userinfo bypasses (`http://127.0.0.1@evil.example:18789`) and misparsing portless IPv6 loopback URLs (`http://[::1]`). Replaced with strict `reqwest::Url::parse` checking scheme `http`, empty username/password, no query/fragment, and exact loopback host match (`127.0.0.1`, `localhost`, `[::1]`).
  - `openclaw_chat_gated()` now builds its `reqwest::blocking::Client` with `.no_proxy()` and `.redirect(reqwest::redirect::Policy::none())` so a `302` redirect or system proxy cannot leak `OPENCLAW_GATEWAY_TOKEN` off-loopback.
  - Added regression assertions covering userinfo bypass, query injection, and portless IPv6 loopback.

### Not done / deferred

- Live OpenClaw gateway test remains deferred until owner approves a disposable container test (`OWNER-ACTIONS.md`).

## Orchestra 2.1–2.2 Foundation — 2026-12-25 (AIE, GGUF Reader, Relay, Sentinel & CLI)

### Done (with evidence — verified locally on CachyOS Rust 1.89.0 in `/tmp`)

- **`rust-core/src/aie.rs` (`33b4d50`, `f85a77e`, `06c53ba`):** Memory tiers (`DedicatedVram` vs `UnifiedMemory`/`SystemRam`/`SsdCache`), discrete/unified memory planner, 5-policy MoE expert-cache simulator (routing-preserving), verified upstream backend registry, `QuantFormat` (`Bf16`/`Fp8`/`Q8_0`/`Q4KM`/`Iq3S`/`Nvfp4`), contiguous dense layer planner, analytical speculative decoding estimator, and bounded `recommend_config()` optimizer (retaining rejected candidates).
- **`rust-core/src/gguf.rs` (`6697d9c`):** Bounded GGUF v2/v3 metadata reader rejecting bad magic, unsupported versions, oversized counts/strings/arrays, and skipping large arrays without allocation.
- **`rust-core/src/relay.rs` (`06c53ba`):** Credential-rejecting `HandoffPacket` (`includes_credentials: false`, `includes_hidden_reasoning: false`) and controlled `select_fallback()` (blocks paid upgrades, exhausted budgets, and unhealthy/unauthorized providers).
- **`rust-core/src/sentinel.rs` (`49d8fa1`):** `PermissionMode` (`Observer`/`Assistant`/`Developer`/`Administrator`/`Recovery`), scoped `PrivilegeLease` (blocks self-approval, expiry, revocation, mismatch), and `ActionPreview` (never promises rollback on irreversible ops).
- **CLI wiring (`rust-core/src/main.rs`, `tests/cli_2_0.rs`):** Added `aie-backends`, `aie-plan`, and `aie-gguf` subcommands + end-to-end CLI integration test.
- **Verification:** `cargo fmt --check` PASS, `cargo clippy --all-targets --locked -- -D warnings` PASS, **`150 passed; 0 failed`** unit tests, **`8 passed; 0 failed`** CLI integration tests.
- **Docs:** `ADAPTIVE-INFERENCE-ARCHITECTURE.md`, `EXPERT-CACHING-RESEARCH.md`, `HARDWARE-COMPARISON.md`, `INFERENCE-BENCHMARK-PROTOCOL.md`, `DENSE-MODEL-OPTIMIZATION.md`, `QWEN4-FLAGSHIP-RESEARCH.md`, `OVERNIGHT-ENGINEERING-REPORT.md`, `DEFECT-REGISTER.csv`.

## Implementation & Live Validation Sprint — 2026-12-25 (`ollama.rs`, `llamacpp.rs`, `bwrap` live probe)

### Done (with evidence — verified locally on CachyOS Rust 1.89.0 in `/tmp`)

- **`rust-core/src/ollama.rs`:** Operational loopback-only Ollama adapter (`validate_loopback_base`, `.no_proxy()`, `.redirect(Policy::none())`, Shield `net.request` gating + optional hash-chained audit), `list_models`, `show_model`, `chat_once`, and `chat_stream` (NDJSON streaming + cooperative `AtomicBool` cancellation + token accounting, `verified: false`). Mock-tested via loopback `TcpListener` + Shield-deny test.
- **`rust-core/src/llamacpp.rs`:** Documented `llama-server` argument builder connecting `aie::LayerPlacementPlan` + `aie::KvQuant` to `-m`, `-c`, `-ngl`, `-ctk`, `-ctv`, `--host 127.0.0.1`, `--port`, `-fa`, and secret-safe `--api-key-file` (never `--api-key`). Refuses incomplete layer plans.
- **CLI wiring (`main.rs`):** Added `ollama-models` and `ollama-show <model>`.
- **Live host validations (zero model load, zero root, zero Btrfs writes):**
  - `orchestra-core ollama-models` & `orchestra-core ollama-show qwen3.5:latest`: **PASS** against live `ollama 0.34.2` (`127.0.0.1:11434`).
  - Rootless Bubblewrap (`bwrap`) disposable `/tmp` canary test: **`FS_ISOLATION_OK`** and **`NET_ISOLATED`**.
- **Verification:** `cargo fmt --check` PASS, `cargo clippy --all-targets --locked -- -D warnings` PASS, **`155 passed; 0 failed`** unit tests, **`8 passed; 0 failed`** CLI integration tests.

### Remaining limits

- `qwen3.5:latest` (`6.14 GiB` weights) was **not** loaded (would breach the `4 GiB` RAM floor).
- Strict Mode remains disabled until `bwrap`/rootless Podman is integrated and tested across all execution paths.
- Interactive PTY crate, KeePassXC/OS-keychain Vault, live `llama-server` execution, OpenClaw live gateway, and desktop UI wiring remain open.

## Iteration template for next sessions

```
## Iteration N — YYYY-MM-DD (Phase X: short title)
### Done (with evidence commands/results)
### Changed maturity labels (feature: old -> new, evidence)
### Not done / blockers
### Exact next task
```
