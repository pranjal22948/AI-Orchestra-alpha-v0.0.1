# Project Nano Fusion — Next Session Handoff

- **Branch:** `orchestra-2.0-dev`
- **Desktop RC Preserved:** `/tmp/orchestra-next-appimage/AI-Orchestra-Next-2.0.0-alpha.2-x86_64.AppImage` (`7.2M`, `ce6c2529...`) + `egui` fallback (`7.4M`)
- **Latest Android APK (`v2.0.0-nano-fusion.3`):** `mobile-android/app/build/outputs/apk/release/app-release.apk` (`4.65 MB`, `SHA-256: d1f8403b1236f721972fe1428ee0e09dab82ee79acd70c5181ac27b4fe4026d2`)
- **Verification Archive:** `/home/rd/Downloads/ORCHESTRA-NANO-FUSION-COMPLETE-VERIFICATION.zip`
- **Key Tensor G5 Hardware Finding:** Default `cpuThreads = 6` (`1× Prime @ 3.78 GHz + 5× Perf @ 3.05 GHz`) — hits **`225.60 pp64 / 65.94 tg32 t/s`** on `qwen2.5-0.5b-q4.gguf` (`b13712` ARMv9), beating `8t` (`197.83 / 52.87 t/s`) due to `2× Eff` core barrier drag.
- **Next Recommended Vertical Slices:**
  1. Set **`cpuThreads = 6` as the default** Tensor G5 profile in `NanoFusionEngine.kt` and integrate in-app `llama.cpp` JNI / `llama-server` loopback adapter for `qwen2.5-0.5b-q4.gguf`.
  2. When additional healthy disk/tmpfs space is approved, install **Android NDK `r27c`** and compile `libggml-vulkan.so` to benchmark PowerVR DXT-48-1536 (`Vulkan 1.4.0`) vs `6t` ARMv9 CPU.
  3. Add **Android `BiometricPrompt`** gate for approving `waiting_approval` missions and remote emergency-stop actions.
  4. Wire desktop `desktop-next/` **Missions** and **Guardian** views to `orchestra-core mission` and `orchestra-core guardian`.
  5. Evaluate Tailscale private-overlay wireless pairing (`WIRELESS-DESIGN.md`).
