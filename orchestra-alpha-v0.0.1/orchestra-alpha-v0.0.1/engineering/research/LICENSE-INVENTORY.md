# AI Orchestra — Global Technology License Inventory (`133` Verified Audits)

Orchestra is **Apache-2.0**. Copyleft (`AGPL-3.0`, `GPL-3.0`) and source-available (`SUL`, `BSL-1.1`, `Remotion`) technologies are **strictly prohibited from static linking or source vendoring**; they may only be invoked as optional external isolated subprocesses/services or studied as architecture references.

## Confirmed Licensing Blockers
| Technology | Verified Commit | Verified License | Enforcement Rule |
|---|---|---|---|
| `lightpanda-io/browser` | `9853c74153` | **AGPL-3.0** | External isolated CDP subprocess ONLY |
| `mendableai/firecrawl` | `dc89231329` | **AGPL-3.0** | External local HTTP service ONLY |
| `searxng/searxng` | Verified `HEAD` | **AGPL-3.0** | External local HTTP service ONLY |
| `OHF-Voice/piper1-gpl` | `5c537beb36` | **GPL-3.0** | Replaced by Apache-2.0 `Kokoro-82M` + `sherpa-onnx` |
| `n8n-io/n8n` | `c0aa606653` | **SOURCE-AVAILABLE (SUL)** | Study visual DAG UX only; use `Activepieces` (MIT) / `Windmill` (Apache-2.0) |
| `restatedev/restate` | Verified `HEAD` | **BSL-1.1** (Server) | Study durable journal patterns only |
| `cozodb/cozo` | `481af058ab` | **MPL-2.0** | File-level copyleft; prefer Apache-2.0/MIT `sqlite-vec` + SQLite |
| `microsoft/OmniParser` | Verified `HEAD` | MIT code / **Check YOLO weights** | Audit icon-detection weight license before any distribution |

## Complete Verified License Table (`133` Audited Repositories)
| Key | Repository | Commit | Verified License | Compatibility |
|---|---|---|---|---|
| `a2a` | `a2aproject/A2A` | `bdd9c9edfa` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `activepieces` | `activepieces/activepieces` | `8bc913399f` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `ag-ui` | `ag-ui-protocol/ag-ui` | `803a026ad7` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `ast-grep` | `ast-grep/ast-grep` | `bdf1dfd54c` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `basalt` | `jesdga95/basalt` | `cc03327b16` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `blender` | `blender/blender` | `95f67f8d77` | CUSTOM/CHECK (COPYING) | MANUAL REVIEW REQUIRED |
| `browser-use` | `browser-use/browser-use` | `fb2d8d0d31` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `bubblewrap` | `containers/bubblewrap` | `10041dc38b` | CUSTOM/CHECK (LICENSE: COPYING) | MANUAL REVIEW REQUIRED |
| `cargo-mutants` | `sourcefrog/cargo-mutants` | `a7a932249b` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `cedar` | `cedar-policy/cedar` | `48982583c0` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `cline` | `cline/cline` | `9989d14323` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `cloudflare-agents` | `cloudflare/agents` | `1e22659ab1` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `composio` | `ComposioHQ/composio` | `23b22361f9` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `context7` | `upstash/context7` | `b7915d6cb5` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `contextforge` | `IBM/mcp-context-forge` | `336b7f350a` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `cozodb` | `cozodb/cozo` | `481af058ab` | MPL-2.0 (LICENSE.txt) | BOUNDARY CARE (Dynamic/File Copyleft) |
| `crawl4ai` | `unclecode/crawl4ai` | `ae5bf8403c` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `dagster` | `dagster-io/dagster` | `b1e8728e8b` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `datafusion` | `apache/datafusion` | `f906d79668` | Apache-2.0 (LICENSE.txt) | COMPATIBLE (Preserve Notice) |
| `dflash` | `z-lab/dflash` | `1a3834c3bc` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `docker-mcp-gateway` | `docker/mcp-gateway` | `4b5180c5ba` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `docker-mcp-registry` | `docker/mcp-registry` | `7acac06194` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `docling` | `docling-project/docling` | `1576517131` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `ecc` | `affaan-m/everything-claude-code` | `1ac9ecb178` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `enigo` | `enigo-rs/enigo` | `24beca2abf` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `falco` | `falcosecurity/falco` | `7b0da58d85` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `fastmcp` | `jlowin/fastmcp` | `dc4be555c7` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `ffmpeg` | `FFmpeg/FFmpeg` | `73c9d5426f` | GPL-2.0 (LICENSE.md) | COMPATIBLE (Preserve Notice) |
| `firecrawl` | `mendableai/firecrawl` | `dc89231329` | AGPL-3.0 (LICENSE) | RESTRICTED (External Only / No Link) |
| `fjall` | `fjall-rs/fjall` | `394db87fd9` | Apache-2.0 (LICENSE-APACHE) | COMPATIBLE (Preserve Notice) |
| `flash-attention` | `Dao-AILab/flash-attention` | `928cdea0aa` | BSD-3-Clause (LICENSE) | COMPATIBLE (Preserve Notice) |
| `gepa` | `gepa-ai/gepa` | `787d151907` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `ghidra` | `NationalSecurityAgency/ghidra` | `9d4af46580` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `gitleaks` | `gitleaks/gitleaks` | `5f6ec56cfa` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `gliner` | `urchade/GLiNER` | `64eedfb324` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `goose` | `aaif-goose/goose` | `250d77def3` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `gpt-researcher` | `assafelovic/gpt-researcher` | `4ba90d3d72` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `graphiti` | `getzep/graphiti` | `dddb835bc2` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `grype` | `anchore/grype` | `be23f5f7a9` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `guac` | `guacsec/guac` | `f742ccd416` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `gvisor` | `google/gvisor` | `75fbf8ead9` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `harbor` | `harbor-framework/harbor` | `40e942491c` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `harness2` | `google-research/harness2` | `6868817518` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `hindsight` | `vectorize-io/hindsight` | `fc7ea87f38` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `home-assistant` | `home-assistant/core` | `ece1f0cf5d` | Apache-2.0 (LICENSE.md) | COMPATIBLE (Preserve Notice) |
| `hotpath` | `pawurb/hotpath` | `c679c8ff35` | MIT (LICENSE.txt) | COMPATIBLE (Preserve Notice) |
| `hyperflare` | `NVIDIA/hyperflare-inference` | `73a95ac8c2` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `in-toto` | `in-toto/in-toto` | `e352b43ad7` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `inspect-ai` | `UKGovernmentBEIS/inspect_ai` | `938120595b` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `iroh` | `n0-computer/iroh` | `8c8b4be4f9` | Apache-2.0 (LICENSE-APACHE) | COMPATIBLE (Preserve Notice) |
| `jadx` | `skylot/jadx` | `dafa51001e` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `jcode` | `1jehuang/jcode` | `3cfcccca63` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `jemalloc` | `jemalloc/jemalloc` | `e9f4620d6d` | BSD-3-Clause (COPYING) | COMPATIBLE (Preserve Notice) |
| `joern` | `joernio/joern` | `8da69e3e95` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `kani` | `model-checking/kani` | `b08ec60ca0` | Apache-2.0 (LICENSE-APACHE) | COMPATIBLE (Preserve Notice) |
| `kata` | `kata-containers/kata-containers` | `79291fbb25` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `kestra` | `kestra-io/kestra` | `ff12b65e88` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `kokoro` | `hexgrad/kokoro` | `dfb907a02b` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `ktransformers` | `kvcache-ai/ktransformers` | `ae67a6b0d5` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `langgraph` | `langchain-ai/langgraph` | `b792412387` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `lean4` | `leanprover/lean4` | `73156decf4` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `libafl` | `AFLplusplus/LibAFL` | `369b0b08a1` | Apache-2.0 (LICENSE-APACHE) | COMPATIBLE (Preserve Notice) |
| `lightpanda` | `lightpanda-io/browser` | `9853c74153` | AGPL-3.0 (LICENSE) | RESTRICTED (External Only / No Link) |
| `litert-lm` | `google-ai-edge/LiteRT-LM` | `fc17a81321` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `livekit` | `livekit/livekit` | `59d5b8cc0c` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `llama.cpp` | `ggml-org/llama.cpp` | `fb64e154a6` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `llmlingua` | `microsoft/LLMLingua` | `2c6af3f84b` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `lmcache` | `LMCache/LMCache` | `feed25df44` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `loom` | `tokio-rs/loom` | `d450c264e1` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `mimalloc` | `microsoft/mimalloc` | `2ee7ccfd89` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `miri` | `rust-lang/miri` | `31b71a7689` | Apache-2.0 (LICENSE-APACHE) | COMPATIBLE (Preserve Notice) |
| `mobsf` | `MobSF/Mobile-Security-Framework-MobSF` | `3ac37e74e5` | GPL-3.0 (LICENSE) | RESTRICTED (External Only / No Link) |
| `monty` | `pydantic/monty` | `14ddf4b87f` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `mooncake` | `kvcache-ai/Mooncake` | `506df02ce1` | Apache-2.0 (LICENSE-APACHE) | COMPATIBLE (Preserve Notice) |
| `moonshine` | `moonshine-ai/moonshine` | `d8d8fa29d0` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `musedive` | `notef-neighbor/musedive-android` | `7aceac2de2` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `n8n` | `n8n-io/n8n` | `c0aa606653` | SOURCE-AVAILABLE (LICENSE.md) | RESTRICTED (External Only / No Link) |
| `nats` | `nats-io/nats-server` | `1644187440` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `node-red` | `node-red/node-red` | `3d7a7c4b74` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `onnxruntime` | `microsoft/onnxruntime` | `ab4fade329` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `opencti` | `OpenCTI-Platform/opencti` | `9f2eb0d066` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `openhands` | `All-Hands-AI/OpenHands` | `0451ea0a9d` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `openjarvis` | `open-jarvis/OpenJarvis` | `5e15339ef6` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `openultron` | `codeWithNitish01/OpenUltron` | `a49aefed27` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `openvino.genai` | `openvinotoolkit/openvino.genai` | `30751a541b` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `openwakeword` | `dscripka/openWakeWord` | `368c03716d` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `osv-scanner` | `google/osv-scanner` | `39c075afd7` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `otel-rust` | `open-telemetry/opentelemetry-rust` | `853749f98f` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `pageindex` | `VectifyAI/PageIndex` | `75804be856` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `piper` | `OHF-Voice/piper1-gpl` | `5c537beb36` | GPL-3.0 (COPYING) | RESTRICTED (External Only / No Link) |
| `podman` | `containers/podman` | `61d45a5d11` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `ponytail` | `DietrichGebert/ponytail` | `c01848810e` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `prefect` | `PrefectHQ/prefect` | `3861234860` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `pydantic-ai` | `pydantic/pydantic-ai` | `e3cf6250ce` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `qdrant` | `qdrant/qdrant` | `59dc45d102` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `ratatui` | `ratatui/ratatui` | `6db589aae4` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `repomix` | `yamadashy/repomix` | `1b9aa36bcb` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `rig` | `0xPlaygrounds/rig` | `9c6b251045` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `rizin` | `rizinorg/rizin` | `8c9a66c953` | GPL-3.0 (COPYING) | RESTRICTED (External Only / No Link) |
| `rmcp` | `modelcontextprotocol/rust-sdk` | `24a79350ee` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `rnnoise` | `xiph/rnnoise` | `70f1d256ac` | BSD-3-Clause (COPYING) | COMPATIBLE (Preserve Notice) |
| `rumqtt` | `bytebeamio/rumqtt` | `e886a78893` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `rust-libp2p` | `libp2p/rust-libp2p` | `0ab84a8aed` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `samply` | `mstange/samply` | `4b2876bcfe` | Apache-2.0 (LICENSE-APACHE) | COMPATIBLE (Preserve Notice) |
| `scipy` | `scipy/scipy` | `331774d43e` | BSD-3-Clause (LICENSE.txt) | COMPATIBLE (Preserve Notice) |
| `scorecard` | `ossf/scorecard` | `c86e306abc` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `scrapling` | `D4Vinci/Scrapling` | `5ada7ab81b` | BSD-3-Clause (LICENSE) | COMPATIBLE (Preserve Notice) |
| `searxng` | `searxng/searxng` | `34c1913423` | AGPL-3.0 (LICENSE) | RESTRICTED (External Only / No Link) |
| `serena` | `oraios/serena` | `8fbaa08f2e` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `sherpa-onnx` | `k2-fsa/sherpa-onnx` | `0cb2a37b8e` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `silero-vad` | `snakers4/silero-vad` | `446da2ad95` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `skillspector` | `NVIDIA/SkillSpector` | `01e8c1d51f` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `snmalloc` | `microsoft/snmalloc` | `28004f0ef6` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `sqlite-vec` | `asg017/sqlite-vec` | `04d28bd217` | Apache-2.0 (LICENSE-APACHE) | COMPATIBLE (Preserve Notice) |
| `stagehand` | `browserbase/stagehand` | `5ef2e6f9e0` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `strix` | `usestrix/strix` | `1435efc26a` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `syft` | `anchore/syft` | `27ab970e6e` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `sympy` | `sympy/sympy` | `5a9d56ac59` | BSD-3-Clause (LICENSE) | COMPATIBLE (Preserve Notice) |
| `syncthing` | `syncthing/syncthing` | `3660f2d626` | MPL-2.0 (LICENSE) | BOUNDARY CARE (Dynamic/File Copyleft) |
| `tantivy` | `quickwit-oss/tantivy` | `472077abd0` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `temporal` | `temporalio/temporal` | `3d5633b060` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `trafilatura` | `adbar/trafilatura` | `202dca863d` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `tree-sitter` | `tree-sitter/tree-sitter` | `e0754b4c2b` | MIT (LICENSE) | COMPATIBLE (Preserve Notice) |
| `typst` | `typst/typst` | `172df910ad` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `usearch` | `unum-cloud/USearch` | `6c0fe56fa2` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `wasmtime` | `bytecodealliance/wasmtime` | `2984ebe33c` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `wazuh` | `wazuh/wazuh` | `80fe1c3d01` | AGPL-3.0 (LICENSE) | RESTRICTED (External Only / No Link) |
| `windmill` | `windmill-labs/windmill` | `94ef101f03` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `xcap` | `nashaofu/xcap` | `ca72fdd6cf` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
| `yara-x` | `VirusTotal/yara-x` | `4d30e6e62e` | BSD-3-Clause (LICENSE) | COMPATIBLE (Preserve Notice) |
| `z3` | `Z3Prover/z3` | `45fb41210a` | MIT (LICENSE.txt) | COMPATIBLE (Preserve Notice) |
| `zeek` | `zeek/zeek` | `13366d62d5` | BSD-3-Clause (COPYING) | COMPATIBLE (Preserve Notice) |
| `zenoh` | `eclipse-zenoh/zenoh` | `ad7fd91dfb` | Apache-2.0 (LICENSE) | COMPATIBLE (Preserve Notice) |
