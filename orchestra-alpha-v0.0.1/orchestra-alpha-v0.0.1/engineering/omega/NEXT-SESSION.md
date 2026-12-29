# Project Omega — Next Session Handoff (Post-rmcp 3.17.1, MuseDive Guard & Release Audit)

- **Durable Workspace:** `/home/rd/.gemini/antigravity/scratch/orchestra-work` (`orchestra-2.0-stabilization`, `orchestra-2.0-dev` @ `a8ffa53` untouched).
- **Language Freeze Policy (Active):** Preserve Rust, Kotlin, C/C++, TypeScript, Svelte, Python, CUDA. Do not introduce Blood, Zig, or new language runtimes.
- **Verified Baselines (`rustc 1.89.0` preserved):**
  - Rust Core: **`263/263` PASS** (`0` warnings) — **5 Native Crates LIVE**: `sqlite-vec 0.1.6`, `yara-x 1.15.0` (+ single `wasmtime 40.0.4`), `cedar-policy 4.16.0`, `tree-sitter 0.26.13` + `tree-sitter-rust 0.24.2`, **`rmcp 3.17.1`** (live stdio MCP E2E with YARA-X + Cedar).
  - Stripped Release Binary (`orchestra-core`): **`35,671,504` B (`34.02 MiB`)**, **`2.85 ms`** median startup latency (`cargo build --release --locked -j 1`: `820s`).
  - Desktop Frontend: **`189/189` Vitest (`22` suites)** + **`tsc --noEmit` 0 errors**.
  - Android: **`65/65` JVM tests (`10` suites)** + **`lintRelease --offline` 0 errors** (including `MuseDive`-adapted `DeviceAutomationGuard.kt`).
- **Exact Next Authorized Sequential Slices:**
  1. **Native `iroh = "=0.98.2"`** (MIT/Apache-2.0, MSRV `1.89`) two-local-peer encrypted QUIC pairing & streaming test in `rust-core/src/relay.rs`.
  2. **Android AccessibilityService UI Integration:** Connect `DeviceAutomationGuard.kt` to `PilotAccessibilityService` / `ScreenTreeReader` / `GestureDriver` and run `assembleRelease --offline` + 7/7 `.so` SHA-256 verification.
  3. **Live Local Coding LLM Acceptance:** Connect `LoopbackLlmPatchProvider` to an authorized local coding model when available; physical Pixel 10 & RTX 5090 Laptop remain `HARDWARE_BLOCKED`.
