# Project Omega — Master Backlog (Verified Status)

| ID | Wave | Task | Status | Evidence / Notes |
|---|---|---|---|---|
| OMG-01 | 1–2 | Offline `VoiceEngine` (`TTS` + `SpeechRecognizer`) + `JarvisOrb` | **Built (UI verified)** | `p10-jarvis1-orb.png`; airplane-mode human speech E2E pending |
| OMG-02 | 3 | In-app Qwen2.5 0.5B ChatML loopback (`127.0.0.1:8080`) | **Verified (Loopback)** | `p10-jarvis3-qwen-clean.png` (`697ms`, `37.0 t/s`, no `null` prefix) |
| OMG-03 | 3–4 | Self-contained JNI `libllama.so` + Vulkan `libggml-vulkan.so` (`arm64-v8a`) | **Built (`omega.3`, pending device test)** | `17 MiB` total stripped `.so` bundled (`libggml-vulkan.so` `8.8M`, `libllama.so` `4.7M`, `liborchestra_llama_jni.so` `41K`) |
| OMG-04 | 5 | `AdaptiveCpuScheduler` (`1P+5M+2E -> 6t`) + 11-mode Governor | **Verified** | `p10-jarvis1-compute-lab.png`; unsupported GPU slider disabled |
| OMG-05 | 7 | `VoiceInteractionService` + `VoiceInteractionSessionService` + `RoleManager` | **Built (`omega.2`)** | User opt-in default assistant only (`supportsLaunchVoiceAssistFromKeyguard=false`) |
| OMG-06 | 8 | Interactive SQLite FTS5 Memory Manager (Add/Search/Delete/Export) + `HorizonDreamEngine` | **Built (`omega.2`)** | Provenance-tagged, JSON export, charging/thermal Dream hygiene |
| OMG-07 | 9 | Typed `JarvisTools` + Expanded `ReflexEngine` | **Verified** | Clock, batt/RAM/storage/thermal, timer, word count, reverse, sort, date math |
| OMG-08 | 12 | `WebSearchProvider` + `Web->Nano` cited synthesis + `WebSecurityPolicy` sanitizer | **Verified** | `4/4` synthetic injection tests PASS; tool execution strictly disabled during synthesis |
| OMG-09 | 14 | `CooperationEngine` (Parallel / Qwen→Nano / Classify→Nano) | **Built (UI verified)** | Wired into Chat `Coop` chip |
| OMG-10 | 10–11 | Wake word, CameraX/OCR, `BiometricPrompt`, Glance widgets | **Planned** | Next unblocked Android vertical slices |
| OMG-11 | 16–24 | Complete Desktop Forge, Mission Engine, Observatory, Automation Studio | **Planned** | Existing `desktop-next/` AppImage (`7.2M`) preserved |
