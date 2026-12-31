# AI Orchestra Omega Infinity — Global Technology Registry (Expanded Best-of-the-Best)

- **Core Technologies Evaluated:** `239` (deduplicated across Categories A–T + MCP/Workflow/Interop/Scientific/Creative)
- **Exact `HEAD` SHA Verified Repositories:** `231`
- **License & Manifest Audits Completed:** `133`
- **Actual Source-Code Files Inspected:** `23` (distinct from `12` recursive file-tree inspections)
- **Companion Machine-Readable Catalogs:** `6,128` MCP servers (`MCP-SERVER-REGISTRY.json`), `1,786` skills (`SKILL-REGISTRY.json`), `2,654` tools + `1,326` app integrations (`UNIVERSAL-TOOL-REGISTRY.json`)

## Priority Tier Distribution
- **P0:** `27`
- **P1:** `89`
- **P2:** `102`
- **P3:** `19`
- **REJECTED:** `2`

## Master Core Technology Registry

| Priority | Technology | Category | Verified Commit | License | Strategy / Notes |
|---|---|---|---|---|---|
| **P0** | [Tree-sitter](https://github.com/tree-sitter/tree-sitter) | F. Context | `e0754b4c2b` | MIT (LICENSE) | Enables AST symbol maps, exact repo maps, and safe structured edits |
| **P0** | [Kokoro-82M TTS](https://github.com/hexgrad/kokoro) | L. Voice | `dfb907a02b` | Apache-2.0 (LICENSE) | 82M param Apache-2.0 TTS; runs fast on CPU & Android |
| **P0** | [sqlite-vec](https://github.com/asg017/sqlite-vec) | D. Memory / P. Knowledge | `04d28bd217` | Apache-2.0 (LICENSE-APACHE) | Zero-dep pure C SQLite vector extension; runs in Rust + Android SQLite |
| **P0** | [sherpa-onnx (Next-gen Kaldi)](https://github.com/k2-fsa/sherpa-onnx) | L. Voice | `0cb2a37b8e` | Apache-2.0 (LICENSE) | Single Apache-2.0 runtime covers Moonshine/Whisper STT, Kokoro/VITS TTS, Silero VAD, KWS |
| **P0** | [Moonshine STT](https://github.com/moonshine-ai/moonshine) | L. Voice | `d8d8fa29d0` | MIT (LICENSE) | MIT licensed; built specifically for live streaming edge voice commands |
| **P0** | [Silero VAD](https://github.com/snakers4/silero-vad) | L. Voice | `446da2ad95` | MIT (LICENSE) | ~2 MB ONNX model; industry standard for low-power VAD |
| **P0** | [VirusTotal YARA-X](https://github.com/VirusTotal/yara-x) | H. Security / I. Security | `4d30e6e62e` | BSD-3-Clause (LICENSE) | Pure Rust rewrite of YARA; BSD-3-Clause; ideal for Skill Shield |
| **P0** | [Bubblewrap](https://github.com/containers/bubblewrap) | I. Security | `10041dc38b` | CUSTOM/CHECK (LICENSE: COPYING) | Verified unprivileged --unshare-all on CachyOS; wire into shield exec |
| **P0** | [iroh (n0-computer/iroh)](https://github.com/n0-computer/iroh) | M. Distributed | `8c8b4be4f9` | Apache-2.0 (LICENSE-APACHE) | Zero-config NAT-traversing encrypted QUIC with Ed25519 node identity; pure Rust |
| **P0** | [llama.cpp](https://github.com/ggml-org/llama.cpp) | B. Inference | `fb64e154a6` | MIT (LICENSE) | Pinned b13712 (0376b39f); verified 65.94 tok/s on Pixel 10 CPU |
| **P0** | [Pydantic Monty (Rust Python Sandbox)](https://github.com/pydantic/monty) | I. Security / E. Harness | `14ddf4b87f` | MIT (LICENSE) | NEW DISCOVERY (GitHub Trending Rust, 10.4k stars): Rust-written Python sandbox for AI code |
| **P0** | [RustSec / cargo-audit](https://github.com/rustsec/rustsec) | H. Security | `de08b889f2` | Apache-2.0/MIT | Direct Cargo.lock vulnerability auditing |
| **P0** | [Proptest](https://github.com/proptest-rs/proptest) | O. Verification | `70cf37d46b` | MIT/Apache-2.0 | High ROI for security parsers (cli_args, forge_fs, mcp, sandbox) |
| **P0** | [Harness² (google-research/harness2)](https://github.com/google-research/harness2) | E. Harness | `6868817518` | Apache-2.0 (LICENSE) | Compact 72-file Apache-2.0 ref: dual-recursion harness improvement with frozen weights |
| **P0** | [jcode (Rust Coding Agent Harness)](https://github.com/1jehuang/jcode) | E. Harness | `3cfcccca63` | MIT (LICENSE) | NEW DISCOVERY (GitHub Trending Rust, 24k+ stars): crates/jcode-agent-runtime |
| **P0** | [NVIDIA SkillSpector](https://github.com/NVIDIA/SkillSpector) | H. Security | `01e8c1d51f` | Apache-2.0 (LICENSE) | Static + YARA + OSV.dev scanner for AI agent skills & MCP plugins |
| **P0** | [MuseDive Android](https://github.com/notef-neighbor/musedive-android) | J. Android | `7aceac2de2` | Apache-2.0 (LICENSE) | Source-audited (165 Kotlin files, Apache-2.0); strip Meta/Muse relay, add Shield consent+cancel |
| **P0** | [LiteRT-LM](https://github.com/google-ai-edge/LiteRT-LM) | B. Inference / J. Android | `fc17a81321` | Apache-2.0 (LICENSE) | Google AI Edge LLM runtime; Apache-2.0; includes Rust Cargo.toml & constrained tool decoding |
| **P0** | [Goose (aaif-goose/goose)](https://github.com/aaif-goose/goose) | E. Harness | `250d77def3` | Apache-2.0 (LICENSE) | Already audited at 250d77de; Strategy C rejected (1,108 crates too heavy) |
| **P0** | [rust-sdk](https://github.com/modelcontextprotocol/rust-sdk) | MCP Ecosystem | `24a79350ee` | Apache-2.0 (LICENSE) | Native Rust MCP SDK crate for Nexus gateway |
| **P0** | [serena](https://github.com/oraios/serena) | Context / Coding | `8fbaa08f2e` | MIT (LICENSE) | LSP symbol-level IDE intelligence for coding agents (MIT) |
| **P0** | [ast-grep](https://github.com/ast-grep/ast-grep) | Context / Coding | `bdf1dfd54c` | MIT (LICENSE) | Rust Tree-sitter structural code search & rewrite (MIT) |
| **P0** | [FFmpeg](https://github.com/FFmpeg/FFmpeg) | Creative / Voice | `73c9d5426f` | GPL-2.0 (LICENSE.md) | LGPL/GPL external CLI media & audio transcoding backbone |
| **P0** | [playwright](https://github.com/microsoft/playwright) | Testing / Web | `854ed01775` | Verify before import | Apache-2.0 active E2E desktop/web test framework |
| **P0** | [onnxruntime](https://github.com/microsoft/onnxruntime) | Inference / Voice | `ab4fade329` | MIT (LICENSE) | MIT cross-platform CPU/GPU/NPU ONNX runtime |
| **P0** | [ripgrep](https://github.com/BurntSushi/ripgrep) | Universal Tools | `496a9db8af` | Verify before import | MIT/Unlicense fastest Rust code search CLI |
| **P0** | [tauri](https://github.com/tauri-apps/tauri) | Desktop UI | `c85537e4a1` | Verify before import | MIT/Apache-2.0 active Orchestra desktop native shell |
| **P1** | [Aider](https://github.com/Aider-AI/aider) | E. Harness / F. Context | `5dc9490bb3` | Apache-2.0 | PageRank Tree-sitter repo map is the gold standard for coding context |
| **P1** | [GLiNER](https://github.com/urchade/GLiNER) | G. Web Intel / P. Knowledge | `64eedfb324` | Apache-2.0 (LICENSE) | Zero-shot custom entity extraction; runs fast on CPU/ONNX |
| **P1** | [Cedar Policy Engine](https://github.com/cedar-policy/cedar) | I. Security | `48982583c0` | Apache-2.0 (LICENSE) | AWS/open-source Rust policy engine with formal verification |
| **P1** | [USearch](https://github.com/unum-cloud/USearch) | D. Memory / P. Knowledge | `6c0fe56fa2` | Apache-2.0 (LICENSE) | SIMD-accelerated single-header HNSW with Rust bindings |
| **P1** | [Trafilatura](https://github.com/adbar/trafilatura) | G. Web Intel | `202dca863d` | Apache-2.0 (LICENSE) | Best-in-class boilerplate removal + metadata/citation extraction |
| **P1** | [Samply](https://github.com/mstange/samply) | N. Perf | `4b2876bcfe` | Apache-2.0 (LICENSE-APACHE) | Best low-overhead sampling profiler on Linux |
| **P1** | [Criterion.rs](https://github.com/bheisler/criterion.rs) | N. Perf / O. Testing | `3dbc6c618a` | Apache-2.0/MIT | Rigorous regression detection |
| **P1** | [OpenAI Codex CLI](https://github.com/openai/codex) | E. Harness | `cfbdbdcc4a` | Apache-2.0 | Rust CLI with Landlock/Seatbelt sandboxing & clean diff approvals |
| **P1** | [PageIndex](https://github.com/VectifyAI/PageIndex) | F. Context / P. Knowledge | `75804be856` | MIT (LICENSE) | Hierarchical TOC tree reasoning; eliminates chunking loss on specs & docs |
| **P1** | [Gitleaks](https://github.com/gitleaks/gitleaks) | H. Security | `5f6ec56cfa` | MIT (LICENSE) | Fast secret scanner; complement Vault & Shield redaction |
| **P1** | [Google OSV-Scanner](https://github.com/google/osv-scanner) | H. Security | `39c075afd7` | Apache-2.0 (LICENSE) | Official OSV.dev vulnerability scanner |
| **P1** | [Quinn](https://github.com/quinn-rs/quinn) | M. Distributed | `72f03d4621` | Apache-2.0/MIT | Battle-tested pure Rust QUIC |
| **P1** | [cargo-nextest](https://github.com/nextest-rs/nextest) | N. Perf / O. Testing | `414099d78d` | Apache-2.0/MIT | Eliminates cross-test state pollution |
| **P1** | [Tantivy](https://github.com/quickwit-oss/tantivy) | D. Memory / G. Web / P. Knowledge | `472077abd0` | MIT (LICENSE) | Lucene-class pure Rust BM25 search engine |
| **P1** | [Ponytail](https://github.com/DietrichGebert/ponytail) | F. Context / E. Harness | `c01848810e` | MIT (LICENSE) | YAGNI decision ladder cuts unnecessary code and token waste |
| **P1** | [Wasmtime](https://github.com/bytecodealliance/wasmtime) | I. Security | `2984ebe33c` | Apache-2.0 (LICENSE) | Capability-based WASI sandbox for untrusted plugins/tools |
| **P1** | [whisper.cpp](https://github.com/ggml-org/whisper.cpp) | L. Voice | `c331e9ca30` | MIT | Higher accuracy for long dictation; Moonshine faster for short JARVIS commands |
| **P1** | [Qwen4-35B-A3B](https://huggingface.co/Qwen/Qwen4-35B-A3B) | A. Models | N/A (Model/Paper) | Apache-2.0 (HF) | 3B active MoE multimodal; top HF trending (583k+ dl); ideal for 24GB RTX 5090 Laptop |
| **P1** | [GEPA (Genetic-Pareto Optimizer)](https://github.com/gepa-ai/gepa) | E. Harness | `787d151907` | MIT (LICENSE) | Reflective trace diagnosis + Pareto frontier; 35x fewer rollouts than RL |
| **P1** | [XCap](https://github.com/nashaofu/xcap) | K. Desktop Use | `ca72fdd6cf` | Apache-2.0 (LICENSE) | Pure Rust cross-platform screen/window capture |
| **P1** | [Hotpath Rust Profiler](https://github.com/pawurb/hotpath) | N. Perf | `c679c8ff35` | MIT (LICENSE.txt) | NEW DISCOVERY: zero-overhead when disabled; CI regression gate |
| **P1** | [cargo-mutants](https://github.com/sourcefrog/cargo-mutants) | O. Verification | `a7a932249b` | MIT (LICENSE) | Directly exposes weak security assertions |
| **P1** | [Harbor (Terminal-Bench Framework)](https://github.com/harbor-framework/harbor) | O. Verification / E. Harness | `40e942491c` | Apache-2.0 (LICENSE) | Replaces ad-hoc agent testing with real Terminal-Bench/SWE tasks |
| **P1** | [Promptfoo](https://github.com/promptfoo/promptfoo) | H. Security / O. Testing | `15b41af8dd` | MIT | Standardized LLM red-teaming & regression evals |
| **P1** | [Enigo](https://github.com/enigo-rs/enigo) | K. Desktop Use | `24beca2abf` | MIT (LICENSE) | Requires explicit user consent & Emergency Stop kill-switch |
| **P1** | [mold Linker](https://github.com/rui314/mold) | N. Perf | `b5a9409eb9` | MIT | Zero runtime impact; pure dev velocity win |
| **P1** | [NVIDIA-Nemotron-Labs-Dory2.0-4B-GGUF](https://huggingface.co/nvidia/NVIDIA-Nemotron-Labs-Dory2.0-4B-GGUF) | A. Models | N/A (Model/Paper) | NVIDIA Open Model | 4B GGUF fits 15 GiB laptop & 12 GiB Pixel 10 |
| **P1** | [Docling](https://github.com/docling-project/docling) | G. Web Intel / Q. Multimodal | `1576517131` | MIT (LICENSE) | IBM/LF AI MIT document layout + table extraction to clean Markdown/JSON |
| **P1** | [Stanford OpenJarvis](https://github.com/open-jarvis/OpenJarvis) | J. Android / L. Voice | `5e15339ef6` | Apache-2.0 (LICENSE) | Stanford SAIL/Hazy Research local-first personal agent architecture |
| **P1** | [Hindsight (Biomimetic Agent Memory)](https://github.com/vectorize-io/hindsight) | P. Knowledge | `fc7ea87f38` | MIT (LICENSE) | Separates world facts, tool-failure experiences & evolving mental models |
| **P1** | [Scrapling](https://github.com/D4Vinci/Scrapling) | G. Web Intel | `5ada7ab81b` | BSD-3-Clause (LICENSE) | Self-healing element relocation when site DOM changes |
| **P1** | [Graphiti](https://github.com/getzep/graphiti) | G. Web Intel / P. Knowledge | `dddb835bc2` | Apache-2.0 (LICENSE) | Bi-temporal edges (valid_at/invalid_at) avoid stale facts without needing Neo4j |
| **P1** | [Kani Rust Verifier](https://github.com/model-checking/kani) | O. Verification | `b08ec60ca0` | Apache-2.0 (LICENSE-APACHE) | Ideal for verifying memory-admission arithmetic & approval state machine |
| **P1** | [TelegramMessenger/TinyASR](https://huggingface.co/TelegramMessenger/TinyASR) | A. Models / L. Voice | N/A (Model/Paper) | Check HF card | NEW DISCOVERY (HF #1 trending): ultra-compact edge ASR |
| **P1** | [neuphonic/neutts-mini-1](https://huggingface.co/neuphonic/neutts-mini-1) | A. Models / L. Voice | N/A (Model/Paper) | Check HF card | NEW DISCOVERY (HF trending): 37M param mobile/edge TTS |
| **P1** | [OpenVINO GenAI](https://github.com/openvinotoolkit/openvino.genai) | B. Inference / C. Hardware | `30751a541b` | Apache-2.0 (LICENSE) | Official Intel CPU/iGPU/NPU runtime; Linux NPU driver compatible |
| **P1** | [Nemotron-Labs-Cascade-3-30B-A3B](https://huggingface.co/nvidia/Nemotron-Labs-Cascade-3-30B-A3B) | A. Models | N/A (Model/Paper) | NVIDIA Open Model | 30B/3B active reasoning MoE; strong Blackwell fit |
| **P1** | [HyperFlare Inference](https://github.com/NVIDIA/hyperflare-inference) | B. Inference | `73a95ac8c2` | Apache-2.0 (LICENSE) | NEW DISCOVERY: Zero-Python Rust serving runtime (eos/src/{ioring,completion}.rs) + CUDA graphs |
| **P1** | [Basalt](https://github.com/jesdga95/basalt) | B. Inference | `cc03327b16` | MIT (LICENSE) | RTX 5090 Blackwell MoE hot/cold expert spilling + NVFP4; source-audited |
| **P1** | [servers](https://github.com/modelcontextprotocol/servers) | MCP Ecosystem | `aeb33c4a7f` | Verify before import | Official MCP reference server patterns |
| **P1** | [inspector](https://github.com/modelcontextprotocol/inspector) | MCP Ecosystem | `71cb25b2b4` | Verify before import | Dev tool for debugging & validating MCP schemas |
| **P1** | [mcp-context-forge](https://github.com/IBM/mcp-context-forge) | MCP Ecosystem | `336b7f350a` | Apache-2.0 (LICENSE) | Architecture reference for enterprise MCP+A2A gateway |
| **P1** | [fastmcp](https://github.com/jlowin/fastmcp) | MCP Ecosystem | `dc4be555c7` | Apache-2.0 (LICENSE) | Python MCP sidecar framework |
| **P1** | [mcp-gateway](https://github.com/docker/mcp-gateway) | MCP Ecosystem | `4b5180c5ba` | MIT (LICENSE) | Containerized MCP isolation reference |
| **P1** | [mcp-registry](https://github.com/docker/mcp-registry) | MCP Ecosystem | `7acac06194` | MIT (LICENSE) | Curated MCP catalog feed for Technology Scout |
| **P1** | [agents](https://github.com/cloudflare/agents) | Code Mode / MCP | `1e22659ab1` | MIT (LICENSE) | Algorithm reference: Code Mode sandboxed multi-tool orchestration |
| **P1** | [context7](https://github.com/upstash/context7) | Context / Docs | `b7915d6cb5` | MIT (LICENSE) | Up-to-date library documentation retrieval via MCP |
| **P1** | [activepieces](https://github.com/activepieces/activepieces) | Workflow Automation | `8bc913399f` | MIT (LICENSE) | MIT-licensed open-source workflow connector architecture |
| **P1** | [windmill](https://github.com/windmill-labs/windmill) | Workflow Automation | `94ef101f03` | Apache-2.0 (LICENSE) | Apache-2.0 script-to-workflow & approval engine |
| **P1** | [temporal](https://github.com/temporalio/temporal) | Workflow Automation | `3d5633b060` | MIT (LICENSE) | MIT durable execution architecture reference |
| **P1** | [A2A](https://github.com/a2aproject/A2A) | Agent Interop | `bdd9c9edfa` | Apache-2.0 (LICENSE) | Apache-2.0 Agent-to-Agent discovery & task delegation protocol |
| **P1** | [ag-ui](https://github.com/ag-ui-protocol/ag-ui) | Agent Interop / UI | `803a026ad7` | MIT (LICENSE) | MIT Agent-User Interaction event streaming standard |
| **P1** | [opentelemetry-rust](https://github.com/open-telemetry/opentelemetry-rust) | Observability | `853749f98f` | Apache-2.0 (LICENSE) | Apache-2.0 native Rust structured tracing for Observatory |
| **P1** | [mimalloc](https://github.com/microsoft/mimalloc) | Memory / Perf | `2ee7ccfd89` | MIT (LICENSE) | MIT high-perf Rust global allocator candidate |
| **P1** | [loom](https://github.com/tokio-rs/loom) | Verification | `d450c264e1` | MIT (LICENSE) | MIT Rust concurrency permutation model checker |
| **P1** | [miri](https://github.com/rust-lang/miri) | Verification | `31b71a7689` | Apache-2.0 (LICENSE-APACHE) | MIT/Apache-2.0 Rust undefined-behavior interpreter for unsafe FFI |
| **P1** | [z3](https://github.com/Z3Prover/z3) | Verification / Math | `45fb41210a` | MIT (LICENSE.txt) | MIT SMT solver for formal policy & scheduling proofs |
| **P1** | [inspect_ai](https://github.com/UKGovernmentBEIS/inspect_ai) | Verification / Eval | `938120595b` | MIT (LICENSE) | MIT UK AISI agent safety & capability evaluation framework |
| **P1** | [grype](https://github.com/anchore/grype) | Defensive Security | `be23f5f7a9` | Apache-2.0 (LICENSE) | Apache-2.0 container/SBOM vulnerability scanner |
| **P1** | [syft](https://github.com/anchore/syft) | Defensive Security | `27ab970e6e` | Apache-2.0 (LICENSE) | Apache-2.0 SBOM generator for Orchestra releases |
| **P1** | [podman](https://github.com/containers/podman) | Security Isolation | `61d45a5d11` | Apache-2.0 (LICENSE) | Apache-2.0 rootless container runtime for isolated MCP/sidecars |
| **P1** | [scorecard](https://github.com/ossf/scorecard) | Supply Chain | `c86e306abc` | Apache-2.0 (LICENSE) | Apache-2.0 OpenSSF repo security posture scoring for Scout |
| **P1** | [core](https://github.com/home-assistant/core) | Smart Home / IoT | `ece1f0cf5d` | Apache-2.0 (LICENSE.md) | Apache-2.0 local-first smart home integration via REST/WS |
| **P1** | [rumqtt](https://github.com/bytebeamio/rumqtt) | Smart Home / IoT | `e886a78893` | Apache-2.0 (LICENSE) | Apache-2.0 pure-Rust MQTT client/broker for local IoT |
| **P1** | [blender](https://github.com/blender/blender) | Creative | `95f67f8d77` | CUSTOM/CHECK (COPYING) | GPL-3.0 external CLI/Python headless 3D/rendering engine |
| **P1** | [sympy](https://github.com/sympy/sympy) | Science / Math | `5a9d56ac59` | BSD-3-Clause (LICENSE) | BSD symbolic algebra solver for verified math reasoning |
| **P1** | [scipy](https://github.com/scipy/scipy) | Science / Math | `331774d43e` | BSD-3-Clause (LICENSE.txt) | BSD scientific & numerical computing library |
| **P1** | [datafusion](https://github.com/apache/datafusion) | Data / Memory | `f906d79668` | Apache-2.0 (LICENSE.txt) | Apache-2.0 native Rust Arrow SQL query engine |
| **P1** | [syncthing](https://github.com/syncthing/syncthing) | Distributed | `3660f2d626` | MPL-2.0 (LICENSE) | MPL-2.0 external P2P file sync comparator |
| **P1** | [rnnoise](https://github.com/xiph/rnnoise) | Offline Voice | `70f1d256ac` | BSD-3-Clause (COPYING) | BSD-3-Clause lightweight CPU neural noise suppression |
| **P1** | [openWakeWord](https://github.com/dscripka/openWakeWord) | Offline Voice | `368c03716d` | Apache-2.0 (LICENSE) | Apache-2.0 custom offline wake-word detection |
| **P1** | [console](https://github.com/tokio-rs/console) | Software Perf | `b59758e5a6` | Verify before import | MIT async task/lock diagnostics for Rust |
| **P1** | [flamegraph](https://github.com/flamegraph-rs/flamegraph) | Software Perf | `57c8f56ce5` | Verify before import | Apache-2.0/MIT easy CPU flamegraph generation |
| **P1** | [OpenHands](https://github.com/All-Hands-AI/OpenHands) | Agent Harness | `0451ea0a9d` | MIT (LICENSE) | MIT autonomous SWE agent & sandbox architecture reference |
| **P1** | [flash-attention](https://github.com/Dao-AILab/flash-attention) | Inference | `928cdea0aa` | BSD-3-Clause (LICENSE) | BSD-3-Clause IO-aware exact attention kernels |
| **P1** | [attack-stix-data](https://github.com/mitre-attack/attack-stix-data) | Defensive Security | `1a83e72713` | Verify before import | Apache-2.0 structured adversary TTP knowledge base |
| **P1** | [atlas-data](https://github.com/mitre-atlas/atlas-data) | Defensive Security | `779ecb9dfe` | Verify before import | Apache-2.0 AI/ML threat matrix for Shield threat modeling |
| **P1** | [sigma](https://github.com/SigmaHQ/sigma) | Defensive Security | `7e5653f48a` | Verify before import | DRL-1.1 generic SIEM detection rules |
| **P1** | [everything-claude-code](https://github.com/affaan-m/everything-claude-code) | Skills Ecosystem | `1ac9ecb178` | MIT (LICENSE) | MIT Everything Claude Code skill/hook collection reference |
| **P1** | [skills](https://github.com/anthropics/skills) | Skills Ecosystem | `719bc4d770` | Verify before import | Official SKILL.md specification & reference skills |
| **P1** | [awesome-agent-skills](https://github.com/VoltAgent/awesome-agent-skills) | Skills Ecosystem | `0a51e4a416` | Verify before import | Curated 1,460+ agent skills catalog |
| **P1** | [rig](https://github.com/0xPlaygrounds/rig) | Agent Harness | `9c6b251045` | MIT (LICENSE) | MIT pure-Rust modular LLM/agent crate |
| **P1** | [ratatui](https://github.com/ratatui/ratatui) | UI / Terminal | `6db589aae4` | MIT (LICENSE) | MIT pure-Rust TUI library for lightweight CLI dashboards |
| **P1** | [fd](https://github.com/sharkdp/fd) | Universal Tools | `d5e53849ce` | Verify before import | MIT/Apache-2.0 fast gitignore-aware file finder |
| **P1** | [jq](https://github.com/jqlang/jq) | Universal Tools | `84882169b9` | Verify before import | MIT deterministic JSON processor |
| **P1** | [yq](https://github.com/mikefarah/yq) | Universal Tools | `40e1ac0958` | Verify before import | MIT deterministic YAML/TOML processor |
| **P1** | [fzf](https://github.com/junegunn/fzf) | Universal Tools | `f344eab223` | Verify before import | MIT fuzzy finder |
| **P1** | [typst](https://github.com/typst/typst) | Creative / Docs | `172df910ad` | Apache-2.0 (LICENSE) | Apache-2.0 fast pure-Rust programmatic PDF/report typesetting |
| **P1** | [DFlash (Block Diffusion Speculative Decoding)](https://github.com/z-lab/dflash) | B. Inference | `1a3834c3bc` | MIT (LICENSE) | ICML 2026 (arXiv:2602.06036): >6x lossless speedup via block diffusion drafter |
| **P2** | [Polars](https://github.com/pola-rs/polars) | R. Quant / Science | `b520bc63e5` | MIT | Ideal for local scientific/financial CSV/Parquet analysis |
| **P2** | [Sigstore Cosign](https://github.com/sigstore/cosign) | I. Security | `f3f035b910` | Apache-2.0 | Keyless/keyed artifact signing & verification |
| **P2** | [Optuna](https://github.com/optuna/optuna) | R. Science / E. Harness | `9fa7c90e43` | MIT | Great for automated RTX 5090 & Pixel 10 profile tuning |
| **P2** | [DuckDB](https://github.com/duckdb/duckdb) | D. Memory / R. Quant | `963fdefcd1` | MIT | Best embedded analytical DB for quant & benchmark telemetry |
| **P2** | [cargo-bloat](https://github.com/RazrFalcon/cargo-bloat) | N. Perf | `69ccabda2b` | MIT | Keeps Orchestra binary lean |
| **P2** | [Aqua Trivy](https://github.com/aquasecurity/trivy) | H. Security | `fc4a3ddbc1` | Apache-2.0 | Strong SBOM + vulnerability scanning |
| **P2** | [Eclipse Zenoh](https://github.com/eclipse-zenoh/zenoh) | M. Distributed | `ad7fd91dfb` | Apache-2.0 (LICENSE) | Strong edge pub/sub; iroh is simpler for point-to-point personal devices |
| **P2** | [Google OR-Tools](https://github.com/google/or-tools) | R. Science / C. Hardware | `b85fcd789a` | Apache-2.0 | Valuable for scientific optimization tasks |
| **P2** | [Fjall](https://github.com/fjall-rs/fjall) | D. Memory / P. Knowledge | `394db87fd9` | Apache-2.0 (LICENSE-APACHE) | Pure Rust RocksDB alternative; keep SQLite primary |
| **P2** | [Semgrep](https://github.com/semgrep/semgrep) | H. Security | `1ddf67633d` | LGPL-2.1 | Great SAST gate for autonomous code patches |
| **P2** | [Mozilla/getsops SOPS](https://github.com/getsops/sops) | I. Security | `819f91c328` | MPL-2.0 | Vault already handles local secrets; SOPS good for Git-stored configs |
| **P2** | [sccache](https://github.com/mozilla/sccache) | N. Perf | `dd8864438a` | Apache-2.0 | Helpful for Singularity parallel Git worktrees |
| **P2** | [Free LLM API Directories](https://github.com/open-free-llm-api/awesome-freellm-apis) | S. Cloud | `6d9795280d` | MIT | Enforce strict zero-cost quota & privacy filter before any remote call |
| **P2** | [vLLM](https://github.com/vllm-project/vllm) | B. Inference | `a330e213f5` | Apache-2.0 | Mature continuous batching server; too heavy for 15GB laptop |
| **P2** | [SGLang](https://github.com/sgl-project/sglang) | B. Inference | `c50c3a8bc3` | Apache-2.0 | RadixAttention prefix reuse benchmark leader |
| **P2** | [HuggingFace Candle](https://github.com/huggingface/candle) | B. Inference | `e3e84bdddd` | Apache-2.0/MIT | Great for in-process Rust embedding/reranker/VAD models |
| **P2** | [LanceDB](https://github.com/lancedb/lancedb) | D. Memory / P. Knowledge | `3ef92c3fde` | Apache-2.0 | Great for huge multimodal datasets; too heavy for minimal rust-core right now |
| **P2** | [DSPy](https://github.com/stanfordnlp/dspy) | E. Harness | `c4e2fbddae` | MIT | Keep outside rust-core; use only in offline eval scripts |
| **P2** | [Repomix](https://github.com/yamadashy/repomix) | F. Context | `1b9aa36bcb` | MIT (LICENSE) | Good gitignore-respecting repo packing + security secret-check pattern |
| **P2** | [LightRAG](https://github.com/HKUDS/LightRAG) | G. Web Intel / P. Knowledge | `df498b73c5` | MIT | Dual-level entity+theme retrieval fits local SQLite+sqlite-vec |
| **P2** | [changedetection.io](https://github.com/dgtlmoon/changedetection.io) | G. Web Intel | `5d405fbb61` | Apache-2.0 | Study diff/watch triggers; implement lightweight Rust watcher in Scout |
| **P2** | [RSSHub](https://github.com/DIYgod/RSSHub) | G. Web Intel | `d596c703bd` | MIT | Useful for release/advisory feeds without scraping |
| **P2** | [Piper TTS (piper1-gpl)](https://github.com/OHF-Voice/piper1-gpl) | L. Voice | `5c537beb36` | GPL-3.0 (COPYING) | LICENSE BLOCKER for linking (GPL-3.0); Kokoro-82M (Apache-2.0) is superior & permissive |
| **P2** | [Pipecat](https://github.com/pipecat-ai/pipecat) | L. Voice | `7d96b51127` | BSD-2-Clause | Study duplex frame-pipeline architecture; keep runtime native Rust/Kotlin |
| **P2** | [Anarlog (Local-First AI Meeting Notepad)](https://github.com/fastrepl/anarlog) | T. Unexplored (UX/Audio) | `5a3df866b8` | Check repo | Demonstrates bot-free local meeting transcription + SQLite UX in Rust |
| **P2** | [ExecuTorch](https://github.com/pytorch/executorch) | B. Inference / J. Android | `50b052eb73` | BSD-3-Clause | Strong ARM XNNPACK performance; LiteRT-LM better aligned with Pixel 10 |
| **P2** | [SearXNG](https://github.com/searxng/searxng) | G. Web Intel | `34c1913423` | AGPL-3.0 (LICENSE) | AGPL-3.0: run only as external local container/service via HTTP JSON API |
| **P2** | [GLiNKER](https://github.com/Knowledgator/GLinker) | G. Web Intel / P. Knowledge | `a781ca53d0` | Apache-2.0 | Zero-shot entity linking for GraphRAG pipelines |
| **P2** | [NautilusTrader](https://github.com/nautechsystems/nautilus_trader) | R. Quant | `1f4e20a459` | LGPL-3.0 | LGPL-3.0; never enable autonomous live trading |
| **P2** | [FlashInfer](https://github.com/flashinfer-ai/flashinfer) | B. Inference | `ab0b90142d` | Apache-2.0 | Industry-standard paged attention & FP4/FP8 kernels |
| **P2** | [OpenCode](https://github.com/anomalyco/opencode) | E. Harness | `71b3473cb3` | MIT | Strong LSP + multi-provider UX patterns |
| **P2** | [NVIDIA Garak](https://github.com/NVIDIA/garak) | H. Security | `c4f36935c6` | Apache-2.0 | Comprehensive LLM red-teaming scanner |
| **P2** | [Firecracker](https://github.com/firecracker-microvm/firecracker) | I. Security | `4c43556223` | Apache-2.0 | Requires /dev/kvm; keep bwrap default, Firecracker optional tier |
| **P2** | [Mem0](https://github.com/mem0ai/mem0) | P. Knowledge | `01e71093f8` | Apache-2.0 | Hindsight + Graphiti + sqlite-vec cover more cleanly |
| **P2** | [TensorRT-LLM](https://github.com/NVIDIA/TensorRT-LLM) | B. Inference | `f7739aae15` | Apache-2.0 | Heavy build/engine compilation; HyperFlare preferred for local agent UX |
| **P2** | [Microsoft PyRIT](https://github.com/Azure/PyRIT) | H. Security | `bec7cb5d60` | MIT | Multi-turn adversarial risk evaluation |
| **P2** | [Letta (MemGPT)](https://github.com/letta-ai/letta) | P. Knowledge | `8816d3a851` | Apache-2.0 | Adopt memory-block paging concept, not server |
| **P2** | [KTransformers](https://github.com/kvcache-ai/ktransformers) | B. Inference | `ae67a6b0d5` | Apache-2.0 (LICENSE) | CPU/GPU hybrid MoE inference (AMX/AVX-512 + CUDA) |
| **P2** | [WebThinker](https://github.com/RUC-NLPIR/WebThinker) | G. Web Intel | `db387eb326` | MIT | NeurIPS deep web research loop for reasoning models |
| **P2** | [LMCache](https://github.com/LMCache/LMCache) | D. Memory | `feed25df44` | Apache-2.0 (LICENSE) | Multi-tier KV cache reuse across turns & agents |
| **P2** | [Lightpanda Browser](https://github.com/lightpanda-io/browser) | G. Web Intel | `9853c74153` | AGPL-3.0 (LICENSE) | LICENSE BLOCKER for linking/vendoring (AGPL-3.0); CDP subprocess only |
| **P2** | [Strix Security](https://github.com/usestrix/strix) | H. Security | `1435efc26a` | Apache-2.0 (LICENSE) | Adopt finding-validation workflow only; never autonomous exploitation |
| **P2** | [Crawl4AI](https://github.com/unclecode/crawl4ai) | G. Web Intel | `ae5bf8403c` | Apache-2.0 (LICENSE) | Rich LLM-friendly Markdown crawling; heavier than Scrapling |
| **P2** | [UI-TARS Desktop](https://github.com/bytedance/UI-TARS-desktop) | K. Desktop Use | `3ac2cb8d94` | Apache-2.0 | Study visual grounding & action loop; implement natively in Tauri+Rust |
| **P2** | [Muse-Glimmer-1.5-30B](https://huggingface.co/meta-models/Muse-Glimmer-1.5-30B) | A. Models | N/A (Model/Paper) | Check HF card | Trending multimodal 30B; GGUF & GSQ-RCO quant variants exist |
| **P2** | [Microsoft OmniParser](https://github.com/microsoft/OmniParser) | K. Desktop Use | `a25511420c` | MIT (Code) / AGPL-check (YOLO weights) | LICENSE WARNING: code is MIT, check bundled YOLO/icon-detect weight licenses before distribution |
| **P2** | [DSpark (Confidence-Scheduled Speculative Decoding)](https://arxiv.org/abs/2607.05147) | B. Inference | N/A (Model/Paper) | Academic | arXiv:2607.05147: 60-85% speedup under multi-agent concurrency |
| **P2** | [opa](https://github.com/open-policy-agent/opa) | Core Ecosystem | `229de47370` | Verify before import | Verified upstream repository |
| **P2** | [openbao](https://github.com/openbao/openbao) | Core Ecosystem | `6ae31743f5` | Verify before import | Verified upstream repository |
| **P2** | [freqtrade](https://github.com/freqtrade/freqtrade) | Core Ecosystem | `fd9507962b` | Verify before import | Verified upstream repository |
| **P2** | [qlib](https://github.com/microsoft/qlib) | Core Ecosystem | `8a16503731` | Verify before import | Verified upstream repository |
| **P2** | [open-webui](https://github.com/open-webui/open-webui) | Core Ecosystem | `8f8ff29b4c` | Verify before import | Verified upstream repository |
| **P2** | [nsjail](https://github.com/google/nsjail) | Core Ecosystem | `d86985bdfb` | Verify before import | Verified upstream repository |
| **P2** | [composio](https://github.com/ComposioHQ/composio) | Universal Tools | `23b22361f9` | MIT (LICENSE) | OAuth/connector catalog reference (prefer local Rust Nexus) |
| **P2** | [arcade-mcp](https://github.com/ArcadeAI/arcade-mcp) | MCP Ecosystem | `5a76271ed6` | Verify before import | Authenticated MCP tool gateway reference |
| **P2** | [joern](https://github.com/joernio/joern) | Security / Context | `8da69e3e95` | Apache-2.0 (LICENSE) | Code Property Graph (CPG) static vulnerability analysis |
| **P2** | [LLMLingua](https://github.com/microsoft/LLMLingua) | Context Engineering | `2c6af3f84b` | MIT (LICENSE) | Prompt compression research reference |
| **P2** | [n8n](https://github.com/n8n-io/n8n) | Workflow Automation | `c0aa606653` | SOURCE-AVAILABLE (LICENSE.md) | SOURCE-AVAILABLE (SUL): study visual DAG UX only, never vendor |
| **P2** | [node-red](https://github.com/node-red/node-red) | Workflow Automation | `3d7a7c4b74` | Apache-2.0 (LICENSE) | Apache-2.0 event-driven IoT/flow runtime reference |
| **P2** | [kestra](https://github.com/kestra-io/kestra) | Workflow Automation | `ff12b65e88` | Apache-2.0 (LICENSE) | Apache-2.0 declarative YAML workflow orchestrator |
| **P2** | [prefect](https://github.com/PrefectHQ/prefect) | Workflow Automation | `3861234860` | Apache-2.0 (LICENSE) | Apache-2.0 Python dataflow orchestration |
| **P2** | [dagster](https://github.com/dagster-io/dagster) | Workflow Automation | `b1e8728e8b` | Apache-2.0 (LICENSE) | Apache-2.0 asset-centric data pipeline |
| **P2** | [jemalloc](https://github.com/jemalloc/jemalloc) | Memory / Perf | `e9f4620d6d` | BSD-3-Clause (COPYING) | Fragmentation-resistant allocator comparator |
| **P2** | [snmalloc](https://github.com/microsoft/snmalloc) | Memory / Perf | `28004f0ef6` | MIT (LICENSE) | Message-passing allocator research comparator |
| **P2** | [LibAFL](https://github.com/AFLplusplus/LibAFL) | Verification / Security | `369b0b08a1` | Apache-2.0 (LICENSE-APACHE) | Apache-2.0/MIT Rust fuzzing framework for owned parsers |
| **P2** | [lean4](https://github.com/leanprover/lean4) | Verification / Math | `73156decf4` | Apache-2.0 (LICENSE) | Apache-2.0 interactive theorem prover |
| **P2** | [ghidra](https://github.com/NationalSecurityAgency/ghidra) | Defensive Security | `9d4af46580` | Apache-2.0 (LICENSE) | Apache-2.0 reverse engineering & binary auditing workbench |
| **P2** | [rizin](https://github.com/rizinorg/rizin) | Defensive Security | `8c9a66c953` | GPL-3.0 (COPYING) | LGPL-3.0 scriptable binary analysis framework |
| **P2** | [Mobile-Security-Framework-MobSF](https://github.com/MobSF/Mobile-Security-Framework-MobSF) | Defensive Security | `3ac37e74e5` | GPL-3.0 (LICENSE) | Mobile APK static/dynamic security analyzer |
| **P2** | [jadx](https://github.com/skylot/jadx) | Defensive Security | `dafa51001e` | Apache-2.0 (LICENSE) | Apache-2.0 Android DEX/APK decompiler for self-audits |
| **P2** | [zeek](https://github.com/zeek/zeek) | Defensive Security | `13366d62d5` | BSD-3-Clause (COPYING) | BSD network security monitor |
| **P2** | [falco](https://github.com/falcosecurity/falco) | Defensive Security | `7b0da58d85` | Apache-2.0 (LICENSE) | Apache-2.0 Linux eBPF runtime security detection |
| **P2** | [gvisor](https://github.com/google/gvisor) | Security Isolation | `75fbf8ead9` | Apache-2.0 (LICENSE) | Apache-2.0 user-space kernel sandbox |
| **P2** | [in-toto](https://github.com/in-toto/in-toto) | Supply Chain | `e352b43ad7` | Apache-2.0 (LICENSE) | Apache-2.0 build-step attestation framework |
| **P2** | [guac](https://github.com/guacsec/guac) | Supply Chain | `f742ccd416` | Apache-2.0 (LICENSE) | Apache-2.0 SBOM & dependency graph analysis |
| **P2** | [nevergrad](https://github.com/facebookresearch/nevergrad) | Science / Optimization | `9548e292b0` | Verify before import | MIT derivative-free optimization |
| **P2** | [cozo](https://github.com/cozodb/cozo) | Memory / Graph | `481af058ab` | MPL-2.0 (LICENSE.txt) | MPL-2.0 embedded Datalog graph+vector DB (check MPL boundary) |
| **P2** | [qdrant](https://github.com/qdrant/qdrant) | Memory / Vector | `59dc45d102` | Apache-2.0 (LICENSE) | Apache-2.0 Rust vector DB (server-based; sqlite-vec preferred locally) |
| **P2** | [nats-server](https://github.com/nats-io/nats-server) | Distributed | `1644187440` | Apache-2.0 (LICENSE) | Apache-2.0 lightweight messaging broker |
| **P2** | [rust-libp2p](https://github.com/libp2p/rust-libp2p) | Distributed | `0ab84a8aed` | MIT (LICENSE) | MIT P2P networking stack (iroh simpler for personal devices) |
| **P2** | [livekit](https://github.com/livekit/livekit) | Voice / RTC | `59d5b8cc0c` | Apache-2.0 (LICENSE) | Apache-2.0 WebRTC duplex audio server |
| **P2** | [OpenAdapt](https://github.com/OpenAdaptAI/OpenAdapt) | Desktop Use | `ff41329e00` | Verify before import | MIT GUI workflow recording/replay reference |
| **P2** | [OSWorld](https://github.com/xlang-ai/OSWorld) | Desktop Use / Eval | `d8fa07996d` | Verify before import | Apache-2.0 desktop computer-use benchmark suite |
| **P2** | [firecrawl](https://github.com/mendableai/firecrawl) | Web Intelligence | `dc89231329` | AGPL-3.0 (LICENSE) | AGPL-3.0 external crawl service ONLY (never link/vendor) |
| **P2** | [stagehand](https://github.com/browserbase/stagehand) | Web Intelligence | `5ef2e6f9e0` | MIT (LICENSE) | MIT AI browser automation SDK |
| **P2** | [browser-use](https://github.com/browser-use/browser-use) | Web Intelligence | `fb2d8d0d31` | MIT (LICENSE) | MIT LLM browser control reference |
| **P2** | [scrapy](https://github.com/scrapy/scrapy) | Web Intelligence | `686e4eb6b6` | Verify before import | BSD high-throughput structured web crawler |
| **P2** | [gpt-researcher](https://github.com/assafelovic/gpt-researcher) | Web Intelligence | `4ba90d3d72` | Apache-2.0 (LICENSE) | Apache-2.0 autonomous research pipeline reference |
| **P2** | [open_deep_research](https://github.com/langchain-ai/open_deep_research) | Web Intelligence | `1b7d2e80db` | Verify before import | MIT LangGraph deep research pattern |
| **P2** | [cline](https://github.com/cline/cline) | Agent Harness | `9989d14323` | Apache-2.0 (LICENSE) | Apache-2.0 IDE coding agent UX reference |
| **P2** | [langgraph](https://github.com/langchain-ai/langgraph) | Agent Harness | `b792412387` | MIT (LICENSE) | MIT stateful agent graph reference |
| **P2** | [langmem](https://github.com/langchain-ai/langmem) | Memory | `fe6d15e70d` | Verify before import | MIT episodic/semantic memory API patterns |
| **P2** | [Lean](https://github.com/QuantConnect/Lean) | Financial Research | `8f78048475` | Verify before import | Apache-2.0 institutional algorithmic backtesting engine |
| **P2** | [alpaca-mcp-server](https://github.com/alpacahq/alpaca-mcp-server) | Financial Research | `9daa38cc41` | Verify before import | Paper-trading & market data MCP reference |
| **P2** | [pydantic-ai](https://github.com/pydantic/pydantic-ai) | Agent Harness | `e3cf6250ce` | MIT (LICENSE) | MIT typed Python agent framework |
| **P2** | [bat](https://github.com/sharkdp/bat) | Universal Tools | `902b7eb37f` | Verify before import | MIT/Apache-2.0 syntax-highlighted viewer |
| **P2** | [eza](https://github.com/eza-community/eza) | Universal Tools | `471bfbc7b0` | Verify before import | EUPL-1.2 modern ls replacement |
| **P2** | [zellij](https://github.com/zellij-org/zellij) | UI / Terminal | `f9f665b2fd` | Verify before import | MIT Rust terminal multiplexer |
| **P2** | [nushell](https://github.com/nushell/nushell) | Universal Tools | `1b474c363a` | Verify before import | MIT structured-data Rust shell |
| **P2** | [helix](https://github.com/helix-editor/helix) | Developer Tools | `ffcec2edeb` | Verify before import | MPL-2.0 Rust modal editor with Tree-sitter |
| **P2** | [logseq](https://github.com/logseq/logseq) | Knowledge | `afc15c674e` | Verify before import | AGPL-3.0 local-first outliner (external integration only) |
| **P2** | [zed](https://github.com/zed-industries/zed) | Developer Tools | `653d9b9fb1` | Verify before import | GPL-3.0/Apache-2.0 GPUI performance architecture reference |
| **P3** | [Burn](https://github.com/tracel-ai/burn) | B. Inference | `5bbf6d2d17` | Apache-2.0/MIT | Pure Rust deep learning framework with wgpu backend |
| **P3** | [Restate](https://github.com/restatedev/restate) | E. Harness | `8eb0bd2dd9` | BSL-1.1 (Server) / MIT (SDK) | Server is BSL-1.1 (non-OSI); study durable journal patterns only |
| **P3** | [ArchiveBox](https://github.com/ArchiveBox/ArchiveBox) | G. Web Intel | `faa3a66daa` | MIT | Use lightweight evidence snapshot format instead of full Django app |
| **P3** | [Remotion](https://github.com/remotion-dev/remotion) | Q. Creative | `dbbe0def7c` | Remotion License (Source-Available) | Non-OSI license for companies >3 people; fine for personal use only |
| **P3** | [MLC LLM](https://github.com/mlc-ai/mlc-llm) | B. Inference | `f84d991c7d` | Apache-2.0 | Complex TVM compilation; LiteRT-LM + llama.cpp simpler |
| **P3** | [Mooncake](https://github.com/kvcache-ai/Mooncake) | D. Memory | `506df02ce1` | Apache-2.0 (LICENSE-APACHE) | Overkill for single laptop + phone; valuable architecture reference |
| **P3** | [huginn](https://github.com/huginn/huginn) | Workflow Automation | `9f08167631` | Verify before import | Legacy event-agent watcher (superseded by Technology Scout) |
| **P3** | [opencti](https://github.com/OpenCTI-Platform/opencti) | Defensive Security | `9f2eb0d066` | Apache-2.0 (LICENSE) | Threat intelligence platform (heavy stack) |
| **P3** | [MISP](https://github.com/MISP/MISP) | Defensive Security | `316ebb14cc` | Verify before import | Threat sharing platform |
| **P3** | [wazuh](https://github.com/wazuh/wazuh) | Defensive Security | `80fe1c3d01` | AGPL-3.0 (LICENSE) | Host SIEM/XDR (heavy for personal workstation) |
| **P3** | [kata-containers](https://github.com/kata-containers/kata-containers) | Security Isolation | `79291fbb25` | Apache-2.0 (LICENSE) | Apache-2.0 VM-isolated containers |
| **P3** | [ray](https://github.com/ray-project/ray) | Distributed | `b0190aefc5` | Verify before import | Apache-2.0 cluster compute (overkill for 1 laptop + 1 phone) |
| **P3** | [petals](https://github.com/bigscience-workshop/petals) | Distributed | `22afba627a` | Verify before import | MIT BitTorrent-style distributed LLM (high latency) |
| **P3** | [hummingbot](https://github.com/hummingbot/hummingbot) | Financial Research | `3351adad0a` | Verify before import | Apache-2.0 backtesting reference (no live real-money trading) |
| **P3** | [MFlashKV](https://arxiv.org/abs/2612.09588) | D. Memory | N/A (Model/Paper) | Academic | arXiv:2612.09588: 2-layer lookahead HBM-SSD KV cache |
| **P3** | [exo](https://github.com/exo-explore/exo) | M. Distributed | `a60b95698c` | Apache-2.0 | High WiFi latency penalty; iroh task delegation beats layer-splitting over WiFi |
| **P3** | [Blood Browser](https://github.com/context-dot-dev/blood-browser) | G. Web Intel | `658e97f65d` | Check repo | Too immature/experimental language vs Lightpanda/Playwright |
| **P3** | [OpenUltron](https://github.com/codeWithNitish01/OpenUltron) | J. Android / L. Voice | `a49aefed27` | Apache-2.0 (LICENSE) | Verify license before any code reuse; UX confirmation pattern only |
| **P3** | [Bloodshot](https://github.com/anomalyco/bloodshot) | Q. Creative | `0a23e6dfe1` | Check repo | MetalRT-centric; not Linux/Vulkan ready yet |
| **REJECTED** | [HexStrike AI](https://github.com/0x4m4/hexstrike-ai) | H. Security | `d689933ff5` | MIT | Unrestricted offensive tool MCP violates Shield least-privilege |
| **REJECTED** | [Decepticon](https://github.com/BitterSecurity/Decepticon) | H. Security | `64b1e9af26` | Check repo | Autonomous offensive red-team/C2 platform — prohibited for import |
