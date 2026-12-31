# Project JARVIS Infinity — Next Session Handoff

- **Branch:** `orchestra-2.0-dev`
- **Latest APK (`v2.0.0-jarvis.1`):** `mobile-android/app/build/outputs/apk/release/app-release.apk` (`4.8 MB`, `SHA-256: dbe36067454ce8343d2f694586a983298c30d24b5bcaa2f393f6ef92528206b1`)
- **Preserved APKs:** `v2.0.0-nano-fusion.4` (`ed5221a9...`), `v2.0.0-nano-fusion.3` (`d1f8403b...`), plus Desktop AppImages (`7.2M` Tauri + `7.4M` egui).
- **Archive:** `/home/rd/Downloads/ORCHESTRA-JARVIS-INFINITY-VERIFICATION.zip`
- **Owner Decision Needed for Next Wave:**
  - Approve healthy storage location (≥ 3 GiB free, off damaged Btrfs & outside current `1.8G`-free `/tmp`) for **Android NDK `r27c`** (`~640 MiB` zip / `~2.1 GiB` extracted) to unlock **both** in-process JNI `libllama.so` and **Vulkan `libggml-vulkan.so`** PowerVR DXT-48-1536 GPU benchmarks.
- **Immediate Safe Next Slices (No NDK Required):**
  1. Fix the 2 minor `Icons.AutoMirrored.Outlined.VolumeUp/VolumeOff` deprecation warnings.
  2. Add **Android unit tests** for `AdaptiveCpuScheduler`, `GgufInspector`, `JarvisTools`, and `ReflexEngine`.
  3. Add **live microphone end-to-end voice test** (`Tap to Talk` → `SpeechRecognizer` → `JarvisTools` / `GeminiNano` → `TextToSpeech` spoken output).
  4. Add **Jetpack Glance** widget + **`BiometricPrompt`** gate for approving `waiting_approval` missions.
