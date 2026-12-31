# AI Orchestra — Agent Harness & Context Engineering Research

> **Hard Safety Invariants:**
> 1. Model weights remain **frozen** during all harness optimization unless a separate training operation is explicitly authorized.
> 2. Harness optimization may **NEVER** modify Shield policies, OS sandbox boundaries, Vault access, approval gates, or Emergency Stop.

## 1. Audited Harness & Context Frameworks

| Framework | Commit | License | Language | Core Innovation | Orchestra Integration Decision |
|---|---|---|---|---|---|
| **`google-research/harness2`** | `6868817518` | Apache-2.0 | Python (`72` code files) | Dual-recursion **Propose–Probe–Compose** loop: task-level contrastive log feedback + cross-task persistent harness lessons, no ground-truth oracle required | **P0 — Independent Rust adaptation** inside `singularity.rs` & `self_correct.rs` |
| **`1jehuang/jcode`** | `3cfcccca63` | MIT | Rust (`3,340` code files) | High-performance Rust-native coding agent runtime (`crates/jcode-agent-runtime/src/lib.rs`) for heavy multi-agent workflows | **P0 — Selective Rust audit & pattern reuse** (session isolation, streaming tool loops, low-overhead dispatch) |
| **`gepa-ai/gepa`** | `787d151907` | MIT | Python (`246` code files) | **Genetic-Pareto** reflective prompt/system optimizer (ICLR 2026 Oral); diagnoses full execution traces in natural language and keeps Pareto frontier | **P1 — Offline evaluation sidecar** to optimize Singularity prompts/skills against `Harbor` benchmarks |
| **`aaif-goose/goose`** | `250d77de` | Apache-2.0 | Rust | `StructuredSummary` (`0.8` compaction), `interrupted_tool_responses()`, Unicode-tag MCP hygiene | **P0 — Approved Phase 7G** (MCP hygiene already landed in `fcc5811`; context & state_machine next) |
| **`Aider-AI/aider`** | Verified `HEAD` | Apache-2.0 | Python | Tree-sitter **PageRank Repository Map** + deterministic `SEARCH/REPLACE` edit blocks | **P1 — Algorithm adaptation** into `rust-core/src/context.rs` & `singularity.rs` |
| **`tree-sitter/tree-sitter`** | Verified `HEAD` | MIT | C / Rust | Incremental AST parsing across Rust, TypeScript, Kotlin, Python, C++ | **P0 — Native Rust crate** powering RepoMap & safe symbol-level context |
| **`VectifyAI/PageIndex`** | `75804be856` | MIT | Python | Vectorless **hierarchical table-of-contents tree index** walked by reasoning models | **P1 — Algorithm adaptation** for long PDFs, specs, and architecture docs alongside `sqlite-vec` |
| **`DietrichGebert/ponytail`** | Verified `HEAD` | MIT | Prompt Policy | YAGNI decision ladder injected before edits (skip → reuse existing → stdlib → minimal code) | **P1 — Direct prompt-policy adaptation** to eliminate agent over-engineering & token bloat |
| **`openai/codex`** | Verified `HEAD` | Apache-2.0 | Rust | Clean Rust CLI sandbox (Landlock/Seatbelt) + diff-review approval UX | **P1 — Architectural reference** for Forge + Shield approval UX |
| **`harbor-framework/harbor`** | Verified `HEAD` | Apache-2.0 | Python | Standardized sandboxed agent benchmark harness (Terminal-Bench / SWE) | **P1 — Independent evaluation suite** for measuring real Singularity progress |
| **`restatedev/restate`** | Verified `HEAD` | **BSL-1.1** (Server) | Rust | Durable execution journals for crash-recoverable multi-step workflows | **P3 — Reference only** (BSL-1.1 server blocks embedding; keep SQLite journal in `mission.rs`) |

## 2. Recommended Orchestra Harness Architecture (Consolidating Singularity + Mission Engine)

1. **Planner–Specialist Separation with Fresh Context:**
   - Planner decomposes work into bounded tasks in `mission.rs` with explicit acceptance commands and allowed file scopes.
   - Each specialist worker runs in an isolated Git worktree (`singularity.rs`) + `bwrap` OS sandbox (`sandbox.rs`) with a fresh context budget, avoiding multi-turn context rot.
2. **3-Layer Context Stack (Maximum Intelligence per Token):**
   - **Codebase Layer:** `Tree-sitter` + PageRank RepoMap (only signatures & cross-file call graph, ~2–4K tokens instead of dumping full files).
   - **Document/Spec Layer:** `PageIndex` hierarchical TOC tree navigation for large specs/PDFs.
   - **Session Layer:** Goose `StructuredSummary` compaction at `0.8` context utilization + `Ponytail` YAGNI pre-edit gate.
3. **Frozen-Weight Recursive Improvement Loop (Harness² + GEPA):**
   - Capture structured execution traces (diff, compiler/test output, failure root cause, token cost, wall time) in SQLite.
   - Run **Propose–Probe–Compose** in disposable worktrees to refine prompt templates, tool descriptions, and retry heuristics.
   - Only promote a harness candidate if it improves pass rate or efficiency on `Harbor` / Orchestra regression tasks **and** passes all Shield/security invariant checks.
4. **Evidence-Backed Continual Learning:**
   - Store verified lessons in `Hindsight`-inspired 4-tier memory (world facts, tool-failure experiences, verified patterns, evolving mental models) with provenance links to the commit and test log that proved them.
