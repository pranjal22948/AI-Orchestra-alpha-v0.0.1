# Project Omega — Active Blockers & Required Approvals

1. **PowerVR DXT-48-1536 Vulkan Driver Compatibility (`OMEGA-BLK-VK`):**
   - Official NDK `r27c` **is now downloaded and resolved** — `libggml-vulkan.so` (`8.79 MiB` stripped) is built and bundled inside `v2.0.0-omega.3`+.
   - On live Pixel 10 hardware, PowerVR DXT-48-1536 threw **`vk::UnknownError: vk::Device::createComputePipeline: ErrorUnknown`**.
   - **Mitigation active:** Quarantined via `GGML_VK_VISIBLE_DEVICES=-1` (pure ARM64 CPU `6t` active) + crash-isolated `:vkprobe` service (`VulkanProbeService.kt`).
2. **Direct Tensor G5 TPU Execution (`OMEGA-BLK-TPU`):**
   - No public API supports executing arbitrary custom GGUF weights directly on the Tensor G5 TPU.
3. **Human Airplane-Mode Microphone Voice E2E (`OMEGA-BLK-VOICE`):**
   - Requires physical owner speech/microphone test with airplane mode enabled to independently verify zero-network ASR + TTS end-to-end.
