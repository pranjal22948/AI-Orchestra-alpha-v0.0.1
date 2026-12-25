# Project Omega — Active Blockers & Required Approvals

1. **Android NDK `r27c` Storage Blocker (`OMEGA-BLK-01`):**
   - **Required for:** In-process JNI `libllama.so` (removing `/data/local/tmp` `llama-server`) and Vulkan `libggml-vulkan.so` (`PowerVR DXT-48-1536`).
   - **Measured footprint:** `~640 MiB` compressed (`.zip`) + `~2.1 GiB` extracted + build intermediates.
   - **Current laptop `/tmp`:** `1.8 GiB` free (`78%` used) — **unsafe** to extract here.
   - **Current `/dev/nvme0n1p2` Btrfs:** `corruption_errs=1817` — **not written** without explicit owner authorization of a healthy build path.
2. **Direct Tensor G5 TPU Execution (`OMEGA-BLK-02`):**
   - No public API supports executing arbitrary custom GGUF weights directly on the Tensor G5 TPU.
3. **Offline Airplane-Mode Voice E2E (`OMEGA-BLK-03`):**
   - Requires physical owner voice/microphone test with airplane mode enabled to independently verify zero-network ASR + TTS end-to-end.
