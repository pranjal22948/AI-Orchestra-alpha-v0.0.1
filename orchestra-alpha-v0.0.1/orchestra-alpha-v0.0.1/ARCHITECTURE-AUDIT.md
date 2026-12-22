<!-- SPDX-License-Identifier: Apache-2.0 -->

# AI Orchestra 2.0 — Architecture Audit (Phase A)

Date: 2026-12-22. Scope: nested project tree, its two Rust crates (including the four new 2.0 modules), Python runtime surface, desktop shell-out contract, CI and installer notes. Evidence: static inspection, baseline/current test runs, and CLI smoke runs recorded in `TEST-RESULTS.md`.

## 1. As-found architecture

- **Single binary, module-heavy core.** `rust-core` is one binary crate. `main.rs` (~211 KB) holds CLI parsing, memory/telemetry helpers, hardened loopback HTTP client code, the `run` pipeline, SQLite checkpoints, policy-learning helpers and most tests. Domain logic sits in sibling modules (`controller`, `cascade`, `routing`, `residency`, `scheduler`, `resource`, `engine`, `kv_budget`, `self_correct`, `server`, `optimizer`, `intelligence`, `kernel`, `advisor`, `platform`, and others).
- **Preserved first ideology.** Agents are roles, not separately loaded models: the routing plan produces specialist nodes over one shared model strategy; the resource guard (`resource.rs`) and cascade fast path (`cascade.rs`) gate and shortcut work.
- **Two surfaces over the core.** The headless loopback HTTP service (`server.rs`) and the Material 3 desktop (`desktop/src/main.rs`) both sit on top of the same core CLI. The desktop launches `orchestra-core <command>` as a child process and renders stdout; telemetry is refreshed on a background thread through a bounded channel.
- **Python runtime remains the reference/fallback.** `orchestra.py`, `monitor.py`, `adaptive.py`, `model_recommend.py`, `validate_release.py`, benchmark scripts and the model-free test-suite are intact.
- **Safety controls that already existed.** Fail-closed loopback HTTP transport (header/body caps, smuggling rejection), bearer auth/rate limiting/job cancellation in the service, resource/thermal/storage guards, synthetic-telemetry rejection outside explicit test mode, Linux Bubblewrap evaluation with fail-closed non-Linux behavior, and a manual Windows Sandbox staging path.

## 2. Findings and disposition

| ID | Severity | Finding | Disposition in this iteration |
|---|---|---|---|
| A1 | High | Desktop "RTX 5080 Constrained Plan" called `constrain-plan --profile <path> --model-gib ... --ctx ...`, but the CLI accepted only seven positional arguments and treated argument 1 as a profile *name*. The button could never succeed. | **Fixed both sides.** CLI now accepts a named-flag form (`--profile NAME --topology ... --layers ... --per-layer ... --base ... --kv ... [--actual-vram ...]`); desktop passes matching flags. CLI flag form smoke-tested; desktop argument list compiles and its tests pass. |
| A2 | Medium | Desktop source carried hardcoded "Generation II" strings while the crates were versioned `0.1.0-alpha`, contradicting a 2.0 identity. | **Fixed.** Crates and lockfile root entries bumped to `2.0.0-alpha.1`; sidebar now renders `env!("CARGO_PKG_VERSION")`; desktop-generated output was rebuilt/tested in WSL. Historical docs stay as `v0.1.0-alpha` evidence. |
| A3 | Medium | Desktop `core_path` probed only `rust-target/release` and `rust-core/target/release`; a `target/release`, `bin/`, co-located or `ORCHESTRA_CORE_BIN` binary was ignored, and a missing binary produced only "Telemetry unavailable". | **Fixed.** Candidate list adds `ORCHESTRA_CORE_BIN`, `target/release`, `bin/`, and the desktop executable's directory; missing/failed runs report the path, exit code and bounded stderr. Covered by new desktop unit tests. |
| A4 | Medium | Advisory command failures collapsed to one generic sentence, hiding the CLI error and exit code. | **Fixed.** `run_advisory_cmd` distinguishes missing binary, non-zero exit (with bounded stderr/stdout) and spawn failure. |
| A5 | Low | Desktop parses telemetry by scanning for `"key": <digits>` instead of a JSON parser. | **Deferred.** Works for the fixed `telemetry` shape and keeps desktop dependency-free; listed in backlog (B-6). |
| A6 | Low | Advisory commands run synchronously on the UI thread. | **Deferred.** Existing behaviour; new buttons follow the same pattern; backlog B-7 moves them to a worker channel. |
| A7 | Medium | Desktop↔core contract is unversioned loose JSON over argv/stdout; argument drift (A1) is only caught by tests or manual use. | **Partially mitigated.** New commands return self-describing JSON (`governor`, `adapters`, `verified_only`, etc.). A shared schema-version envelope + CLI contract tests is backlog B-5. |
| A8 | Medium | `main.rs` monolith: most tests and several subsystems live in one 211 KB file, raising merge/conflict and review cost. | **Contained.** All new logic lives in `shield.rs`, `vex.rs`, `governor.rs`, `adapters.rs`; `main.rs` only gained `mod` lines and dispatch arms. Splitting `main.rs` is backlog C-4. |
| A9 | Design limit | A policy decision alone does not stop a process; pattern matching on shell text is bypassable by obfuscation. | **Documented, not overclaimed.** Shield is an authorization/audit layer. A gated executor and OS sandbox integration is a separate, planned control (backlog B-2/B-3). |
| A10 | Design limit | VEX hash chain is tamper-evident, not tamper-proof; a writer can recompute the whole chain. | **Documented in module docs and responses.** Independent anchoring/attestation is backlog C-2. |
| A11 | Design limit | Adapter discovery proves presence/reachability only. | **Documented.** `verified_end_to_end` is hard-coded `false`; discovery never escalates to "verified". |

## 3. Target 2.0 architecture (implemented slice highlighted)

```mermaid
flowchart TD
    U["User / Task"] --> GOV["Governor (governor.rs) — hardware-aware admission & budget plan"]
    GOV -->|"deterministic fast path"| CASC["Stage-1 cascade.rs"]
    GOV -->|"admitted"| SH["Shield (shield.rs) — ordered allow/ask/deny policy + audit chain"]
    SH -->|"deny / ask"| STOP["Blocked or requires approval"]
    SH -->|"allow"| EXEC["Execution backends (shared local model, Python fallback, tool adapters)"]
    ADP["Adapters (adapters.rs) — OpenCode, NOCA, OpenShell, Colab MCP, loopback model probes"] -.->|"discovery only"| EXEC
    EXEC --> VER["Independent verification (tests, validators, human review)"]
    VER -->|"evidence required"| VEX["VEX (vex.rs) — SQLite verified experience + hash chain"]
    VEX -->|"verified_success only"| GOV
    AUD["Shield audit log (JSONL hash chain)"] --- SH
    DESK["Desktop (egui) / CLI / loopback service"] --> GOV
    DESK --> ADP
    DESK --> VEX
```

### Centrality of the three 2.0 pillars

- **Intel Governor** (`governor.rs`): the single admission and planning decision. It calls the existing `resource::evaluate_budget` (fail-closed on memory, disk, thermal and telemetry freshness), `cascade::predict_and_cascade`, and `routing::classify_and_plan`, then emits status, block reasons, mode, budgets, concurrency and verification requirement. It never launches inference and always reports `measured: false`.
- **Shield** (`shield.rs`): the authorization gate for tool actions. Ordered first-match-wins rules with fail-closed default `deny`, lexical path normalization (`..`, separators, drive letters), protected credential patterns and destructive shell/network denials ahead of narrow allows and catch-all asks. Every decision can be appended to a locked SHA-256 hash chain and re-verified.
- **Verified Experience Engine** (`vex.rs`): the evidence store. Only `verified_success` rows with a non-empty independent verifier and evidence are stored as reusable; self-claim verifiers (`self`, `model`, `llm`, `none`, `unverified`) are rejected. Retrieval matches exact task hashes or token Jaccard ≥ 0.5 and excludes failed/unverified rows.

## 4. Trust boundaries

| Boundary | Untrusted input | Current control | Gap |
|---|---|---|---|
| Model/agent output | Text, code, tool-call requests | Stage-1 shortcuts only for closed deterministic tasks; independent verification required before VEX reuse; Shield decisions for proposed actions | No automatic gated executor yet |
| External tools (OpenCode, NOCA, OpenShell, Colab MCP) | Local HTTP responses, CLI version strings | Loopback-only plain-HTTP probes, 2 s/1.5 s timeouts, 256 KiB body cap, bounded error strings, no credential extraction | Not installed/verified end to end |
| Host filesystem | Paths supplied to policy | Lexical normalization; credential paths and `.git` metadata denied by built-in policy | Not an OS-level file sandbox |
| Audit/experience stores | Local file/database tampering | Append-only JSONL hash chain; SQLite hash chain with task-hash recheck | No external anchoring |
| Desktop ↔ core | argv / stdout / stderr | Literal argv (no shell), bounded stderr capture, explicit discovery order | Contract not schema-versioned |

## 5. Interface additions (all JSON on stdout)

| Command | Purpose |
|---|---|
| `orchestra-core shield default-policy` | Print the built-in policy (rules in evaluation order). |
| `orchestra-core shield evaluate ACTION RESOURCE [--policy FILE] [--actor NAME] [--audit FILE]` | Evaluate one action and optionally append to the audit chain. |
| `orchestra-core shield audit-verify AUDIT.jsonl` | Recompute and verify the audit chain. |
| `orchestra-core vex add DB --task T --model M --outcome verified_success\|failed\|unverified [--strategy S] --verifier V --evidence E [--tokens N] [--latency-ms N]` | Record an outcome; enforces independent evidence for verified success. |
| `orchestra-core vex list DB [--limit N] [--outcome X]` | List recent records. |
| `orchestra-core vex recommend DB TASK [--limit N]` | Reuse only verified, exact-or-similar experience. |
| `orchestra-core vex stats DB` / `vex verify DB` | Aggregate counts plus chain verification / chain verification alone. |
| `orchestra-core governor-plan TASK [--scenario NAME] [--profile eco\|balanced\|performance\|deep] [--output N] [--loaded-model M] [--reasoning-supported]` | Hardware-aware admission and execution plan. |
| `orchestra-core adapters status [--root DIR] [--no-probe] [--opencode-url URL]` | External tool and loopback endpoint discovery. |
| `orchestra-core constrain-plan --profile NAME --topology dense\|moe --layers N --per-layer M --base B --kv K [--actual-vram V]` | Named-flag form alongside the existing positional form. |

## 6. Architectural risks to watch

1. **Discovery vs integration.** OpenCode/NOCA/OpenShell/Colab MCP remain external processes; adapter JSON only reports presence/configuration. Real integration must go through documented APIs and needs end-to-end evidence before any maturity upgrade.
2. **Store growth and privacy.** VEX stores task text and evidence verbatim; no redaction or retention policy yet (backlog C-3). Skill/DECISIONS guidance prohibits storing secrets in VEX.
3. **Policy authoring mistakes.** First-match-wins means an overly broad early `allow` can shadow later rules; the built-in policy keeps denies first and a `default_effect: deny`. Custom policies are validated for shape only (backlog B-4 adds lint checks).
4. **Single-model bias.** Governor and VEX currently recommend strategy/model labels recorded from experience; they do not benchmark models. Multi-model comparison is planned (Phase D) and must be evidence-backed.
