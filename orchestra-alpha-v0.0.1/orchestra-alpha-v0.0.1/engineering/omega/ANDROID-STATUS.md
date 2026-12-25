# Project Omega — Android Status (`mobile-android/`, `v2.0.0-omega.8`)

- **Target Device:** Google Pixel 10 (`frankel_beta`, Tensor G5, `DEV/DP21.261204.009`, `sdk=37`, `preview_sdk=3802`)
- **Latest Installed APK:** `v2.0.0-omega.8` (`versionCode=18`, `22 MB`, `SHA-256: 9d540db455c2dc18215c37616044af522bcf3793e634097c06ff411383abe851`)
- **Live-Verified Capabilities:**
  - **Self-contained in-process `llama.cpp` JNI CPU (`6t`):** `621 ms` cold load, `ttft=272 ms`, `812 ms` / `17 tok`, `771.3 MiB` PSS loaded (`ZERO` ADB, `ZERO` `llama-server`).
  - **Memory recovery (`Load → Unload`):** `131.9 MiB` → `769.1 MiB` → **`137.9 MiB` PSS** (**`631.2 MiB` / `99.0%` recovered!**).
  - **Gemini Nano (`AICore`, `nano-v4-full`, `32K` ctx):** `ttft=335 ms`, `total=405 ms` side-by-side in Chat.
  - **Strict Offline Web block:** `privacy_gate · 0ms · 0 tok · blocked (fail-closed)`.
  - **Live Web (`Open-Meteo` / `DuckDuckGo` / `Wikipedia` + `Web→Nano` synthesis):** `21.5°C` Bengaluru verified live.
  - **App-scoped GGUF v3 validation:** `290 tensors, 34 KV, est=559 MiB`.
  - **Interactive SQLite FTS5 Memory Manager**, **`RoleManager` Assistant Role check**, **`VoiceInteractionService`**, **`HorizonDreamEngine`**, **`onTrimMemory` auto-unload**, **16 Singularity Slash Commands**.
- **Blocked / Pending:**
  - **PowerVR DXT-48-1536 Vulkan:** `vk::Device::createComputePipeline: ErrorUnknown` (quarantined via `GGML_VK_VISIBLE_DEVICES=-1` + `:vkprobe`).
  - **Direct TPU GGUF:** Unsupported via public APIs.
  - **Human airplane-mode voice E2E:** Pending owner mic test.
