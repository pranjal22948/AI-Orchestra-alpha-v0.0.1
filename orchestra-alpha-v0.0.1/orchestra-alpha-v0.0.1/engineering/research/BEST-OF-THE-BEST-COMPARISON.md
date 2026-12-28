# AI Orchestra — Best-of-the-Best Capability Comparison Leaderboards

> **Methodology:** Competing implementations are compared across intelligence, correctness, performance, memory/energy efficiency, security, license compatibility (Apache-2.0 Orchestra baseline), hardware fit, and dependency overhead. Unknown benchmarks are explicitly marked `UNKNOWN`. Never select winners by GitHub stars alone.

## 1. Local LLM Inference Engines
| Role | Winner | Verified Commit / License | Why It Wins |
|---|---|---|---|
| **Best Overall (Universal)** | **`ggml-org/llama.cpp`** | Pinned `b13712` (`0376b39f`), `MIT` | Universal GGUF portability across Linux CPU, CUDA, and Android ARM64 JNI (`65.94 tok/s` measured on Pixel 10). |
| **Best RTX 5090 (Blackwell)** | **`NVIDIA/hyperflare-inference`** vs **`jesdga95/basalt`** | `73a95ac8` (`Apache-2.0`) / `cc03327b` (`MIT`) | **Tie (HW Benchmark Required):** HyperFlare brings a zero-Python `io_uring` Rust runtime (`eos/src/ioring.rs`); Basalt brings hot/cold VRAM↔DDR5 MoE expert spilling. |
| **Best Current Host (`i5-1235U` + Iris Xe)** | **`llama.cpp` (CPU)** + **`OpenVINO GenAI`** (iGPU) | `MIT` / `Apache-2.0` | Keeps RSS `< 3.5 GiB`, preserves `4 GiB` floor, uses Intel Iris Xe without CUDA. |
| **Best Android (Pixel 10)** | **`Gemini Nano`** (AICore) + **`llama.cpp` JNI** + **`LiteRT-LM`** | ML Kit / `MIT` / `Apache-2.0` | Nano (`335 ms` TTFT) + `llama.cpp` CPU (`65.94 tok/s`) + `LiteRT-LM` to bypass PowerVR Vulkan error. |
| **Best Rust-Native (Tiny Models)** | **`huggingface/candle`** | Verified `HEAD`, `Apache-2.0/MIT` | Zero-Python in-process Rust runtime for embeddings, rerankers, and classifiers. |
| **Best Research-Only** | **`DFlash`** (`arXiv:2602.06036`) & **`DSpark`** (`arXiv:2607.05147`) | `MIT` / Academic | Block-diffusion & confidence-scheduled speculative decoding (`UNKNOWN` on RTX 5090 Laptop). |

## 2. Agent Harnesses & Self-Improvement
| Role | Winner | Verified Commit / License | Why It Wins |
|---|---|---|---|
| **Best Overall (Self-Improvement)** | **`google-research/harness2`** + **`gepa-ai/gepa`** | `68688175` (`Apache-2.0`) / `787d1519` (`MIT`) | Frozen-weight dual-recursion Propose–Probe–Compose + ICLR 2026 Pareto trace reflection. |
| **Best Rust-Native Runtime** | **`1jehuang/jcode`** + **`aaif-goose/goose`** (Phase 7G) | `3cfcccca` (`MIT`) / `250d77de` (`Apache-2.0`) | `jcode` (`SoftInterruptMessage`, `InterruptSignal::fire`) + Goose `StructuredSummary` & MCP hygiene. |
| **Best Context Compression / Discipline** | **`tree-sitter` + Aider RepoMap** + **`Ponytail`** + **`PageIndex`** | `MIT` / `Apache-2.0` | AST call-graph map + YAGNI edit gate + vectorless TOC tree for long specs. |
| **Best Code Intelligence Tooling** | **`oraios/serena`** + **`ast-grep/ast-grep`** | `8fbaa08f` (`MIT`) / `bdf1dfd5` (`MIT`) | LSP symbol-level navigation + millisecond Rust AST structural search/rewrite. |
| **Best Independent Evaluation** | **`harbor-framework/harbor`** + **`UKGovernmentBEIS/inspect_ai`** | `Apache-2.0` / `MIT` | Sandboxed Terminal-Bench/SWE scoring preventing agents from gaming tests. |

## 3. MCP Infrastructure & Programmatic Code Mode
| Role | Winner | Verified Commit / License | Why It Wins |
|---|---|---|---|
| **Best Rust-Native Gateway Foundation** | **`modelcontextprotocol/rust-sdk` (`rmcp`)** | `24a79350` (`Apache-2.0`) | Official Rust MCP SDK with streamable HTTP, typed schemas, zero Python/Node bloat inside Nexus. |
| **Best Programmatic Code Mode Sandbox** | **`pydantic/monty`** + **`Bubblewrap`** | `14ddf4b8` (`MIT`) / `LGPL-2.0+` | `Monty`'s `LimitedAllocator` (`set_hard_limit`) gives sub-ms Python orchestration; `bwrap` enforces OS isolation. |
| **Best Enterprise Gateway Reference** | **`IBM/mcp-context-forge`** & **`docker/mcp-gateway`** | `336b7f35` (`Apache-2.0`) / `4b5180c5` (`MIT`) | Reference for OAuth, rate limits, federation, and containerized server isolation. |
| **Best Python MCP Sidecar SDK** | **`jlowin/fastmcp`** | `dc4be555` (`Apache-2.0`) | Cleanest rapid wrapper when a Python scientific/ML library must be exposed via MCP. |

## 4. Embedded Memory, Vector & Knowledge Systems
| Role | Winner | Verified Commit / License | Why It Wins |
|---|---|---|---|
| **Best Overall (Zero-Daemon Local)** | **`SQLite FTS5` + `asg017/sqlite-vec`** | Public Domain / `Apache-2.0` | Single-file hybrid BM25 + vector RAG on both Rust desktop and Android SQLite; zero daemon RAM. |
| **Best High-Scale Vector Index (`>100k`)** | **`unum-cloud/USearch`** | Verified `HEAD`, `Apache-2.0` | SIMD HNSW with Rust bindings when corpus outgrows brute-force `sqlite-vec`. |
| **Best Full-Text Code/Archive Search** | **`quickwit-oss/tantivy`** | Verified `HEAD`, `MIT` | Pure Rust Lucene-class BM25 engine. |
| **Best Temporal & Learning Memory Architecture** | **`Graphiti`** (bi-temporal edges) + **`Hindsight`** (4-tier) | `Apache-2.0` | Adapt both schemas directly into Orchestra SQLite rather than deploying Neo4j/Postgres. |

## 5. Security, Sandboxing & Verification
| Role | Winner | Verified Commit / License | Why It Wins |
|---|---|---|---|
| **Best Linux OS Sandbox** | **`containers/bubblewrap`** (`0.13.1` live) | `LGPL-2.0+` | Unprivileged `--unshare-all --clearenv`, `<15 ms` startup, already verified on CachyOS. |
| **Best Cross-Platform Plugin Sandbox** | **`bytecodealliance/wasmtime`** + **`pydantic/monty`** | `Apache-2.0` / `MIT` | Capability-based WASI + memory-capped Python on Linux, Windows, and macOS. |
| **Best Skill / MCP Pre-Install Scanner** | **`VirusTotal/yara-x`** + **`NVIDIA/SkillSpector`** | `4d30e6e6` (`BSD-3`) / `01e8c1d5` (`Apache-2.0`) | Native Rust YARA engine + curated AI skill/prompt-exfiltration rules + OSV checks. |
| **Best Policy Engine** | **`cedar-policy/cedar`** | `48982583` (`Apache-2.0`) | Formally verified Rust `permit`/`forbid` authorization engine. |
| **Best Verification Stack** | **`proptest` + `kani` + `cargo-mutants` + `RustSec`** | `MIT` / `Apache-2.0` | Property testing + formal bounded proofs + mutation testing + CVE auditing. |

## 6. Offline Voice, Android Automation, Web Intel, Distributed & Workflows
| Capability | Best Overall | Best Lightweight / Rust-Native | Restricted / Rejected |
|---|---|---|---|
| **Offline Voice (JARVIS)** | **`sherpa-onnx`** + **`Moonshine`** + **`Kokoro-82M`** + **`Silero VAD`** (`Apache-2.0/MIT`) | **`TinyASR`** + **`neutts-mini-1`** (`37M`) + **`RNNoise`** | `Piper` (`GPL-3.0`, external CLI only) |
| **Android Automation** | **`notef-neighbor/musedive-android`** (`7aceac2d`, `Apache-2.0`) | Adapted Kotlin `AccessibilityService` (strip Meta relay) | Meta/Muse cloud relay (rejected) |
| **Web Extraction** | **`Trafilatura`** (`Apache-2.0`) + **`Docling`** (`MIT`) + **`Scrapling`** (`BSD-3`) | Native Rust HTTP + allowlisted JSON/Atom APIs first | `Lightpanda`, `Firecrawl`, `SearXNG` (`AGPL-3.0`, external subprocess/HTTP only) |
| **Distributed P2P** | **`n0-computer/iroh`** (`8c8b4be4`, `Apache-2.0/MIT`) | `Quinn` QUIC (Ed25519 mutual auth, zero Tailscale) | `Petals` / `exo` over WiFi (high latency) |
| **Workflow Automation** | **`Activepieces`** (`8bc91339`, `MIT`) / **`Windmill`** (`94ef101f`, `Apache-2.0`) | Orchestra Svelte Flow + `mission.rs` SQLite durable journal | `n8n` (`SOURCE-AVAILABLE` SUL), `Restate` server (`BSL-1.1`) |
| **Creative & Scientific** | **`Blender`** + **`FFmpeg`** + **`Typst`** (`Apache-2.0`) + **`SymPy`/`Polars`/`OR-Tools`** | Pure-Rust **`Typst`** + **`Polars`** + **`Z3`** | `Bloodshot` (Apple MetalRT only), autonomous real-money trading (prohibited) |
