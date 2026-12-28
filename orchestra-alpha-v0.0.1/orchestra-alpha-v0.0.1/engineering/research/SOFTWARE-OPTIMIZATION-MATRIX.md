# AI Orchestra — Software Engineering, Performance & Verification Matrix

Focused on making Orchestra's **existing** Rust Core (`40.5k` LOC, `250/250` tests), Tauri Native (`4.3k` LOC, `26/26` tests), Svelte 5 Desktop (`187/187` tests), and Kotlin Android (`62/62` JVM tests) faster, leaner, and more provably correct — without unnecessary rewrites.

## 1. Runtime & Storage Optimizations (Production)

| Target | Current Implementation | Recommended Upgrade | Expected Impact | Complexity |
|---|---|---|---|---|
| Vector Search (`vex.rs`, `memory_fabric.rs`, Android) | SQLite FTS5 lexical search + JSON metadata | Link **`asg017/sqlite-vec`** (`04d28bd217`, Apache-2.0/MIT, pure C, 0 deps) directly into `rusqlite` & Android SQLite | Hybrid BM25 + dense vector RAG in a single `.db` file; zero daemon RAM | Low (P0) |
| Large-Scale Vector Index (`>100k` chunks) | Brute-force scan | Optional **`unum-cloud/USearch`** (`Apache-2.0`) SIMD HNSW | Sub-ms ANN recall when memory/web corpus exceeds 100k vectors | Low (P1) |
| Full-Text Code & Web Archive Search | SQLite FTS5 | Optional **`quickwit-oss/tantivy`** (`MIT`, pure Rust) for multi-GB code/web archives | 5–10x faster faceted BM25 + snippet highlighting on large repos | Medium (P1) |
| AI Code Execution Sandbox (`sandbox.rs`) | Subprocess `bwrap` (`~8–15 ms` spawn) | Add **`pydantic/monty`** (`14ddf4b87f`, MIT, pure Rust Python sandbox) for deterministic tool/math/data scripts | Sub-ms memory-bounded Python execution in-process without OS spawn overhead | Medium (P0) |
| MCP & Skill Scanning (`shield.rs`, `mcp.rs`) | Regex patterns + Unicode-tag stripper | Add **`VirusTotal/yara-x`** (`4d30e6e62e`, BSD-3-Clause, pure Rust) + `NVIDIA/SkillSpector` rules | High-speed native YARA scanning of skills/plugins/MCP definitions | Medium (P0) |
| Policy Evaluation (`shield.rs`) | Imperative Rust match rules | Evaluate **`cedar-policy/cedar`** (`48982583c0`, Apache-2.0, Rust) for declarative capability policies | Formally analyzable allow/forbid policies; zero accidental privilege leaks | Medium (P1) |
| P2P Device Sync (`relay.rs`) | Loopback HTTP bridge (Tailscale blocked) | Integrate **`n0-computer/iroh`** (`8c8b4be4f9`, Apache-2.0/MIT, QUIC) | Zero-config NAT traversal, Ed25519 mutual auth, multiplexed streaming | Medium (P0) |
| Analytical Telemetry / Quant | In-memory JSON aggregation | Optional **`duckdb`** (`MIT`) / **`polars`** (`MIT`) sidecar for heavy analytics | Vectorized Parquet/CSV analysis without bloating `rust-core` | Low (P2) |

## 2. Build, Profiling & Binary Size Tooling (Dev-Only — Zero Runtime Bloat)

| Tool | Repo & License | Role in Orchestra | Target Impact |
|---|---|---|---|
| **`mold`** | `rui314/mold` (`MIT`) | Drop-in Linux linker for `rust-core` & `src-tauri` | 5–10x faster incremental link times during development |
| **`cargo-nextest`** | `nextest-rs/nextest` (`Apache-2.0/MIT`) | Process-per-test Rust test runner | Faster `250`-test runs + guaranteed isolation of env/temp dirs |
| **`pawurb/hotpath`** | `pawurb/hotpath` (`c679c8ff`, `MIT`) | Feature-gated Rust profiler (CPU, allocs, SQLite, HTTP, locks) | Live TUI + CI latency/allocation regression gates; 0 overhead when disabled |
| **`mstange/samply`** | `mstange/samply` (`MIT/Apache-2.0`) | Zero-instrumentation Linux `perf` sampling profiler | Firefox Profiler flamegraphs for `rust-core` & `llama.cpp` hotspots |
| **`bheisler/criterion.rs`** | `bheisler/criterion.rs` (`Apache-2.0/MIT`) | Statistical Rust microbenchmarks | Tracks `context.rs`, `mcp.rs` sanitizer, `sqlite-vec`, and `governor.rs` overhead |
| **`RazrFalcon/cargo-bloat`** | `RazrFalcon/cargo-bloat` (`MIT`) | Binary size attribution by crate/function | Keeps AppImage (`~7.2 MB`) & `rust-core` binary lean |
| **`mozilla/sccache`** | `mozilla/sccache` (`Apache-2.0`) | Shared Rust/C++ compilation cache | Avoids recompiling crates across parallel Singularity Git worktrees |

## 3. Formal Verification & Security Testing (Dev-Only)

| Tool | Repo & License | Target Orchestra Modules | Concrete Invariants to Verify |
|---|---|---|---|
| **`proptest`** | `proptest-rs/proptest` (`MIT/Apache-2.0`) | `cli_args.rs`, `forge_fs.rs`, `mcp.rs`, `sandbox.rs`, `shield.rs` | No panic on arbitrary UTF-8/Unicode-tag/path-traversal inputs; strict `--` separator invariants |
| **`Kani`** | `model-checking/kani` (`MIT/Apache-2.0`) | `governor.rs`, `kv_budget.rs`, `approval_control.rs` | Bounded formal proofs: no integer overflow in RAM/VRAM admission, no approval bypass |
| **`cargo-mutants`** | `sourcefrog/cargo-mutants` (`MIT`) | `shield.rs`, `sandbox.rs`, `approval_control.rs`, `enforce.rs` | Ensures every security check has a test that fails if the guard is inverted or removed |
| **`RustSec / cargo-audit`** | `rustsec/rustsec` (`Apache-2.0/MIT`) | `rust-core/Cargo.lock`, `desktop-next/src-tauri/Cargo.lock` | Automated CVE & yanked-crate detection on every build |
| **`Harbor`** | `harbor-framework/harbor` (`Apache-2.0`) | `singularity.rs` | Standardized sandboxed Terminal-Bench / coding agent acceptance scoring |

## 4. Existing Redundant or Replaceable Implementations Identified
1. **Naive file-slicing context builder (`context.rs`)** → Upgrade with `Tree-sitter` AST + Aider PageRank RepoMap + Goose `StructuredSummary` (`0.8` compaction threshold).
2. **Ad-hoc HTML tag stripping for web retrieval** → Upgrade with `Trafilatura` / `Scrapling` clean Markdown + citation extraction.
3. **Regex-only MCP/skill inspection** → Upgrade with `YARA-X` + `NVIDIA/SkillSpector` rules + `OSV-Scanner`.
4. **External ADB/Tailscale-dependent laptop bridge (`relay.rs`)** → Upgrade with native Rust `iroh` P2P QUIC.
5. **Android `SpeechRecognizer` (online-dependent on some locales) & missing Linux offline voice** → Unify on `sherpa-onnx` + `Moonshine` + `Kokoro-82M` + `Silero VAD`.
