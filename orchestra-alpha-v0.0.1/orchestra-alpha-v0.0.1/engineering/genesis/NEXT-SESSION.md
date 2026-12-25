# Project Genesis — Next Session Handoff

- **Branch:** `orchestra-2.0-dev`
- **Desktop RC Preserved:** `/tmp/orchestra-next-appimage/AI-Orchestra-Next-2.0.0-alpha.2-x86_64.AppImage` (`7.2M`, `ce6c2529...`) + `egui` fallback (`7.4M`)
- **Android APK Built & Verified on Pixel 10:** `mobile-android/app/build/outputs/apk/debug/app-debug.apk` (`SHA-256: 8b7700ef55d35e46dc7878bec66ee566b2af7dbb6df882014c0b23754bbdf4a8`)
- **Genesis Verification Archive:** `/home/rd/Downloads/ORCHESTRA-GENESIS-VERIFICATION.zip`
- **Next Recommended Vertical Slices:**
  1. Add **release-signed (shrunk R8) APK** target to bring `app-debug.apk` from `52 MB` down to `<10 MB`.
  2. Add **Android `BiometricPrompt`** gate for approving `waiting_approval` missions and remote emergency-stop actions.
  3. Add **Quick Settings `TileService`** & **Jetpack Glance** mission/Guardian widget.
  4. When owner approves weight transfer, benchmark **`qwen2.5:0.5b` (GGUF Q4)** or **`smollm2-135m`** on-device on Tensor G5 (`arm64-v8a`) with real thermal/battery telemetry.
  5. Wire desktop `desktop-next/` **Missions** and **Guardian** views to the new `orchestra-core mission` and `orchestra-core guardian` CLI commands.
