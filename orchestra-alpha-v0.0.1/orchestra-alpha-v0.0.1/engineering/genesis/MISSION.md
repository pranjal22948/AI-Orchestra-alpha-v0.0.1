# AI Orchestra — Project Genesis Mission

- **Mission:** Transform AI Orchestra from a verified desktop workspace (`v2.0.0-alpha.2`, `7d08947`) into an autonomous personal intelligence platform with durable missions, read-only Guardian monitoring, secure loopback mobile API, and a **native Kotlin + Jetpack Compose Material 3 (Material You) Android companion app (`mobile-android/`) running on the physical Google Pixel 10 (`frankel`, Android 17 / API 37)**.
- **Branch:** `orchestra-2.0-dev`
- **Base Checkpoint:** `7d08947` (preserving `AI-Orchestra-Next-2.0.0-alpha.2-x86_64.AppImage` and `egui` fallback AppImage).
- **Physical Device:** Google Pixel 10 (`58051FDCR00A4Z`, `frankel`, Tensor G5, `1080x2424 @ 420 dpi`, `arm64-v8a`, Android 17 / API 37).
- **Safety Boundaries:** Zero NDK/SDK/model downloads; zero Btrfs repairs/writes; `>= 4 GiB` host RAM; `0 B` `/swapfile`; `adb reverse` loopback-only mobile bridge; zero access to personal phone photos, messages, contacts, or unrelated apps.
