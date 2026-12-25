# Project Omega — Master Backlog (Verified Status)

| ID | Wave | Task | Status | Evidence / Notes |
|---|---|---|---|---|
| OMG-01 | 1–2 | Offline `VoiceEngine` (`TTS` + `SpeechRecognizer`) + `JarvisOrb` | **Built (UI verified)** | `p10-jarvis1-orb.png`; airplane-mode human speech E2E pending |
| OMG-02 | 3 | Self-contained in-process `llama.cpp` JNI CPU (`6t`, ZERO ADB, ZERO `llama-server`) | **LIVE VERIFIED (`omega.5`)** | `p10-omega5-inprocess-jni-success.png` (`621 ms` load, `ttft=272 ms`, `812 ms` / `17 tok`, `771.3 MiB` PSS, `27.9°C`) |
| OMG-03 | 4 | Vulkan GPU (`libggml-vulkan.so` on PowerVR DXT-48-1536) | **Root-caused (`UNSUPPORTED`)** | `omega.3` caught `vk::Device::createComputePipeline: ErrorUnknown`; safely quarantined via `GGML_VK_VISIBLE_DEVICES=-1` |
| OMG-04 | 5 | `AdaptiveCpuScheduler` (`1P+5M+2E -> 6t`) + 11-mode Governor | **Verified** | `p10-jarvis1-compute-lab.png`; unsupported GPU slider disabled |
| OMG-05 | 7 | `VoiceInteractionService` + `VoiceInteractionSessionService` + `RoleManager` | **Built (`omega.2`)** | User opt-in default assistant only (`supportsLaunchVoiceAssistFromKeyguard=false`) |
| OMG-06 | 8 | Interactive SQLite FTS5 Memory Manager (Add/Search/Delete/Export) + `HorizonDreamEngine` | **Built (`omega.2`)** | Provenance-tagged, JSON export, charging/thermal Dream hygiene |
| OMG-07 | 9 | Typed `JarvisTools` + Expanded `ReflexEngine` | **Verified** | Clock, batt/RAM/storage/thermal, timer, word count, reverse, sort, date math |
| OMG-08 | 12 | `WebSearchProvider` + `Web->Nano` cited synthesis + `WebSecurityPolicy` sanitizer | **Verified** | `4/4` synthetic injection tests PASS; tool execution strictly disabled during synthesis |
| OMG-09 | 14 | `CooperationEngine` (Parallel / Qwen→Nano / Classify→Nano) | **Built (UI verified)** | Wired into Chat `Coop` chip |
| OMG-12 | 13 | 16 Singularity Slash Commands (`SlashCommandParser.kt`) | **Built (`omega.8`)** | `/goal`, `/plan`, `/teamwork`, `/learn`, `/review`, `/test`, `/debug`, `/research`, `/build`, `/benchmark`, `/resume`, `/checkpoint`, `/rollback`, `/audit`, `/optimize`, `/stop` |
| OMG-13 | 29 | Compute `JNI READY` + `Load`/`Unload` + `onTrimMemory` + offline TTS check | **Verified (`omega.7`)** | `p10-omega7-compute-jni-ready.png` (`2244/11544 MiB`, `Batt 54%+`) |
| OMG-10 | 10–11 | Wake word, CameraX/OCR, `BiometricPrompt`, Glance widgets | **Planned** | Next unblocked Android vertical slices |
| OMG-11 | 16–24 | Complete Desktop Forge, Mission Engine, Observatory, Automation Studio | **Planned** | Existing `desktop-next/` AppImage (`7.2M`) preserved |
