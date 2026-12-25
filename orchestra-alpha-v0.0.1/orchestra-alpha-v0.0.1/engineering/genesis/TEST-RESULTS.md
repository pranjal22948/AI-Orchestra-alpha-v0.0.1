# Project Genesis — Verification & Test Results

## Rust Core (`orchestra-core`)
- `cargo test --offline -- vault::tests mission::tests guardian::tests server::tests`: **7/7 PASS**
  - `vault::tests::vault_list_redacts_raw_nonces_gen_sec_01`: PASS
  - `mission::tests::mission_lifecycle_transitions_and_checkpoint_recovery`: PASS
  - `guardian::tests::guardian_snapshot_is_read_only_and_structured`: PASS
  - `server::tests::non_loopback_bind_requires_strong_auth_token`: PASS
  - `server::tests::headless_service_end_to_end_jobs_cancel_auth_and_limits`: PASS
- `cargo build --release --offline`: **PASS** (`20.33s`)

## Native Android APK (`mobile-android/`)
- Offline build (`JAVA_HOME=/home/rd/.local/jdk-17`, `Gradle 8.9 --offline`): **BUILD SUCCESSFUL** (`70s`, `35` tasks)
- Artifact: `app-debug.apk` (`51.95 MB`, `SHA-256: 8b7700ef55d35e46dc7878bec66ee566b2af7dbb6df882014c0b23754bbdf4a8`)

## Physical Pixel 10 (`58051FDCR00A4Z`, `frankel`, Android 17 / API 37, Tensor G5)
- **Install:** `android install` succeeded (`51.95 MB` delta/standard install)
- **Cold launch:** `541 ms` (`503 ms` after force-stop), **Warm launch:** `144 ms`
- **Memory (`dumpsys meminfo`):** `164.8 MiB` initial PSS -> `133.8 MiB` (`136,995 kB`) PSS steady-state across all 5 tabs
- **Frame timings (`dumpsys gfxinfo`, debug build):** `287` frames, **50th percentile `6 ms`**, 95th `26 ms`, 99th `109 ms`, Janky `18 (6.27%)`
- **Battery / Thermal:** `43%`, `31.8°C`
- **Auth Guard (Scenario J):** Missing Bearer token returned live `401 Unauthorized` over `adb reverse tcp:8787 tcp:8787`
- **Keystore Pairing & Restart Persistence (Scenarios G/H):** Token encrypted in Android Keystore (`AES/GCM/NoPadding`), survived `am force-stop` + cold restart and auto-reconnected
- **Guardian Live Read-Only Telemetry (Scenario F):** `RAM 5.7 / 15.3 GiB`, `tmpfs 1.92 GiB free`, `CPU 51.0°C`, `Btrfs corruption_errs: 1817 (preserved read-only)`
- **Durable Missions:** `gen-p10-001` (`RUNNING`, checkpoint `"Gradle offline APK built cleanly"`) rendered live from SQLite
- **On-Device Reflex (Offline Zero-LLM):** `Compute 42 * 13` -> **`546`** (`1 ms`, `0 tok`, `verified (on-device-reflex:arithmetic)`), History count `2` persisted across restart
