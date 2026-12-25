# Project JARVIS Infinity — Architecture & Technology Matrix

| Subsystem | Technology | Status | Notes |
|---|---|---|---|
| **Mobile Shell** | Kotlin 2.0 + Jetpack Compose Material 3 | **LIVE** | `v2.0.0-jarvis.1`, R8 shrunk (`~4.8 MB`) |
| **On-Device Gemini Nano** | `com.google.mlkit:genai-prompt:1.0.0` (AICore) | **LIVE** | `nano-v4-full`, `32K` ctx, `ttft=466ms`, `total=1031ms` |
| **On-Device Qwen2.5 0.5B** | `llama.cpp` `b13712` ARMv9 (`llama-server` loopback) | **LIVE** | ChatML SSE `127.0.0.1:8080`, `6t: 64.58 -> 62.24 tok/s` (32–256 tok), `7/7` quality |
| **GGUF Safety Validator** | `GgufInspector.kt` (bounded v2/v3 header parser) | **LIVE** | Rejects bad magic, truncated files, `>8 GiB` |
| **Adaptive CPU Scheduler** | `AdaptiveCpuScheduler.kt` (sysfs `cpufreq` topology) | **LIVE** | Discovers `1P + 5M + 2E -> auto 6t` on Tensor G5 |
| **Heterogeneous Governor** | `NanoFusionEngine.kt` (11 modes) | **LIVE** | Automatic, Max Perf, Balanced, Battery, Phone Only, Privacy, CPU, GPU, Nano, Parallel, Custom |
| **Multi-Model Cooperation** | `CooperationEngine.kt` (Qwen + Nano) | **LIVE** | Parallel, Qwen→Nano Review, Qwen Classify→Nano Answer |
| **Offline Voice Engine** | `VoiceEngine.kt` (`SpeechRecognizer` + `TextToSpeech`) | **LIVE** | `EXTRA_PREFER_OFFLINE=true`, live RMS amplitude, instant interrupt |
| **JARVIS Orb UI** | `JarvisOrb.kt` + `JarvisVoiceScreen.kt` | **LIVE** | Real RMS-reactive Canvas orb, reduced-motion support |
| **Local Personal Memory** | `LocalMemoryDb.kt` (SQLite + FTS5) | **LIVE** | Provenance tags (`verified_fact`/`user_statement`/`model_inference`), dedup, export |
| **Typed Tool Registry** | `JarvisTools.kt` | **LIVE** | Clock, Reflex, Battery/RAM/Storage/Thermal, Memory Save/Recall, Timer Intent, Settings |
| **In-Process JNI `libllama.so`** | Android NDK `r27c` | **BLOCKED** | NDK `~640 MiB` zip / `~2.1 GiB` extracted exceeds `/tmp` `1.8G` free |
| **Vulkan GPU Backend** | `libggml-vulkan.so` (`PowerVR DXT-48-1536`) | **UNBUILT** | Official `b13712` Android tarball omits `libggml-vulkan.so`; requires NDK `r27c` |
| **Direct TPU GGUF Delegate** | Tensor G5 TPU | **UNSUPPORTED** | No public API for arbitrary GGUF execution |
