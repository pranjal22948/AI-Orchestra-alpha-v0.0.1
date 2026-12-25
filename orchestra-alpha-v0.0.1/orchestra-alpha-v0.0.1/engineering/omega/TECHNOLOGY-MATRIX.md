# Project Omega — Technology Selection Matrix

| Component | Selected Technology | License | Status | Rationale |
|---|---|---|---|---|
| Mobile UI | Kotlin 2.0 + Jetpack Compose Material 3 | Apache-2.0 | **LIVE** | Native 120 Hz, Material You, `208 ms` cold launch, `4.8 MB` APK |
| On-Device Gemini Nano | `com.google.mlkit:genai-prompt:1.0.0` (AICore) | ML Kit Terms | **LIVE** | Official GA API, `nano-v4-full`, `32K` ctx, offline verified |
| On-Device Qwen2.5 0.5B | `ggml-org/llama.cpp` `b13712` ARMv9 | MIT | **LIVE (Loopback)** | Sustained `64.58 -> 62.24 tok/s` (`6t`), `7/7` quality; in-process JNI blocked on NDK |
| Vulkan GPU | `llama.cpp` Vulkan (`PowerVR DXT-48-1536`) | MIT | **BLOCKED (NDK)** | Prebuilt `b13712` omits `libggml-vulkan.so`; needs NDK `r27c` |
| Direct TPU | Tensor G5 TPU delegate | n/a | **UNSUPPORTED** | No public API for arbitrary GGUF execution |
| Voice (STT / TTS) | Android `SpeechRecognizer` + `TextToSpeech` | Android SDK | **BUILT** | Zero APK bloat; `com.google.android.tts` confirmed installed; offline E2E pending |
| Local Memory | Android SQLite + FTS5 | Public Domain | **LIVE** | Provenance-tagged, interactive add/search/delete/export JSON |
| Web Retrieval | Open-Meteo + DuckDuckGo + Wikipedia + Nano synth | Keyless HTTPS | **LIVE** | Allowlisted HTTPS, `<=64 KiB`, prompt-injection delimited, Strict Offline blocked |
| Desktop Shell | Tauri 2 + Svelte 5 + Rust core | MIT / Apache-2.0 | **PRESERVED** | `7.2M` AppImage + `7.4M` egui fallback preserved |
