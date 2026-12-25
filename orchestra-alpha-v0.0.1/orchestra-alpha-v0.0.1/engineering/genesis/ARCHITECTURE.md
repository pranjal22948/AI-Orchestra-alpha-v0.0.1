# Project Genesis — Architecture

## Hybrid Personal AI Topology (Pixel 10 + CachyOS Laptop)
1. **Desktop Core (`rust-core/`):**
   - `mission.rs`: Durable SQLite 12-state Mission Engine (`draft` → `completed`/`cancelled`/`blocked`) with transactional transition guard and checkpointing.
   - `guardian.rs`: Read-only host health inspector (Btrfs `corruption_errs`, `/proc/meminfo`, `/tmp` df, `/sys/class/thermal`, `BAT0`).
   - `server.rs`: Zero-dependency loopback HTTP/1.1 bridge (`127.0.0.1:8787`) with constant-time Bearer token auth, rate limiting, and Genesis routes (`/api/guardian`, `/api/missions`, `/api/chat`, `/api/nano/profiles`).
   - `vault.rs`: Synthetic-only credential broker with `fs2` lock, atomic write, and `GEN-SEC-01` nonce redaction on `list_vault_state`.
2. **Desktop Next (`desktop-next/`):** Preserved `v2.0.0-alpha.2` Tauri 2 + Svelte 5 workspace (`7.2 MiB` AppImage) and `egui` fallback (`7.4 MiB` AppImage).
3. **Orchestra Mobile (`mobile-android/`):**
   - Native **Kotlin + Jetpack Compose Material 3 (Material You)** app targeting physical **Pixel 10 (`frankel`, Android 17 / API 37)**.
   - **Android Keystore (AES-256-GCM)** encrypted Bearer pairing token (`allowBackup="false"`).
   - **Loopback-only `network_security_config.xml`** (`cleartextTrafficPermitted="false"` globally; allowed strictly for `127.0.0.1` / `localhost` over `adb reverse tcp:8787 tcp:8787`).
   - **Orchestra Reflex (`ReflexEngine.kt`):** On-device zero-LLM deterministic arithmetic, percentage, and unit-conversion engine verified offline.
