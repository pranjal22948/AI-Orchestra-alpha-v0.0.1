# AI Orchestra — Acquired Source Code Inventory

- **Durable External Workspace:** `/home/rd/.gemini/antigravity/scratch/orchestra-acquisition` (outside production Git tree; never committed wholesale)
- **Total Acquired Repositories:** `20` (`18` newly acquired in `orchestra-acquisition/01-upstream-source/`, `336.77 MiB` total + `2` preserved durable checkouts: `goose` & `llama.cpp` `b13712`)
- **License Notices Preserved:** `18/18` copied into `/home/rd/.gemini/antigravity/scratch/orchestra-acquisition/03-license-notices/`
- **Canonical Manifest:** `engineering/acquisition/SOURCE-ACQUISITION-MANIFEST.json`

| ID | Wave / Domain | Repository | Commit SHA | License | Mode | Size (KiB) | Status | Target Subsystem |
|---|---|---|---|---|---|---:|---|---|
| `sqlite-vec` | `wave1-core` | `asg017/sqlite-vec` | `04d28bd217` | Apache-2.0 / MIT | shallow | 2728.2 | **BENCHMARKED** | vex.rs, memory_fabric.rs, Android LocalMemoryDb |
| `monty` | `wave1-core` | `pydantic/monty` | `14ddf4b87f` | MIT | sparse | 267.7 | **COMPONENT_SELECTED** | rust-core/src/sandbox.rs |
| `rmcp` | `wave1-core` | `modelcontextprotocol/rust-sdk` | `7dde3fffee` | Apache-2.0 | sparse | 2720.5 | **COMPONENT_SELECTED** | rust-core/src/mcp.rs (Nexus) |
| `skillspector` | `wave1-core` | `NVIDIA/SkillSpector` | `94770978f4` | Apache-2.0 | shallow | 14098.8 | **COMPONENT_SELECTED** | rust-core/src/shield.rs (Skill Shield) |
| `yara-x` | `wave1-core` | `VirusTotal/yara-x` | `4d30e6e62e` | BSD-3-Clause | sparse | 55732.1 | **COMPONENT_SELECTED** | rust-core/src/shield.rs |
| `cedar` | `wave1-core` | `cedar-policy/cedar` | `48982583c0` | Apache-2.0 | sparse | 1559.7 | **COMPONENT_SELECTED** | rust-core/src/shield.rs |
| `ast-grep` | `wave1-core` | `ast-grep/ast-grep` | `bdf1dfd54c` | MIT | sparse | 198.6 | **COMPONENT_SELECTED** | rust-core/src/context.rs, singularity.rs |
| `harness2` | `wave2-harness` | `google-research/harness2` | `6868817518` | Apache-2.0 | shallow | 7901.6 | **COMPONENT_SELECTED** | rust-core/src/singularity.rs, self_correct.rs |
| `gepa` | `wave2-harness` | `gepa-ai/gepa` | `787d151907` | MIT | shallow | 46283.0 | **IMPLEMENTATION_INSPECTED** | Offline harness eval sidecar |
| `jcode` | `wave2-harness` | `1jehuang/jcode` | `3cfcccca63` | MIT | sparse | 124.7 | **COMPONENT_SELECTED** | rust-core/src/state_machine.rs, kernel.rs |
| `ponytail` | `wave2-harness` | `DietrichGebert/ponytail` | `c01848810e` | MIT | shallow | 12691.7 | **COMPONENT_SELECTED** | singularity.rs prompt policy |
| `trafilatura` | `wave4-web-mem` | `adbar/trafilatura` | `202dca863d` | Apache-2.0 | shallow | 46429.0 | **IMPLEMENTATION_INSPECTED** | Web Intelligence sidecar |
| `scrapling` | `wave4-web-mem` | `D4Vinci/Scrapling` | `5ada7ab81b` | BSD-3-Clause | shallow | 10726.3 | **IMPLEMENTATION_INSPECTED** | Web Intelligence sidecar |
| `pageindex` | `wave4-web-mem` | `VectifyAI/PageIndex` | `75804be856` | MIT | shallow | 37416.0 | **IMPLEMENTATION_INSPECTED** | rust-core/src/context.rs (algorithm) |
| `musedive-android` | `wave5-android-voice` | `notef-neighbor/musedive-android` | `7aceac2de2` | Apache-2.0 | shallow | 959.8 | **COMPONENT_SELECTED** | mobile-android AccessibilityService |
| `openjarvis` | `wave5-android-voice` | `open-jarvis/OpenJarvis` | `5e15339ef6` | Apache-2.0 | shallow | 103239.0 | **IMPLEMENTATION_INSPECTED** | NanoFusionEngine & JARVIS |
| `iroh` | `wave5-android-voice` | `n0-computer/iroh` | `8c8b4be4f9` | Apache-2.0 / MIT | sparse | 1131.9 | **COMPONENT_SELECTED** | rust-core/src/relay.rs |
| `hyperflare` | `wave6-inference` | `NVIDIA/hyperflare-inference` | `73a95ac8c2` | Apache-2.0 | sparse | 640.8 | **HARDWARE_BLOCKED** | rust-core/src/basalt.rs / adapters.rs |
| `goose` | `wave2-harness` | `aaif-goose/goose` | `250d77def3` | Apache-2.0 | preserved-cache | 0.0 | **INTEGRATED** | rust-core/src/mcp.rs (INTEGRATED), context.rs (Phase 7G.2) |
| `llama.cpp` | `wave6-inference` | `ggml-org/llama.cpp` | `0376b39f91` | MIT | preserved-cache | 0.0 | **PRODUCTION_VERIFIED** | mobile-android JNI (liborchestra_llama_jni.so) & rust-core |
