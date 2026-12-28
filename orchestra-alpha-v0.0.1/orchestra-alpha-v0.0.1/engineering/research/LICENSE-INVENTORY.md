# AI Orchestra — Global Technology License Inventory

Orchestra's codebase is **Apache-2.0**. Permissive licenses (`Apache-2.0`, `MIT`, `BSD-2/3-Clause`, `ISC`, `Public Domain`) are compatible for direct adaptation/linking with copyright notice preservation. Copyleft (`GPL-3.0`, `AGPL-3.0`) and source-available (`BSL-1.1`, `Remotion`) components **must NEVER be statically linked or vendored** — they are restricted to optional external isolated subprocesses/services or rejected.

## Confirmed Licensing Blockers & Boundary Rules
| Technology | Verified License | Commit | Impact & Policy |
|---|---|---|---|
| `lightpanda-io/browser` | **AGPL-3.0** | `9853c74153` | **BLOCKER for linking/vendoring.** Permitted ONLY as optional external CDP subprocess. |
| `searxng/searxng` | **AGPL-3.0** | Verified `HEAD` | **BLOCKER for embedding.** Permitted ONLY as external self-hosted HTTP service. |
| `OHF-Voice/piper1-gpl` | **GPL-3.0** | `5c537beb36` | **BLOCKER for in-app linking.** Replaced by Apache-2.0 `Kokoro-82M` + `sherpa-onnx`. |
| `restatedev/restate` | **BSL-1.1** (Server) | Verified `HEAD` | **BLOCKER for embedding.** Study durable journal patterns only. |
| `microsoft/OmniParser` | MIT (code) / **Check YOLO weights** | Verified `HEAD` | **Weight license audit required** before bundling icon-detection weights. |
| `nautechsystems/nautilus_trader` | **LGPL-3.0** | Verified `HEAD` | External isolated Python sidecar only; paper-trading/backtesting only. |
| `remotion-dev/remotion` | **Source-Available** | Verified `HEAD` | Personal/external CLI only; never vendor into Orchestra core. |

## Full Verified License Table (All Audited Repositories)
| Technology | Repository | Commit | Verified License | Compatibility |
|---|---|---|---|---|
| Tree-sitter | `tree-sitter/tree-sitter` | `e0754b4c2b` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| Kokoro-82M TTS | `hexgrad/kokoro` | `dfb907a02b` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| sqlite-vec | `asg017/sqlite-vec` | `04d28bd217` | Apache-2.0 (LICENSE-APACHE) | COMPATIBLE (Preserve Notice) |
| sherpa-onnx (Next-gen Kaldi) | `k2-fsa/sherpa-onnx` | `0cb2a37b8e` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| Moonshine STT | `moonshine-ai/moonshine` | `d8d8fa29d0` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| Silero VAD | `snakers4/silero-vad` | `446da2ad95` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| VirusTotal YARA-X | `VirusTotal/yara-x` | `4d30e6e62e` | BSD-3-Clause (LICENSE) | COMPATIBLE (Preserve Notice) |
| Bubblewrap | `containers/bubblewrap` | `10041dc38b` | CUSTOM/CHECK (LICENSE: COPYING) | AUDIT REQUIRED |
| iroh (n0-computer/iroh) | `n0-computer/iroh` | `8c8b4be4f9` | Apache-2.0 (LICENSE-APACHE) | COMPATIBLE (Preserve Notice) |
| llama.cpp | `ggml-org/llama.cpp` | `fb64e154a6` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| Pydantic Monty (Rust Python Sandbox) | `pydantic/monty` | `14ddf4b87f` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| RustSec / cargo-audit | `rustsec/rustsec` | `de08b889f2` | Apache-2.0/MIT | COMPATIBLE (Preserve Notice) |
| Proptest | `proptest-rs/proptest` | `70cf37d46b` | MIT/Apache-2.0 | COMPATIBLE (Preserve Notice) |
| Harness² (google-research/harness2) | `google-research/harness2` | `6868817518` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| jcode (Rust Coding Agent Harness) | `1jehuang/jcode` | `3cfcccca63` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| NVIDIA SkillSpector | `NVIDIA/SkillSpector` | `01e8c1d51f` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| MuseDive Android | `notef-neighbor/musedive-android` | `7aceac2de2` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| LiteRT-LM | `google-ai-edge/LiteRT-LM` | `fc17a81321` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| Goose (aaif-goose/goose) | `aaif-goose/goose` | `250d77def3` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| Aider | `Aider-AI/aider` | `5dc9490bb3` | Apache-2.0 | COMPATIBLE (Preserve Notice) |
| GLiNER | `urchade/GLiNER` | `64eedfb324` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| Cedar Policy Engine | `cedar-policy/cedar` | `48982583c0` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| USearch | `unum-cloud/USearch` | `6c0fe56fa2` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| Trafilatura | `adbar/trafilatura` | `202dca863d` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| Samply | `mstange/samply` | `4b2876bcfe` | Apache-2.0 (LICENSE-APACHE) | COMPATIBLE (Preserve Notice) |
| Criterion.rs | `bheisler/criterion.rs` | `3dbc6c618a` | Apache-2.0/MIT | COMPATIBLE (Preserve Notice) |
| OpenAI Codex CLI | `openai/codex` | `cfbdbdcc4a` | Apache-2.0 | COMPATIBLE (Preserve Notice) |
| PageIndex | `VectifyAI/PageIndex` | `75804be856` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| Gitleaks | `gitleaks/gitleaks` | `5f6ec56cfa` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| Google OSV-Scanner | `google/osv-scanner` | `39c075afd7` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| Quinn | `quinn-rs/quinn` | `72f03d4621` | Apache-2.0/MIT | COMPATIBLE (Preserve Notice) |
| cargo-nextest | `nextest-rs/nextest` | `414099d78d` | Apache-2.0/MIT | COMPATIBLE (Preserve Notice) |
| Tantivy | `quickwit-oss/tantivy` | `472077abd0` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| Ponytail | `DietrichGebert/ponytail` | `c01848810e` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| Wasmtime | `bytecodealliance/wasmtime` | `2984ebe33c` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| whisper.cpp | `ggml-org/whisper.cpp` | `c331e9ca30` | MIT | COMPATIBLE (Preserve Notice) |
| GEPA (Genetic-Pareto Optimizer) | `gepa-ai/gepa` | `787d151907` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| XCap | `nashaofu/xcap` | `ca72fdd6cf` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| Hotpath Rust Profiler | `pawurb/hotpath` | `c679c8ff35` | MIT (LICENSE.txt) | COMPATIBLE (Preserve Notice) |
| cargo-mutants | `sourcefrog/cargo-mutants` | `a7a932249b` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| Harbor (Terminal-Bench Framework) | `harbor-framework/harbor` | `40e942491c` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| Promptfoo | `promptfoo/promptfoo` | `15b41af8dd` | MIT | COMPATIBLE (Preserve Notice) |
| Enigo | `enigo-rs/enigo` | `24beca2abf` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| mold Linker | `rui314/mold` | `b5a9409eb9` | MIT | COMPATIBLE (Preserve Notice) |
| Docling | `docling-project/docling` | `1576517131` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| Stanford OpenJarvis | `open-jarvis/OpenJarvis` | `5e15339ef6` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| Hindsight (Biomimetic Agent Memory) | `vectorize-io/hindsight` | `fc7ea87f38` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| Scrapling | `D4Vinci/Scrapling` | `5ada7ab81b` | BSD-3-Clause (LICENSE) | COMPATIBLE (Preserve Notice) |
| Graphiti | `getzep/graphiti` | `dddb835bc2` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| Kani Rust Verifier | `model-checking/kani` | `b08ec60ca0` | Apache-2.0 (LICENSE-APACHE) | COMPATIBLE (Preserve Notice) |
| OpenVINO GenAI | `openvinotoolkit/openvino.genai` | `30751a541b` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| HyperFlare Inference | `NVIDIA/hyperflare-inference` | `73a95ac8c2` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| Basalt | `jesdga95/basalt` | `cc03327b16` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| DFlash (Block Diffusion Speculative Decoding) | `z-lab/dflash` | `1a3834c3bc` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| Polars | `pola-rs/polars` | `b520bc63e5` | MIT | COMPATIBLE (Preserve Notice) |
| Sigstore Cosign | `sigstore/cosign` | `f3f035b910` | Apache-2.0 | COMPATIBLE (Preserve Notice) |
| Optuna | `optuna/optuna` | `9fa7c90e43` | MIT | COMPATIBLE (Preserve Notice) |
| DuckDB | `duckdb/duckdb` | `963fdefcd1` | MIT | COMPATIBLE (Preserve Notice) |
| cargo-bloat | `RazrFalcon/cargo-bloat` | `69ccabda2b` | MIT | COMPATIBLE (Preserve Notice) |
| Aqua Trivy | `aquasecurity/trivy` | `fc4a3ddbc1` | Apache-2.0 | COMPATIBLE (Preserve Notice) |
| Eclipse Zenoh | `eclipse-zenoh/zenoh` | `ad7fd91dfb` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| Google OR-Tools | `google/or-tools` | `b85fcd789a` | Apache-2.0 | COMPATIBLE (Preserve Notice) |
| Fjall | `fjall-rs/fjall` | `394db87fd9` | Apache-2.0 (LICENSE-APACHE) | COMPATIBLE (Preserve Notice) |
| Semgrep | `semgrep/semgrep` | `1ddf67633d` | LGPL-2.1 | DYNAMIC/EXTERNAL ONLY |
| Mozilla/getsops SOPS | `getsops/sops` | `819f91c328` | MPL-2.0 | COMPATIBLE (Preserve Notice) |
| sccache | `mozilla/sccache` | `dd8864438a` | Apache-2.0 | COMPATIBLE (Preserve Notice) |
| Free LLM API Directories | `open-free-llm-api/awesome-freellm-apis` | `6d9795280d` | MIT | COMPATIBLE (Preserve Notice) |
| vLLM | `vllm-project/vllm` | `a330e213f5` | Apache-2.0 | COMPATIBLE (Preserve Notice) |
| SGLang | `sgl-project/sglang` | `c50c3a8bc3` | Apache-2.0 | COMPATIBLE (Preserve Notice) |
| HuggingFace Candle | `huggingface/candle` | `e3e84bdddd` | Apache-2.0/MIT | COMPATIBLE (Preserve Notice) |
| LanceDB | `lancedb/lancedb` | `3ef92c3fde` | Apache-2.0 | COMPATIBLE (Preserve Notice) |
| DSPy | `stanfordnlp/dspy` | `c4e2fbddae` | MIT | COMPATIBLE (Preserve Notice) |
| Repomix | `yamadashy/repomix` | `1b9aa36bcb` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| LightRAG | `HKUDS/LightRAG` | `df498b73c5` | MIT | COMPATIBLE (Preserve Notice) |
| changedetection.io | `dgtlmoon/changedetection.io` | `5d405fbb61` | Apache-2.0 | COMPATIBLE (Preserve Notice) |
| RSSHub | `DIYgod/RSSHub` | `d596c703bd` | MIT | COMPATIBLE (Preserve Notice) |
| Piper TTS (piper1-gpl) | `OHF-Voice/piper1-gpl` | `5c537beb36` | GPL-3.0 (COPYING) | RESTRICTED (External Subprocess / Reject Link) |
| Pipecat | `pipecat-ai/pipecat` | `7d96b51127` | BSD-2-Clause | COMPATIBLE (Preserve Notice) |
| Anarlog (Local-First AI Meeting Notepad) | `fastrepl/anarlog` | `5a3df866b8` | Check repo | AUDIT REQUIRED |
| ExecuTorch | `pytorch/executorch` | `50b052eb73` | BSD-3-Clause | COMPATIBLE (Preserve Notice) |
| SearXNG | `searxng/searxng` | `34c1913423` | AGPL-3.0 (LICENSE) | RESTRICTED (External Subprocess / Reject Link) |
| GLiNKER | `Knowledgator/GLinker` | `a781ca53d0` | Apache-2.0 | COMPATIBLE (Preserve Notice) |
| NautilusTrader | `nautechsystems/nautilus_trader` | `1f4e20a459` | LGPL-3.0 | RESTRICTED (External Subprocess / Reject Link) |
| FlashInfer | `flashinfer-ai/flashinfer` | `ab0b90142d` | Apache-2.0 | COMPATIBLE (Preserve Notice) |
| OpenCode | `anomalyco/opencode` | `71b3473cb3` | MIT | COMPATIBLE (Preserve Notice) |
| NVIDIA Garak | `NVIDIA/garak` | `c4f36935c6` | Apache-2.0 | COMPATIBLE (Preserve Notice) |
| Firecracker | `firecracker-microvm/firecracker` | `4c43556223` | Apache-2.0 | COMPATIBLE (Preserve Notice) |
| Mem0 | `mem0ai/mem0` | `01e71093f8` | Apache-2.0 | COMPATIBLE (Preserve Notice) |
| TensorRT-LLM | `NVIDIA/TensorRT-LLM` | `f7739aae15` | Apache-2.0 | COMPATIBLE (Preserve Notice) |
| Microsoft PyRIT | `Azure/PyRIT` | `bec7cb5d60` | MIT | COMPATIBLE (Preserve Notice) |
| Letta (MemGPT) | `letta-ai/letta` | `8816d3a851` | Apache-2.0 | COMPATIBLE (Preserve Notice) |
| KTransformers | `kvcache-ai/ktransformers` | `ae67a6b0d5` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| WebThinker | `RUC-NLPIR/WebThinker` | `db387eb326` | MIT | COMPATIBLE (Preserve Notice) |
| LMCache | `LMCache/LMCache` | `feed25df44` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| Lightpanda Browser | `lightpanda-io/browser` | `9853c74153` | AGPL-3.0 (LICENSE) | RESTRICTED (External Subprocess / Reject Link) |
| Strix Security | `usestrix/strix` | `1435efc26a` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| Crawl4AI | `unclecode/crawl4ai` | `ae5bf8403c` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| UI-TARS Desktop | `bytedance/UI-TARS-desktop` | `3ac2cb8d94` | Apache-2.0 | COMPATIBLE (Preserve Notice) |
| Microsoft OmniParser | `microsoft/OmniParser` | `a25511420c` | MIT (Code) / AGPL-check (YOLO weights) | RESTRICTED (External Subprocess / Reject Link) |
| Burn | `tracel-ai/burn` | `5bbf6d2d17` | Apache-2.0/MIT | COMPATIBLE (Preserve Notice) |
| Restate | `restatedev/restate` | `8eb0bd2dd9` | BSL-1.1 (Server) / MIT (SDK) | RESTRICTED (External Subprocess / Reject Link) |
| ArchiveBox | `ArchiveBox/ArchiveBox` | `faa3a66daa` | MIT | COMPATIBLE (Preserve Notice) |
| Remotion | `remotion-dev/remotion` | `dbbe0def7c` | Remotion License (Source-Available) | RESTRICTED (External Subprocess / Reject Link) |
| MLC LLM | `mlc-ai/mlc-llm` | `f84d991c7d` | Apache-2.0 | COMPATIBLE (Preserve Notice) |
| Mooncake | `kvcache-ai/Mooncake` | `506df02ce1` | Apache-2.0 (LICENSE-APACHE) | COMPATIBLE (Preserve Notice) |
| exo | `exo-explore/exo` | `a60b95698c` | Apache-2.0 | COMPATIBLE (Preserve Notice) |
| Blood Browser | `context-dot-dev/blood-browser` | `658e97f65d` | Check repo | AUDIT REQUIRED |
| OpenUltron | `codeWithNitish01/OpenUltron` | `a49aefed27` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| Bloodshot | `anomalyco/bloodshot` | `0a23e6dfe1` | Check repo | AUDIT REQUIRED |
| HexStrike AI | `0x4m4/hexstrike-ai` | `d689933ff5` | MIT | COMPATIBLE (Preserve Notice) |
| Decepticon | `BitterSecurity/Decepticon` | `64b1e9af26` | Check repo | AUDIT REQUIRED |
