# Project JARVIS Infinity — Verification Results

## Build & Runtime (`v2.0.0-jarvis.3`)
- **R8 Release APK:** `mobile-android/app/build/outputs/apk/release/app-release.apk` (`~4.8 MB`, `0` errors, `0` warnings)
- **Prior Verified Build (`v2.0.0-jarvis.2`):** `4.8 MB`, `SHA-256: a3dd8ad00c8dea0e03e7ce3083f62ac88d9f8ed1268eaae20bfcc0eac8cd8639`
  - Cold launch: **`251 ms`** (`WaitTime: 254 ms`)
  - Total PSS: **`103.0 MiB`** (`105,453 KiB`), Total RSS: **`216.0 MiB`**
  - `gfxinfo` (`330` frames): **`P50 6 ms` / `P90 7 ms` / `P95 8 ms` / `0.91%` jank** (`3/330`)
  - Battery **`49%`**, Temp **`31.1°C`**, **`Thermal Status: 0`** (Nominal)

## Live Web & Realtime Data (`WebSearchProvider.kt`)
- **Privacy Gate:** Hard-blocked (fail-closed) when `OperatingPrivacyMode` is `STRICT_OFFLINE` or `PHONE_ONLY`.
- **Allowlisted HTTPS Hosts:** `api.duckduckgo.com`, `en.wikipedia.org`, `geocoding-api.open-meteo.com`, `api.open-meteo.com`.
- **Bounds:** `4s` connect / `5s` read / `<= 64 KiB` body / `instanceFollowRedirects = false`.
- **Zero API keys, zero tracking, full source URL provenance.**

## Sustained Qwen2.5 0.5B (`llama-server` `b13712`, `6t`, ChatML)
- `32 tok`: **`64.58 tok/s`** | `128 tok`: **`63.32 tok/s`** | `256 tok`: **`62.24 tok/s`**
- Quality Suite: **`7/7 PASS`** (`arithmetic`, `classification`, `summarization`, `qa`, `json`, `coding`, `instruction`)
- Process RSS: `llama-server` `687.3 MiB`, `com.google.android.aicore` `121.9 MiB`, `dev.aiorchestra.mobile` `94.1 MiB` PSS
