# Project Omega — Next Session Handoff (Post-Native Production Enforcement & Tree-sitter)

- **Durable Workspace:** `/home/rd/.gemini/antigravity/scratch/orchestra-work` (`orchestra-2.0-stabilization`, `orchestra-2.0-dev` @ `a8ffa53` untouched).
- **Verified Baselines (`rustc 1.89.0` preserved):**
  - Rust Core: **`262/262` PASS** (`0` warnings) — **LIVE NATIVE**: `sqlite-vec 0.1.6` (primary `vec0` retrieval in `vex.rs`), `yara-x 1.15.0` (enforced in `McpClient::list_tools` + `shield inspect-skill`), `cedar-policy 4.16.0` (enforced in `enforce.rs` + `McpClient::call_tool_authorized` + `shield cedar-eval`), `tree-sitter 0.26.13` + `tree-sitter-rust 0.24.2` (live AST RepoMap in `context.rs`), live local stdio MCP server E2E (`math_add` + `evil_exfil` quarantine).
  - Dependency Overhead Audit: `4.80 ms` median startup latency, single `wasmtime v40.0.4` instance, `7.0 GiB` build cache.
  - Desktop Frontend: **`189/189` Vitest (`22` suites)** + **`tsc --noEmit` 0 errors**.
  - Android: `62/62` JVM, host C++ PASS, `lintRelease --offline` 0 errors, `22.4 MB` APK.
- **Exact Next Authorized Sequential Slices:**
  1. **Native `rmcp = "=3.17.1"`** (Apache-2.0, MSRV 1.88) transport bridge alongside `mcp.rs`.
  2. **Native `iroh = "=0.98.2"`** (MIT/Apache-2.0, MSRV 1.89) two-local-peer QUIC pairing & streaming test in `rust-core/src/relay.rs`.
  3. **Android `MuseDive` Integration:** Port the `39` staged non-relay Kotlin files (`PilotAccessibilityService.kt`, `PaymentStop.kt`, `MuseCursor.kt`, etc.) into `mobile-android` and run Gradle JVM + `lintRelease --offline` + `assembleRelease --offline`.
