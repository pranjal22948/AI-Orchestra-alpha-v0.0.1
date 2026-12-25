# Project JARVIS Infinity — Master Backlog

| ID | Wave | Track | Task | Status | Notes |
|---|---|---|---|---|---|
| JAR-01 | 1 | Qwen | `QwenLocalProvider.kt` (ChatML SSE loopback `127.0.0.1:8080`, cancel, TTFT, tok/s) | **Verified** | Sustained `64.58 -> 62.24 tok/s` (32–256 tok), `7/7` quality, `30.1°C` |
| JAR-02 | 1 | GGUF | `GgufInspector.kt` (bounded v2/v3 header validator on app-scoped `files/models/`) | **Verified** | Fixed `0660 -> 0644` permission defect caught in `p10-nf4-compute-lab.png` |
| JAR-03 | 2–3 | Voice | `VoiceEngine.kt` (`SpeechRecognizer` offline-preferred + `TextToSpeech` + RMS + interrupt) | **Built (UI verified)** | Zero raw audio retained; `com.google.android.tts` confirmed installed |
| JAR-04 | 4 | UI/Persona | `JarvisOrb.kt`, `JarvisVoiceScreen.kt`, `JarvisPersonality.kt`, Strict Offline mode | **Built (UI verified)** | `v2.0.0-jarvis.1` (`4.8 MB`, `263 ms` cold launch, `109.4 MiB` PSS) |
| JAR-05 | 5 | Vulkan | `llama.cpp` `libggml-vulkan.so` (`PowerVR DXT-48-1536`, Vulkan `1.4.0`) | **Blocked** | Needs NDK `r27c` (`~640 MiB` zip / `~2.1 GiB` extracted > `/tmp` `1.8G` free) |
| JAR-06 | 6 | Governor | `AdaptiveCpuScheduler.kt` (`1P+5M+2E -> auto 6t`) + 11-mode `NanoFusionEngine.kt` | **Verified** | Live topology discovered on Tensor G5; disabled unsupported GPU slider |
| JAR-07 | 7 | Memory | `LocalMemoryDb.kt` (SQLite + FTS5, provenance tags, dedup, export) | **Built (UI verified)** | `verified_fact` / `user_statement` / `model_inference` |
| JAR-08 | 8 | Tools | `JarvisTools.kt` (typed clock, Reflex, batt/RAM/storage/thermal, memory, timer, settings) | **Built (UI verified)** | Strictly zero shell execution |
| JAR-09 | 13 | Council | `CooperationEngine.kt` (Parallel, Qwen→Nano Review, Qwen Classify→Nano Answer) | **Built (UI verified)** | Wired into Chat `Coop` chip |
| JAR-10 | 1 | JNI | In-process `libllama.so` JNI (removing `/data/local/tmp` `llama-server`) | **Blocked** | Same NDK `r27c` space requirement as JAR-05 |
| JAR-11 | 9–12 | Advanced | Wake word, `VoiceInteractionService`, CameraX/OCR, Glance widget, BiometricPrompt | **Planned** | Next vertical slices after NDK storage approval |
