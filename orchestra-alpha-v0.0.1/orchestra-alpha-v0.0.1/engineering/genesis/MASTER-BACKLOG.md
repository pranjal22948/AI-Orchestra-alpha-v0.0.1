# Project Genesis — Master Backlog

| ID | Wave | Track | Task | Status | Notes |
|---|---|---|---|---|---|
| GEN-01 | 0 | Security | Ascension security closure & `GEN-SEC-01` Vault nonce redaction | **Verified** | `list_vault_state` redacts raw nonces; `vault_list_redacts_raw_nonces_gen_sec_01` PASS |
| GEN-02 | 1 | Mission | Durable SQLite Mission Engine (`rust-core/src/mission.rs`, 12 states, checkpoints) | **Verified** | `mission::tests` PASS + live `gen-p10-001` served to Pixel 10 |
| GEN-03 | 4 | Guardian | Strictly read-only Guardian health monitor (`rust-core/src/guardian.rs`) | **Verified** | Live Btrfs `1817`, RAM `5.7/15.3 GiB`, `51.0°C`, tmpfs `1.92 GiB` rendered on Pixel 10 |
| GEN-04 | 5 | Bridge | Loopback Mobile API in `rust-core/src/server.rs` (`/api/guardian`, `/api/missions`, `/api/chat`, `/api/nano/profiles`) | **Verified** | `401` rejected without token; live authenticated ADB-reverse connection verified |
| GEN-05 | 6–7 | Android | Native Kotlin + Jetpack Compose Material 3 (Material You) `mobile-android/` app | **Verified** | Built offline (`JDK 17`, `Gradle 8.9`, `AGP 8.6.0`, `Compose 2024.09.02`) in 70s |
| GEN-06 | 6–7 | Android | Physical Pixel 10 (`58051FDCR00A4Z`, `frankel`, Android 17) install, E2E, screenshots & perf | **Verified** | Cold launch `541 ms` (`503 ms` restart), `6 ms` median frame, `133.8 MiB` PSS, Reflex `546` (`1 ms`, `0 tok`), Keystore + History restart survival |
| GEN-07 | 8 | Nano | Orchestra Nano candidate matrix & honest on-device capability disclosure | **Verified** | Displayed live on Pixel 10 Knowledge tab; zero unapproved weight downloads |
| GEN-08 | 14 | Release | `ORCHESTRA-GENESIS-VERIFICATION.zip` + non-force push to `origin/orchestra-2.0-dev` | **Verified** | Packaged with APK, SHA-256, Pixel 10 screenshots, Guardian evidence & handoff docs |
| NF-01 | NF1 | Mobile | `HardwareProbe.kt`, `NanoFusionEngine.kt`, `onTrimMemory`, thermal headroom & `AICore` discovery | **Verified** | `v2.0.0-nano-fusion.2` (`2.03 MB`), `149 ms` cold launch, `96.6 MiB` PSS, `RAM 1406/11544 MiB` |
| NF-02 | NF2 | Nano | Live offline **Gemini Nano** (`com.google.mlkit:genai-prompt:1.0.0`, `nano-v4-full`, `32K` ctx) | **Verified** | `v2.0.0-nano-fusion.3` (`4.65 MB`), `ttft=466ms`, `total=1031ms`, `99.8 MiB` PSS, `30.8°C`, `Thermal 0` |
| NF-03 | NF3 | CPU | Official `llama.cpp` `b13712` ARMv9 + `qwen2.5-0.5b-q4.gguf` (`379 MB`, SHA-256 match) on Pixel 10 | **Verified (CLI)** | Peak **`6t: 225.60 pp64 / 65.94 tg32 t/s`**; `llama-completion` **`65.07 t/s`** (`32.2°C`, `Thermal 0`) |
| NF-04 | NF4 | GPU/TPU | `llama.cpp` Vulkan GPU (`PowerVR DXT-48-1536`) & Direct TPU delegate | **Blocked / Unsupported** | Prebuilt `b13712` omits `libggml-vulkan.so` (needs NDK `r27c`); direct TPU GGUF unsupported |
