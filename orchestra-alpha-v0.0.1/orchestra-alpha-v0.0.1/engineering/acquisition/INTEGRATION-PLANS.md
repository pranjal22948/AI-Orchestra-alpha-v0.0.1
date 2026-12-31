# AI Orchestra — Harness, Nexus, Web & Android Integration Plans (Consolidated)

## 1. Harness Integration Plan (`HARNESS-INTEGRATION-PLAN`)
- **Targets:** `rust-core/src/{singularity.rs, self_correct.rs, context.rs, state_machine.rs, mission.rs}`
- **Acquired Sources:** `google-research/harness2` (`68688175`), `1jehuang/jcode` (`3cfcccca`), `aaif-goose/goose` (`250d77de`), `DietrichGebert/ponytail` (`c0184881`), `ast-grep/ast-grep` (`bdf1dfd5`), `gepa-ai/gepa` (`787d1519`).
- **Bounded Slices:**
  1. Port Goose `StructuredSummary` (`0.8` compaction) + `Ponytail` YAGNI pre-edit gate into `context.rs`.
  2. Port `jcode`'s `SoftInterruptMessage` / `InterruptSignal::fire` cooperative cancellation pattern into `state_machine.rs`.
  3. Implement frozen-weight **Propose–Probe–Compose** (`harness2`) inside `singularity.rs` using disposable Git worktrees + `bwrap` sandbox, keeping Shield/approval boundaries immutable.
  4. Connect `gepa` + `Harbor` offline evaluation sidecar to score harness candidates before promotion.

## 2. Nexus & Universal Tool Integration Plan (`NEXUS-INTEGRATION-PLAN`)
- **Targets:** `rust-core/src/{mcp.rs, shield.rs, sandbox.rs, vault.rs}`
- **Acquired Sources:** `modelcontextprotocol/rust-sdk` (`rmcp` @ `7dde3fff`), `pydantic/monty` (`14ddf4b8`), `VirusTotal/yara-x` (`4d30e6e6`), `NVIDIA/SkillSpector` (`94770978`), `cedar-policy/cedar` (`48982583`).
- **Bounded Slices:**
  1. Embed `SkillSpector`'s `4` YARA rule files (`agent_skills.yar`, `cryptominers.yar`, `hacktools.yar`, `webshells.yar`) via `yara-x` in `shield.rs` alongside existing Unicode-tag stripping (`mcp.rs`).
  2. Integrate `rmcp` for native Rust MCP stdio/HTTP transport with SHA-256 tool-description pinning and on-demand lifecycle eviction.
  3. Wire `pydantic/monty` (`LimitedAllocator`) behind `sandbox.rs` for deterministic Code Mode multi-tool scripts.

## 3. Web & Memory Integration Plan (`WEB-INTELLIGENCE-INTEGRATION-PLAN`)
- **Targets:** `rust-core/src/{vex.rs, memory_fabric.rs}` + optional Python sidecar
- **Acquired Sources:** `asg017/sqlite-vec` (`04d28bd2` — **compiled & benchmarked at `0.988 ms` top-5 KNN**), `adbar/trafilatura` (`202dca86`), `D4Vinci/Scrapling` (`5ada7ab8`), `VectifyAI/PageIndex` (`75804be8`).
- **Bounded Slices:**
  1. Link compiled `sqlite-vec` statically/dynamically into `rusqlite` for zero-daemon hybrid FTS5 + vector retrieval.
  2. Add bi-temporal `valid_at`/`invalid_at`/`source_sha256` columns (`Graphiti`) and 4-tier tables (`Hindsight`) to `memory_fabric.rs`.
  3. Implement on-demand Orchestra Technology Scout using official JSON/Atom feeds + `Trafilatura` clean extraction behind Shield egress allowlists.

## 4. Android & Offline JARVIS Integration Plan (`ANDROID-INTEGRATION-PLAN`)
- **Targets:** `mobile-android/app/src/main/java/dev/aiorchestra/mobile/`
- **Acquired Sources:** `notef-neighbor/musedive-android` (`7aceac2d`, `39` non-relay Kotlin files staged), `open-jarvis/OpenJarvis` (`5e15339e`), `n0-computer/iroh` (`8c8b4be4`).
- **Bounded Slices:**
  1. Port `PilotAccessibilityService.kt`, `ScreenTreeReader.kt`, `GestureDriver.kt`, `TextEntry.kt`, `AppLauncher.kt`, `PaymentStop.kt`, and `MuseCursor.kt` (zero Meta/Muse relay code) behind explicit consent, visible cursor + stop overlay, and `STRICT_OFFLINE`/`PHONE_ONLY` gates.
  2. Integrate `sqlite-vec` into `LocalMemoryDb` for on-device semantic memory.
  3. Integrate `sherpa-onnx` (`Moonshine` + `Kokoro-82M` + `Silero VAD`) after owner approval of compact ONNX speech weights, and evaluate `LiteRT-LM` when physical Pixel 10 reconnects.
