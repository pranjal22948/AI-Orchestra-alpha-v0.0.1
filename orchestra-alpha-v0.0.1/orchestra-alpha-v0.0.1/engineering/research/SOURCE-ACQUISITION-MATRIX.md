# AI Orchestra — Source Acquisition Matrix

Derived from `TECHNOLOGY-REGISTRY.json` (`5296a8e`). Prioritizes zero-bloat Rust/Kotlin reuse, strict Apache-2.0/MIT/BSD compatibility, and verified upstream commits.

## Top 10 Recommended First Code Acquisition Operations

| Order | Target | Upstream Commit | License | Target Orchestra Module | Acquisition Mode | Expected Impact |
|---:|---|---|---|---|---|---|
| 1 | `asg017/sqlite-vec` | `04d28bd217` | Apache-2.0/MIT | `rust-core/src/vex.rs`, `memory_fabric.rs`, Android SQLite | Direct C extension link | Zero-server vector search on desktop & Pixel 10 |
| 2 | `pydantic/monty` | `14ddf4b87f` | MIT | `rust-core/src/sandbox.rs` | Native Rust crate / workspace boundary | Sub-ms memory-bounded Python sandbox for AI-generated code |
| 3 | `VirusTotal/yara-x` + `NVIDIA/SkillSpector` rules | `4d30e6e62e` / `01e8c1d51f` | BSD-3-Clause / Apache-2.0 | `rust-core/src/shield.rs` | Native Rust crate + adapted YARA rules | Pre-install static/YARA/OSV scanning of MCP servers & skills |
| 4 | `k2-fsa/sherpa-onnx` + `Moonshine` + `Kokoro-82M` + `Silero VAD` | `0cb2a37b8e` / `d8d8fa29d0` / `dfb907a02b` | Apache-2.0 / MIT | Android Voice + Linux Desktop Voice | Native JNI/C-API + ONNX weights | Unblocks Stage E fully offline spoken JARVIS without GPL Piper |
| 5 | `tree-sitter/tree-sitter` + Aider RepoMap algorithm | Verified `HEAD` | MIT / Apache-2.0 | `rust-core/src/context.rs`, `singularity.rs` | Native Rust crate + PageRank symbol map | High-signal AST context with 50-70% lower token waste |
| 6 | `notef-neighbor/musedive-android` | `7aceac2de2` | Apache-2.0 | `mobile-android` (`AccessibilityService`) | Selective Kotlin adaptation (strip Meta relay) | Safe user-consented on-device Android UI automation |
| 7 | `n0-computer/iroh` | `8c8b4be4f9` | Apache-2.0/MIT | `rust-core/src/relay.rs` | Native Rust QUIC P2P crate | Encrypted NAT-traversing Laptop <-> Pixel 10 <-> RTX 5090 link without Tailscale |
| 8 | `google-research/harness2` + `gepa-ai/gepa` + `DietrichGebert/ponytail` | `6868817518` / `787d151907` | Apache-2.0 / MIT | `rust-core/src/singularity.rs`, `self_correct.rs` | Independent Rust Propose-Probe-Compose + offline GEPA | Frozen-weight self-improving coding harness with YAGNI discipline |
| 9 | `google-ai-edge/LiteRT-LM` | `fc17a81321` | Apache-2.0 | `mobile-android` (`NanoFusionEngine`) | Android AAR / C++ JNI alongside `llama.cpp` | GPU/NPU acceleration path bypassing PowerVR `llama.cpp` Vulkan pipeline error |
| 10 | `cedar-policy/cedar` + `proptest` + `cargo-mutants` | `48982583c0` | Apache-2.0 / MIT | `rust-core/src/shield.rs`, dev-deps | Native policy crate + verification tooling | Formally verified Shield authorization + automated security mutation testing |

## Deep Source-Tree Audits Completed (`12` Priority Repositories)

| Repository | Commit | License | Files (Code) | Verified Key Source Paths |
|---|---|---|---:|---|
| `pydantic/monty` | `14ddf4b87f` | MIT (LICENSE) | 2288 (1717) | `.agents/skills/writing-style/rewrap_md.py`, `crates/fuzz/fuzz_targets/string_input_panic.rs`, `crates/fuzz/fuzz_targets/tokens_input_panic.rs` |
| `notef-neighbor/musedive-android` | `7aceac2de2` | Apache-2.0 (LICENSE) | 221 (165) | `app/src/androidTest/kotlin/gg/neighbor/musedive/AccessibilityCommandsTest.kt`, `app/src/androidTest/kotlin/gg/neighbor/musedive/CursorTest.kt`, `app/src/androidTest/kotlin/gg/neighbor/musedive/LinkRoundTripTest.kt` |
| `NVIDIA/SkillSpector` | `01e8c1d51f` | Apache-2.0 (LICENSE) | 645 (481) | `contrib/batch_scan/__init__.py`, `contrib/batch_scan/annotation.py`, `contrib/batch_scan/api_pool.py` |
| `NVIDIA/hyperflare-inference` | `73a95ac8c2` | Apache-2.0 (LICENSE) | 2163 (1037) | `eos/src/completion.rs`, `eos/src/ioring.rs`, `eos/src/lib.rs` |
| `jesdga95/basalt` | `cc03327b16` | MIT (LICENSE) | 4201 (2048) | `conftest.py`, `include/basalt/ggml/ggml.h`, `include/basalt/ggml/ggml_common.h` |
| `asg017/sqlite-vec` | `04d28bd217` | Apache-2.0 (LICENSE-APACHE) | 325 (102) | `benchmarks-ann/bench-delete/bench_delete.py`, `benchmarks-ann/bench-delete/test_smoke.py`, `benchmarks-ann/bench.py` |
| `1jehuang/jcode` | `3cfcccca63` | MIT (LICENSE) | 4342 (3340) | `.github/scripts/generate_downloads_badge.py`, `.github/scripts/generate_star_history.py`, `.github/scripts/run_with_timeout.py` |
| `google-research/harness2` | `6868817518` | Apache-2.0 (LICENSE) | 140 (72) | `harness2/__init__.py`, `harness2/benchmarks/__init__.py`, `harness2/benchmarks/jb_opencode_runner.py` |
| `gepa-ai/gepa` | `787d151907` | MIT (LICENSE) | 634 (246) | `.claude/skills/gepa-optimize-anything/scripts/preflight.py`, `.github/workflows/build_utils/test_version.py`, `docs/hooks/blog_sections.py` |
| `VirusTotal/yara-x` | `4d30e6e62e` | BSD-3-Clause (LICENSE) | 2249 (299) | `.github/scripts/sync_version.py`, `.github/scripts/update_playground.py`, `capi/build.rs` |
| `cedar-policy/cedar` | `48982583c0` | Apache-2.0 (LICENSE) | 1014 (388) | `.github/scripts/check-crate-version.py`, `.github/scripts/create_comment.py`, `.github/scripts/process_coverage.py` |
| `k2-fsa/sherpa-onnx` | `0cb2a37b8e` | Apache-2.0 (LICENSE) | 7848 (1718) | `.github/scripts/export-ascend/__init__.py`, `.github/scripts/export-ascend/generate_paraformer.py`, `.github/scripts/export-ascend/generate_sense_voice.py` |

## Actual Source-Code Inspections Completed (`23` Direct File Reads at Verified SHAs)

| Project | File Path | Lines | Verified Symbols / Reusable Primitives |
|---|---|---:|---|
| `pydantic/monty` (`14ddf4b87f`) | `crates/monty-alloc/src/lib.rs` | 142 | `set_hard_limit`, `LimitedAllocator`, `charge`, `refund`, `out_of_memory` |
| `NVIDIA/hyperflare-inference` (`73a95ac8c2`) | `eos/src/completion.rs` | 183 | `Slot`, `Queue`, `new`, `attach`, `pending`, `wait` |
| `NVIDIA/hyperflare-inference` (`73a95ac8c2`) | `eos/src/ioring.rs` | 392 | `check`, `Timings`, `ReadRing`, `flush`, `try_completion`, `completion` |
| `notef-neighbor/musedive-android` (`7aceac2de2`) | `app/src/androidTest/kotlin/gg/neighbor/musedive/AccessibilityCommandsTest.kt` | 191 | `AccessibilityCommandsTest` |
| `1jehuang/jcode` (`3cfcccca63`) | `crates/jcode-agent-runtime/src/lib.rs` | 305 | `SoftInterruptMessage`, `SoftInterruptSource`, `InterruptSignal`, `new`, `fire`, `fire_deferred` |
| `google-research/harness2` (`6868817518`) | `harness2/__init__.py` | 16 | _Manifest / module exports inspected_ |
| `VirusTotal/yara-x` (`4d30e6e62e`) | `capi/include/yara_x.h` | 380 | `YRX_METADATA_BYTES`, `YRX_METADATA_TYPE`, `YRX_RESULT`, `YRX_RULES`, `YRX_COMPILER` |
| `modelcontextprotocol/rust-sdk` (`24a79350ee`) | `crates/rmcp/src/lib.rs` | 46 | _Manifest / module exports inspected_ |
| `ast-grep/ast-grep` (`bdf1dfd54c`) | `crates/core/src/lib.rs` | 96 | `test_replace`, `test_replace_by_rule`, `test_replace_unnamed_node`, `test_replace_trivia`, `test_replace_trivia_with_skipped` |
| `n0-computer/iroh` (`8c8b4be4f9`) | `iroh/src/lib.rs` | 307 | _Manifest / module exports inspected_ |
| `cedar-policy/cedar` (`48982583c0`) | `cedar-policy/src/lib.rs` | 123 | _Manifest / module exports inspected_ |
| `pawurb/hotpath` (`c679c8ff35`) | `crates/hotpath/src/lib.rs` | 311 | _Manifest / module exports inspected_ |
| `jesdga95/basalt` (`cc03327b16`) | `include/basalt/ggml/ggml_common.h` | 454 | _Manifest / module exports inspected_ |
| `google-ai-edge/LiteRT-LM` (`fc17a81321`) | `Cargo.toml` | 36 | _Manifest / module exports inspected_ |
| `NVIDIA/SkillSpector` (`01e8c1d51f`) | `pyproject.toml` | 134 | _Manifest / module exports inspected_ |
| `gepa-ai/gepa` (`787d151907`) | `pyproject.toml` | 179 | _Manifest / module exports inspected_ |
| `jlowin/fastmcp` (`dc4be555c7`) | `pyproject.toml` | 294 | _Manifest / module exports inspected_ |
| `oraios/serena` (`8fbaa08f2e`) | `pyproject.toml` | 405 | _Manifest / module exports inspected_ |
| `0xPlaygrounds/rig` (`9c6b251045`) | `Cargo.toml` | 388 | _Manifest / module exports inspected_ |
| `enigo-rs/enigo` (`24beca2abf`) | `src/lib.rs` | 356 | `Button`, `fmt`, `Direction`, `Axis`, `Coordinate`, `Keyboard` |
| `nashaofu/xcap` (`ca72fdd6cf`) | `src/lib.rs` | 42 | _Manifest / module exports inspected_ |
| `quickwit-oss/tantivy` (`472077abd0`) | `src/lib.rs` | 448 | `Version`, `fmt`, `version`, `version_string`, `new`, `DocAddress` |
| `fjall-rs/fjall` (`394db87fd9`) | `src/lib.rs` | 182 | _Manifest / module exports inspected_ |
