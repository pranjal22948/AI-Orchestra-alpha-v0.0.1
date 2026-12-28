# Project Omega — Verified Test & Benchmark Results (Post-Master Source Acquisition)

- **Rust Core (`orchestra-2.0-stabilization`):** **`251/251` PASS** (`220` unit + `6` concurrency/GGUF + `5` challenger security + `20` CLI 2.0 including live `shield_exec_sandbox_enforces_bwrap_os_isolation`, `0` warnings, `0` new deps).
- **Acquired Component Compatibility (`sqlite-vec` `04d28bd217`):** **PASS** — `gcc -O2 -shared` produced `188,088` B `vec0.so`; live `1,000 × 384-d` insert in `31.16 ms`, top-5 KNN in `0.988 ms`.
- **Tauri Native / Desktop:** `26/26` Tauri native + `187/187` Vitest (preserved baseline).
- **Android:** `62/62` JVM + host C++ + `lintRelease --offline` 0 errors + `22.4 MB` APK (`7/7` `.so` SHA-256 verified).

---

# Project Omega — Physical Hardware Verification Results (`v2.0.0-omega.5`)

- **Device:** Google Pixel 10 (`frankel_beta`, Tensor G5, `DEV/DP21.261204.009`, `sdk=37`, `preview_sdk=3802`)
- **Latest Verified APK:** `AI-Orchestra-Mobile-2.0.0-omega.5-release-r8.apk` (`22 MB`, `SHA-256: 3722a405ff0cb5c381dc8be18d9fb42cf913edb1e09b56b798a0ea912d4ba48c`)
- **Cold Launch:** **`191 ms`** (`WaitTime: 193 ms`)
- **Self-Contained In-Process Qwen2.5 0.5B (`llamacpp_jni_cpu`, `threads=6`, ZERO ADB, ZERO `llama-server`):**
  - Load: **`621 ms`** (`23:09:02.348 -> 23:09:02.969`)
  - Generation: `Say hello from native JNI` → `Hello! How can I assist you with native code using JNI (Java Native Interface)?` (**`ttft=272 ms`**, **`total=812 ms`**, **`17 tok`**)
  - PSS / RSS: **`771.3 MiB` PSS / `890.4 MiB` RSS**
  - Battery / Temp / Thermal: **`52%`**, **`27.9°C`**, **`Thermal Status: 0`** (Nominal)
- **Gemini Nano Side-by-Side (`gemini_nano_aicore`):** `hi` → `Hi! How can I help you today?` (**`405 ms`**, **`ttft=335 ms`**)
- **PowerVR DXT-48-1536 Vulkan Root Cause:** `vk::UnknownError: vk::Device::createComputePipeline: ErrorUnknown` (caught in `omega.3`, isolated cleanly via `GGML_VK_VISIBLE_DEVICES=-1` in `omega.5`).
- **Strict Offline Web Block:** `privacy_gate · 0ms · 0 tok · blocked (fail-closed)` (`p10-omega1-strict-offline-blocked.png`).
- **Live Open-Meteo Web Weather:** `Bengaluru, India — 21.5°C · 66% · 10.5 km/h` (`p10-jarvis3-web-real.png`).
