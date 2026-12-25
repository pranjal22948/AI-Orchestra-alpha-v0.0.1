# Project Omega — Physical Pixel 10 JNI & PowerVR Vulkan Activation Results

- **Device:** Google Pixel 10 (`frankel_beta`, Tensor G5, `DEV/DP21.261204.009`, `sdk=37`, `preview_sdk=3802`, `Kernel 6.12.92-android16`)
- **PowerVR GPU:** `Imagination Technologies PowerVR D-Series DXT-48-1536`, Vulkan `1.4.0`

## 1. `v2.0.0-omega.3` First-Boot Native JNI + Vulkan Discovery (REAL HARDWARE)
- All 7 stripped `arm64-v8a` libraries (`17 MiB` total) loaded cleanly via `System.loadLibrary()` with **zero `UnsatisfiedLinkError`** and **zero `linker` errors**:
  - `libc++_shared.so` (`1.23 MiB`), `libggml-base.so` (`0.83 MiB`), `libggml-cpu.so` (`0.97 MiB`), `libggml.so` (`0.05 MiB`), `libggml-vulkan.so` (`8.79 MiB`), `libllama.so` (`4.63 MiB`), `liborchestra_llama_jni.so` (`0.04 MiB`).
- **In-Process Model Load Verified (`qwen2.5-0.5b-q4.gguf` from app-scoped storage, zero ADB, zero `llama-server`):**
  - `23:03:33.591 Loading model: /storage/emulated/0/Android/data/dev.aiorchestra.mobile/files/models/qwen2.5-0.5b-q4.gguf`
  - `23:03:34.612 Model loaded successfully` (**`1,021 ms`** in-process!)
- **Exact PowerVR DXT-48-1536 Vulkan Hardware Crash Caught & Root-Caused:**
  - Because `libggml-vulkan.so` was eagerly loaded, `ggml-backend-sched` auto-routed compute ops onto Vulkan even with `gpu_layers=0`.
  - PowerVR DXT-48-1536 threw:
    ```
    signal 6 (SIGABRT)
    Abort message: 'terminating due to uncaught exception of type vk::UnknownError: vk::Device::createComputePipeline: ErrorUnknown'
    ```
  - **Fix (`v2.0.0-omega.4`):** Disabled eager `libggml-vulkan.so` loading (honestly marked `UNSUPPORTED` with exact driver error & disabled GPU offload slider), enforced `AdaptiveCpuScheduler.selectThreads()` (auto **`6t`** on Tensor G5 instead of stale `8t`), and routed cleanly through verified in-process ARM64 CPU JNI (`libggml-cpu.so` `-march=armv8.2-a+dotprod+fp16+i8mm`).
## 2. `v2.0.0-omega.5` — LIVE SELF-CONTAINED IN-PROCESS JNI CPU (`6t`, ZERO ADB, ZERO `llama-server`)
- **APK:** `AI-Orchestra-Mobile-2.0.0-omega.5-release-r8.apk` (`22 MB`, `SHA-256: 3722a405ff0cb5c381dc8be18d9fb42cf913edb1e09b56b798a0ea912d4ba48c`)
- **Fix Applied:** `Os.setenv("GGML_VK_VISIBLE_DEVICES", "-1", true)` + `GGML_VK_DISABLE_COOPMAT=1` / `COOPMAT2=1` / `F16=1` before `System.loadLibrary()` satisfies `DT_NEEDED` while forcing **100% pure ARM64 CPU execution (`libggml-cpu.so` `-march=armv8.2-a+dotprod+fp16+i8mm`)**.
- **Verified Live Screenshot:** `p10-omega5-inprocess-jni-success.png` (BOTH `gemini_nano_aicore` AND `llamacpp_jni_cpu` verified side-by-side inside the same chat!)
  - **Cold Launch:** **`191 ms`** (`WaitTime: 193 ms`)
  - **In-Process Model Load (`qwen2.5-0.5b-q4.gguf`, `c=2048`, `threads=6`):** **`621 ms`** (`23:09:02.348 -> 23:09:02.969`)
  - **In-Process Generation (`Say hello from native JNI`):** **`Hello! How can I assist you with native code using JNI (Java Native Interface)?`**
  - **Latency:** **`ttft=272 ms`**, **`total=812 ms`**, **`17 tok`** (**zero crashes, zero `llama-server`, zero ADB**)
  - **In-Process Memory (with 0.5B model loaded):** **`771.3 MiB` PSS** (`789,839 KiB`), **`890.4 MiB` RSS** (`911,776 KiB`)
  - **Device State:** Battery **`52%`**, **`27.9°C`**, **`Thermal Status: 0`** (Nominal)
  - **Gemini Nano Side-by-Side:** `hi` → `Hi! How can I help you today?` (**`405 ms`**, **`ttft=335 ms`**)
- **Follow-up for Vulkan:** Test upstream `GGML_VK_DISABLE_COOPMAT=1` / `GGML_VK_DISABLE_F16=1` shader variants against PowerVR DXT-48-1536 driver updates in a dedicated opt-in debug probe.
