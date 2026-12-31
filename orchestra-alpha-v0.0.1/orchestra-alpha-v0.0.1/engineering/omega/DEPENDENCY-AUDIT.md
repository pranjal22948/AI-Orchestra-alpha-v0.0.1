# AI Orchestra Omega Infinity — V15 Dependency Audit

## Workspace Dependency Footprint
| Crate / Package | Unique Crates / Packages | Duplicate-Version Lines | Notes |
|---|---:|---:|---|
| `rust-core` | 493 | 605 | Includes native `sqlite-vec 0.1.6`, `yara-x 1.15.0`, `cedar-policy 4.16.0`, `wasmtime`, `iroh 0.98.2` |
| `crates/orchestra-protocol` | 14 | 0 | Zero bloat, shared wire protocol |
| `crates/orchestra-network` | 442 | 575 | Native `iroh` QUIC P2P + Loro CRDT |
| `crates/orchestra-ffi-android` | 32 | 17 | Minimal ARM64 Android JNI surface |
| `desktop-next/src-tauri` | 363 | 506 | Tauri 2.11 + WebKitGTK 4.1 |
| `desktop-next` (npm) | 8 direct deps / 8 devDeps | — | Svelte 5, Vite 6.4.6, Vitest 3.2.7, TypeScript (`0` errors) |

## Compiler & Safety Profile Audit
- **Rust Toolchain:** `rustc 1.89.0` across all 6 Cargo roots.
- **`overflow-checks = true`:** Verified present in **both `[profile.dev]` and `[profile.release]`** across all 6 Cargo roots (`rust-core`, `desktop-next/src-tauri`, `desktop`, `crates/orchestra-protocol`, `crates/orchestra-network`, `crates/orchestra-ffi-android`).
- **New Dependencies Added in V15:** **0**.
