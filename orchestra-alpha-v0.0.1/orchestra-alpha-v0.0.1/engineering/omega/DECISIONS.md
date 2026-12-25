# Project Omega — Key Architecture Decisions

1. **Native Kotlin + Compose for Android:** Preserved for `~200 ms` cold launch, Material You, Keystore, direct JNI `libllama.so`, and official ML Kit GenAI `1.0.0`.
2. **Quarantine PowerVR Vulkan (`GGML_VK_VISIBLE_DEVICES=-1`):** Physical Pixel 10 testing proved `libggml-vulkan.so` crashes with `vk::Device::createComputePipeline: ErrorUnknown` on default auto-dispatch. Kept quarantined while keeping `DT_NEEDED` satisfied and providing `:vkprobe` for future isolated shader tests.
3. **Zero Uncached Gradle Bloat:** Used native platform `AppWidgetProvider`, `android.hardware.biometrics.BiometricPrompt`, `VoiceInteractionService`, and `NotificationListenerService` rather than downloading heavy external AndroidX wrappers when offline.
4. **Honest Status Taxonomy:** Never claim `GOAL_COMPLETE` while PowerVR Vulkan, Direct TPU GGUF, human airplane-mode voice E2E, or full Rust disposable-repo Singularity mission E2E remain incomplete.
