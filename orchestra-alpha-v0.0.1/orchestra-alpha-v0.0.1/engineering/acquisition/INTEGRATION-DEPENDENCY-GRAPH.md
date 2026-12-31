# AI Orchestra — Integration Dependency Graph & Consolidated Architecture

All acquired components map cleanly onto Orchestra's **single shared Rust intelligence architecture** — zero duplicate runtimes, schedulers, databases, or security engines.

```mermaid
flowchart TD
    UI["Desktop (Tauri 2 + Svelte 5) & Mobile (Kotlin + Compose)"] --> AGUI["AG-UI Event Stream & Tauri IPC"]
    AGUI --> Core["rust-core (Single Shared Control Plane)"]
    Core --> Gov["Governor & AIE Scheduler (nvml, basalt, OpenVINO, LiteRT-LM)"]
    Core --> Shield["Shield & Skill Shield (bwrap LIVE, Monty, YARA-X, SkillSpector, Cedar)"]
    Core --> Nexus["Nexus MCP Gateway & Tool Compiler (rmcp, Code Mode, Vault)"]
    Core --> Sing["Singularity & Mission Engine (Harness², GEPA, jcode, Goose 7G, Tree-sitter, ast-grep)"]
    Core --> Mem["Memory Fabric (SQLite FTS5 + sqlite-vec BENCHMARKED + Graphiti + Hindsight + Tantivy)"]
    Core --> Dist["Distributed Relay (iroh QUIC P2P + A2A)"]
    UI --> Android["Android Device Intel (MuseDive a11y + PaymentStop + sherpa-onnx + Gemini Nano + llama.cpp JNI)"]
```

## Wave Dependency Ordering
1. **Wave 0 (LIVE NOW):** `sandbox.rs` (`bwrap`) wired into `shield exec --sandbox` (`enforce.rs` + `shield_cli.rs`) — zero new deps.
2. **Wave 1 (Core Foundations):** `sqlite-vec` (already compiled & benchmarked `0.988 ms` KNN) → `yara-x` + `SkillSpector` rules → `monty` → `rmcp` → `tree-sitter`/`ast-grep` → `cedar`.
3. **Wave 2 (Ultimate Harness):** Depends on Wave 1 (`tree-sitter`, `ast-grep`, `bwrap`). Adapts `Harness²`, `jcode` soft-interrupts, Goose Phase 7G.2 `StructuredSummary`, and `Ponytail` into `singularity.rs` & `context.rs`.
4. **Wave 3 (Universal Tool Fabric):** Depends on Wave 1 (`rmcp`, `monty`, `yara-x`). Builds Nexus Tool Compiler & Code Mode.
5. **Wave 4 (Web & Memory):** Depends on Wave 1 (`sqlite-vec`). Integrates `Trafilatura`/`Scrapling`/`Docling`/`GLiNER`/`Graphiti` + Technology Scout.
6. **Wave 5 (JARVIS & Android):** `MuseDive` Kotlin a11y port + `sherpa-onnx` (`Moonshine` + `Kokoro-82M` + `Silero VAD`) + `iroh` P2P + `LiteRT-LM` (hardware-gated on Pixel 10).
7. **Wave 6 (Inference & Hardware):** `Basalt` vs `NVIDIA HyperFlare` head-to-head on physical RTX 5090 Laptop.
