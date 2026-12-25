# AI Orchestra 2.0 — Goose Architecture Audit & Conditional Adoption Record

- **Status:** Research checkpoint accepted (`2026-12-26`); **no Goose code integrated yet** (Phase 7G scheduled after Phases 7C–7F; requires explicit execution authorisation).
- **Orchestra checkpoint at evaluation:** `bd4ad70` on `orchestra-2.0-stabilization` (`orchestra-2.0-dev` @ `a8ffa53` untouched).
- **Preserved research checkout:** `/home/rd/.cache/orch-research-goose` (healthy `/home` NVMe; outside Orchestra repository).

## 1. Upstream Provenance & Licence
- **Repository:** `https://github.com/aaif-goose/goose`
- **Evaluated commit:** `250d77def390b48065d22aa8841e1404361b69d8` (`2026-12-24`)
- **Latest stable release tag:** `v1.64.0` (`360f14ee`)
- **Licence:** Apache License 2.0 (`LICENSE`; no separate root `NOTICE` file).
- **Toolchain & dependency footprint:** Pins Rust `1.99.0` (`rust-toolchain.toml`), `1,108` `Cargo.lock` packages, `crates/goose` = `194,018` LOC / `111` direct deps, `oi-kit-*` crates all `0.1.0-alpha.17` (`tokio` + `rmcp` + `minijinja`).

## 2. Approved Direction
- **Strategy A (Selective Apache 2.0 source-code adaptation):** Approved for Phase 7G (preferring zero new dependencies, preserving Apache 2.0 licence/copyright/modification attribution).
- **Strategy D (Architectural reference):** Approved.
- **Strategy B (Optional external ACP subprocess):** Deferred to **Phase 9** behind verified OS isolation, enforceable Shield permissions, and controlled identical-hardware benchmarks.
- **Strategy C (Full Goose or `oi-kit-*` crate embedding):** **NOT authorised.**

## 3. Verified Upstream Candidate Paths & Security Findings
| Phase | Target in Orchestra | Upstream Goose Reference Path (`250d77de`) | Notes / Security Findings |
|---|---|---|---|
| **7G.1** MCP Hygiene | `rust-core/src/mcp.rs` | `crates/oi-kit-agent/src/mcp/tool_unicode_tags.rs` (`475` LOC), `tool_schema_normalize.rs` (`1,068` LOC), `crates/goose/src/agents/large_response_handler.rs` (`265` LOC) | Strips invisible `U+E0000..U+E007F` Unicode tags from descriptions/schemas without mutating call-contract names (`TaggedContract`); normalizes schemas; bounds tool responses. |
| **7G.2** Context Efficiency | `rust-core/src/context.rs` | `crates/oi-kit-context-management/src/{lib,structured,summarize,templates,format}.rs` (`1,399` LOC) | `StructuredSummary`, `FileActivity`, `0.8` compaction threshold, `UnusableSummaryError` validation, task-constraint preservation. |
| **7G.3** Agent Reliability | `rust-core/src/state_machine.rs`, `kernel.rs`, `mission.rs` | `crates/oi-kit-agent/src/{machine,tool_approval,subagent}.rs` (`960` LOC) | `interrupted_tool_responses()`, bounded turns, cancellation propagation, parent-child permission inheritance, isolated session state. Do not create a second orchestration framework. |
| **7G.4** Shield Defense in Depth | `rust-core/src/shield.rs` | `crates/goose/src/security/{patterns,egress_inspector}.rs` | Curated command-injection / exfiltration patterns only. Never replaces OS sandboxing, `forge_fs.rs` `openat(O_NOFOLLOW)`, independent approval, or Emergency Stop. Note: Goose's `developer/shell.rs` lacks Linux OS sandboxing and `malware_check.rs` fails open for unknown ecosystems. |
| **Phase 9** Deferred ACP | External subprocess boundary | `crates/goose/src/acp/`, `crates/oi-kit-acp/`, `test_acp_client.py` | Evaluate only with verified OS isolation + Shield enforcement + identical-model/budget benchmarks; reject if no measurable benefit. |
