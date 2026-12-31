# Prime Agent (`PrimeIntellect-ai/prime-agent`) — Comparative Research & Harness Evaluation

- **Official Repository:** `https://github.com/PrimeIntellect-ai/prime-agent`
- **Verified Commit:** `24b8fd1bb8b8b32fd2d4ccfa87b5ea1d9106d027` (`v0.10.10`)
- **License:** MIT License (Copyright 2025–2026 Prime Intellect Ltd.)
- **Acquired Locally:** `/home/rd/.gemini/antigravity/scratch/orchestra-acquisition/01-upstream-source/prime-agent`
- **Architecture:** 11-crate Rust workspace (`pa-agent`, `pa-ai`, `pa-cli`, `pa-core`, `pa-daemon`, `pa-factory`, `pa-models`, `pa-perf`, `pa-telemetry`, `pa-tui`, `pa-types`) paired with a persistent Python/IPython REPL (`prime-agent-runtime`) implementing Recursive Language Models (RLM) and a Continual Harness (`/refine`, `/compact`).

---

## 1. Feature-by-Feature Comparison Matrix

| Capability | Prime Agent (`v0.10.10`) | AI Orchestra Omega Infinity (`V13.3`) | Classification vs Orchestra |
|---|---|---|---|
| **Core Execution Model** | Single-tool persistent IPython REPL (`prime-agent-runtime`) + Rust daemon (`pa-daemon`) | Unified Rust Core (`orchestra-core`) + Governor + Nexus + Wasmtime 40.0.4 Code Mode + Cedar 4.16.0 | **Incompatible / Riskier** (unsandboxed host Python execution) |
| **Security & Sandboxing** | Runs LLM-generated Python with local user privileges (recommends external sandbox/worktree) | Default-deny Cedar 4.16.0 per-callback auth, Wasmtime fuel limits, YARA-X 1.15.0 skill scanning, Bubblewrap, SSRF DNS-pinning, `STRICT_OFFLINE`, `overflow-checks = true` | **Inferior** to Orchestra |
| **Small Local Model Compatibility (1.5B–3B)** | Designed around frontier API models writing multi-cell Python RLM code | Purpose-built for 1.5B/3B local Ollama + Android ARM64 `libllama.so` + Gemini Nano (`27/30` V12 coding, `23/24` V13 tool calling, `100/100` Master Audit) | **Inferior** on small local models |
| **Tool Schema Validation & Coercion** | `crates/pa-agent/src/validation.rs` (`validate_tool_arguments` + primitive `coerce`) | `rust-core/src/tool_compiler.rs` (`extract_and_validate_tool_call` + markdown/JSON recovery + hallucinated tool-name repair + traversal/secret refusal) | **Equivalent** (Orchestra adds hallucination repair & security blocking) |
| **Evidence & Audit Reporting Discipline** | `skills/rlm-review-evidence/SKILL.md` (separates loaded data, emitted preview slices, and programmatic scan scope) | Orchestra Wiki 8-level evidence + cryptographic attestations | **Superior convention** (selective pattern adoption recommended) |
| **Boundary-Scheduled Compaction & Refinement** | `skills/compact/SKILL.md` & `skills/refine/SKILL.md` (turn-boundary scheduling, never mid-cell) | Cortex compaction + GEPA + Harness² + lazy ECC/Nanolize/GStack/Hermes skills | **Complementary** (turn-boundary scheduling pattern reusable) |
| **Persistent Memory** | Session JSONL + text overlay files | Unified SQLite + `sqlite-vec 0.1.6` + FTS5 + Orchestra Wiki + JSON Canvas 1.0 + Loro CRDT sync (1M-record scale verified) | **Inferior** to Orchestra |
| **Multi-Platform GUI & Mobile** | Terminal TUI only (`pa-tui`) | Desktop Tauri 2 + Svelte 5 (`Simple`/`Pro`/`Eng` + FirstRunWizard, Type 2 AppImage) + Android Kotlin/Compose + ARM64 JNI | **Inferior** to Orchestra |

---

## 2. Exact Inspected Upstream Source Files

- `crates/pa-agent/src/validation.rs`: JSON Schema primitive coercion (`coerce`, `check`, `validate_tool_arguments`). Already matched and exceeded by Orchestra's `extract_and_validate_tool_call` in `rust-core/src/tool_compiler.rs`.
- `skills/rlm-review-evidence/SKILL.md`: Clean evidence-header discipline (Source/Version, Total Size, Emitted Preview Ranges, Programmatic Scan Scope) preventing agents from claiming a preview represents a full scan.
- `skills/compact/SKILL.md` & `skills/refine/SKILL.md`: Turn-boundary scheduling for context compaction and small evidence-backed harness updates without mutating the trusted base system prompt.

---

## 3. Benchmark & Architectural Verdict

- **Orchestra Measured Baseline on Intel i5-1235U (`qwen2.5-coder:1.5b` / packaged AppImage):**
  - **V12 Intelligence Tournament:** `27/30 (90.0%)` + `11/15 (73.3%)` untouched = `38/45 (84.4%)` vs `17/45 (37.8%)` static (`+123.5%` relative gain).
  - **V13 Tool-Calling Benchmark:** `23/24 (95.8%)` overall (`100%` action tool selection, `100%` schema-valid args, `0` unauthorized executions, `-59.1%` prompt tokens).
  - **V13.3 Master Packaged AppImage Audit:** **`100/100 (100.0%)`** in `54 s` (`56.1 ms` avg greeting, `57.5 ms` avg math, `2.1 s` live India RTX 5090 shopping with verified citations, `0` security bypasses).
- **Prime Agent Direct Execution Status:** Prime Agent requires a separate persistent IPython kernel runtime and frontier-class API model credentials for full RLM loop execution; running unsandboxed host Python execution violates Orchestra's Cedar/Wasmtime security posture. Therefore Prime Agent's live runtime was **NOT** substituted for Orchestra's Ultimate Harness.

---

## 4. Integration Decision & Rejected Components

- **Approved Selective Adoption:** Adopt Prime Agent's `rlm-review-evidence` reporting convention (explicit preview vs full-scan scope) and turn-boundary compaction/refinement rules as YARA-X-verified documentation/skill patterns inside Orchestra's existing Dynamic Skill Engine and Cortex — **without** replacing Rust Core or adding a second orchestrator.
- **Rejected Components:**
  - `prime-agent-runtime` (unsandboxed IPython REPL executing LLM code with host user permissions — violates Orchestra Shield/Cedar/Wasmtime security boundary).
  - `pa-daemon`, `pa-tui`, `pa-models`, `pa-cli` (redundant with Orchestra's `orchestra-core`, Tauri 2 + Svelte 5 Desktop, and Android app).
