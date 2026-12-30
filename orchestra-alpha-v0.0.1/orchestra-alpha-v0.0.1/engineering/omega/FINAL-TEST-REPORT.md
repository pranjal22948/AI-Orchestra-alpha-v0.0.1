# AI Orchestra Omega Infinity — Final Test Report

| Suite | Command / Scope | Passed | Failed | Ignored / Skipped | Notes |
|---|---|---:|---:|---:|---|
| **Rust Core (unit + integration)** | `cargo test -j 1 --manifest-path rust-core/Cargo.toml` | **276** | 0 | 3 | 0 compiler warnings; includes `wiki::tests`, `collective::tests`, `wasmtime_code_mode`, `mcp-server-time` |
| **Rust Core (`--release` overflow proof)** | `cargo test --release rust_core_release_enforces_integer_overflow_checks` | **1** | 0 | 0 | Confirms `overflow-checks = true` active in optimized desktop binary |
| **Shared Protocol (`--release`)** | `cargo test --release --manifest-path crates/orchestra-protocol/Cargo.toml` | **6** | 0 | 0 | Includes `GovernorBudget::checked_admit_usage` & release overflow trap |
| **Android Rust FFI (`--release`)** | `cargo test --release --manifest-path crates/orchestra-ffi-android/Cargo.toml` | **3** | 0 | 0 | Includes `i64::MIN`/`i32::MIN` JNI boundaries & release overflow trap |
| **Orchestra Network (`iroh` + `Loro`)** | `cargo test --manifest-path crates/orchestra-network/Cargo.toml` | **4** | 0 | 0 | Live two-peer encrypted QUIC pairing/cancel/revocation + Loro `u64::MAX` exhaustion |
| **First-Party C++ JNI Helpers (UBSan)** | `g++ -std=c++17 -O2 -fsanitize=undefined,signed-integer-overflow` | **ALL** | 0 | 0 | Tests UTF-8 streaming, prompt batching, `INT32_MAX`/`INT32_MIN`/`SIZE_MAX` bounds |
| **Desktop Frontend (`desktop-next`)** | `tsc --noEmit` + `vitest run` + `vite build` | **195** | 0 | 0 | 25/25 Vitest suites, 0 TS errors, `vite build` `5.03 s` with 0 warnings |
| **Android JVM Unit Tests** | `gradle testDebugUnitTest` + `lintVitalRelease` | **68** | 0 | 0 | Includes `canFitModelMb` negative/overflow guard + `zipalign -c -v -P 16 4` PASS |
| **Physical Pixel 10 (`58051FDCR00A4Z`)** | Foreground Airplane-Mode + Wi-Fi `STRICT_OFFLINE` | **PASS** | 0 | USB disconnected in final batch | 9 ARM64 Rust JNI (`252–360 µs`), Gemini Nano (`309 ms`), `llama.cpp` (`386 ms`), `0` sockets |
