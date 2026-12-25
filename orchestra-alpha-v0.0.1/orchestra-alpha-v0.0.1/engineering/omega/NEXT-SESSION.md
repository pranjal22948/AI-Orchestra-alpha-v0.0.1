# Project Omega — Next Session Handoff

- **Branch:** `orchestra-2.0-dev`
- **Latest APK:** `v2.0.0-omega.2` (`versionCode=12`, `VoiceInteractionService` + `HorizonDreamEngine` + `WebSecurityPolicy` sanitizer)
- **Preserved Builds:** `v2.0.0-omega.1` (`16e9cfe6...`), `v2.0.0-jarvis.3` (`1379ad6c...`), `v2.0.0-jarvis.2` (`a3dd8ad0...`), `v2.0.0-nano-fusion.4` (`ed5221a9...`), `v2.0.0-nano-fusion.3` (`d1f8403b...`), Tauri AppImage (`7.2M`), egui AppImage (`7.4M`).
- **Archive:** `/home/rd/Downloads/ORCHESTRA-PROJECT-OMEGA-VERIFICATION.zip`
- **Owner Decision Needed (`RESOURCE-STATUS.md`):**
  - Choose **Option A** (delete `/tmp/orchestra-target` `3.0G` + `/tmp/appimage_extracted_*` `~150M` → `~4.9 GiB` free in `/tmp`, preserves all source/models/AppImages), **Option B** (external USB/SSD ≥ 6 GiB), or **Option C** (GitHub Actions ARM64 NDK + Vulkan build) to unblock **`llama.cpp` JNI + Vulkan GPU**.
- **Next Unblocked Executable Tasks:**
  1. Test **offline airplane-mode voice conversation** (`Tap to Talk` → `SpeechRecognizer` → `JarvisTools` / `GeminiNano` → `TTS` spoken reply).
  2. Add **Android unit tests** (`src/test/`) for `ReflexEngine`, `AdaptiveCpuScheduler`, `GgufInspector`, and `WebSearchProvider.buildUntrustedSynthesisPrompt`.
  3. Add **Jetpack Glance** home-screen widget (`Tap to Talk` + `Memory count` + `Battery/Thermal`).
  4. Add **`BiometricPrompt`** gate for approving `waiting_approval` laptop missions.
- **Blocked Pending Owner Approval:**
  - Healthy `>= 3.5 GiB` build location for **Android NDK `r27c`** (`~640 MiB` zip / `~2.1 GiB` extracted + intermediates) to unlock in-process JNI `libllama.so` and **Vulkan `libggml-vulkan.so`**.
