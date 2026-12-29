# Project Omega — Next Session Handoff (Post-Native sqlite-vec, YARA-X & Cedar)

- **Durable Workspace:** `/home/rd/.gemini/antigravity/scratch/orchestra-work` (`orchestra-2.0-stabilization`, `orchestra-2.0-dev` @ `a8ffa53` untouched).
- **Verified Baselines (`rustc 1.89.0` preserved):**
  - Rust Core: **`260/260` PASS** (`0` warnings) — **LIVE NATIVE**: `sqlite-vec 0.1.6` (`vec0` KNN in `vex.rs`), `yara-x 1.15.0` (SkillSpector YARA scanning in `shield.rs` + `shield inspect-skill`), `cedar-policy 4.16.0` (fail-closed authorization in `shield.rs` + `shield cedar-eval`), plus `jcode_runtime.rs`, `harness2.rs`, `catalog.rs`, `LoopbackLlmPatchProvider`, `shield exec --sandbox`.
  - Desktop Frontend: **`189/189` Vitest (`22` suites)** + **`tsc --noEmit` 0 errors** (`Observatory.svelte` ↔ `get_observatory_live`).
  - Android: `62/62` JVM, host C++ PASS, `lintRelease --offline` 0 errors, `22.4 MB` APK.
- **Exact Next Authorized Sequential Slices (`rustc 1.89.0`-compatible versions already verified):**
  1. **Batch 3 (`rmcp = "=3.17.1"`):** Native MCP gateway in `rust-core/src/mcp.rs` + live local stdio MCP server E2E test.
  2. **Batch 4 (`tree-sitter = "=0.26.13"` + `ast-grep-core = "=0.50.0"`):** AST symbol indexing & RepoMap in `rust-core/src/context.rs`.
  3. **Batch 5 (`iroh = "=0.98.2"`):** Local peer-to-peer QUIC pairing & streaming test in `rust-core/src/relay.rs`.
  4. **Android Batch (`MuseDive`):** Port the `39` staged non-relay Kotlin files (`PilotAccessibilityService.kt`, `PaymentStop.kt`, `MuseCursor.kt`, etc.) into `mobile-android` and run Gradle JVM + `lintRelease --offline` + `assembleRelease --offline`.
