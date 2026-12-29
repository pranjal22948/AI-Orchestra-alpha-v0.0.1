# AI Orchestra — Third-Party Components Inventory

Tracks currently integrated third-party components in `orchestra-2.0-stabilization` (`5296a8e`) alongside approved research checkouts. **Zero new Cargo, npm, or Gradle dependencies were added during this research mission.**

## Active Production Dependencies
| Layer | Component | Version / Pin | License | Role |
|---|---|---|---|---|
| `rust-core` | `serde` / `serde_json` | `1.x` | MIT/Apache-2.0 | Serialization |
| `rust-core` | `reqwest` (blocking+json) | `0.12` | MIT/Apache-2.0 | Loopback/allowlisted HTTP |
| `rust-core` | `rusqlite` (bundled) | `0.44` | MIT | Embedded SQLite + FTS5 |
| `rust-core` | `sqlite-vec` | `=0.1.6` | MIT/Apache-2.0 | Native C `vec0` vector search extension in `vex.rs` |
| `rust-core` | `yara-x` | `=1.15.0` | BSD-3-Clause | Native Rust YARA engine scanning SkillSpector rules in `shield.rs` |
| `rust-core` | `cedar-policy` | `=4.16.0` | Apache-2.0 | Native fail-closed capability policy authorizer in `shield.rs`, `enforce.rs`, `mcp.rs` |
| `rust-core` | `tree-sitter` + `tree-sitter-rust` | `=0.26.13` / `=0.24.2` | MIT | Native Rust AST symbol extraction & RepoMap in `context.rs` |
| `rust-core` | `rmcp` (Official MCP Rust SDK) | `=3.17.1` | Apache-2.0 | Native stdio MCP client bridge wrapped with YARA-X & Cedar in `mcp.rs` |
| `mobile-android` | `MuseDive` (adapted guard concepts) | `7aceac2de2` | Apache-2.0 | `DeviceAutomationGuard.kt` (`PaymentStop`, OTP, consent, cancel, offline gates; zero Meta relay) |
| `rust-core` | `sha2`, `fs2`, `regex`, `ctrlc`, `libloading` | Pinned in `Cargo.lock` | MIT/Apache-2.0 | Crypto hashing, file locks, NVML dynamic load |
| `desktop-next` | Tauri 2, Svelte 5, Tailwind 4, Lucide, Svelte Flow, Sigma.js, Graphology, ECharts, DOMPurify, Marked | Pinned in `package.json` | MIT/Apache-2.0 | Native desktop GUI |
| `mobile-android` | Jetpack Compose M3, Coroutines, `com.google.mlkit:genai-prompt:1.0.0` | Pinned in `build.gradle.kts` | Apache-2.0 / ML Kit Terms | Native Android UI + Gemini Nano |
| `mobile-android` (JNI) | `ggml-org/llama.cpp` | `b13712` (`0376b39f`) | MIT | On-device ARM64 CPU LLM inference (`liborchestra_llama_jni.so`) |
| Host Linux Runtime | `containers/bubblewrap` (`bwrap`) | `0.13.1` | LGPL-2.0+ | Unprivileged OS sandbox (`rust-core/src/sandbox.rs`) |

## Preserved External Research Checkouts (Outside Repo)
| Component | Local Path | Pinned Commit | License | Status |
|---|---|---|---|---|
| `aaif-goose/goose` | `/home/rd/.cache/orch-research-goose` | `250d77def390b48065d22aa8841e1404361b69d8` | Apache-2.0 | Approved Strategy A (Phase 7G); MCP Unicode-tag hygiene adapted |
| `ggml-org/llama.cpp` | `/home/rd/.cache/orch-llama-cpp-b13712` | `0376b39f91ade6d482b3a863771cb18114c6fa9e` | MIT | Pinned native Android JNI build source |
