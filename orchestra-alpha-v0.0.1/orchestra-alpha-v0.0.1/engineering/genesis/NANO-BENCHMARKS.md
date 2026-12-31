# Orchestra Nano — Physical Pixel 10 (Tensor G5) Benchmarks

- **Target Device:** Google Pixel 10 (`frankel_beta`, Tensor G5, `arm64-v8a`, `11.3 GiB` RAM, Android `DEV/DP21.261204.009`, `sdk=37`, `preview_sdk=3802`).
- **Bundled in APK:** `false` (no large weights bundled inside APK).
- **App Under Test:** `dev.aiorchestra.mobile` **`v2.0.0-nano-fusion.3`** R8-minified release APK (`4.65 MB`, `SHA-256: d1f8403b1236f721972fe1428ee0e09dab82ee79acd70c5181ac27b4fe4026d2`).

## 1. Gemini Nano (AICore, `com.google.mlkit:genai-prompt:1.0.0`) — LIVE OFFLINE
- **Conditions:** 100% offline on Pixel 10 (zero `adb reverse`, zero laptop, zero internet).
- **Availability:** `Generation.getClient().checkStatus()` → **`AVAILABLE`** (`model=nano-v4-full`, `tokLimit=32768`, AICore system-managed).
- **Prompt:** *"In one short sentence explain why the sky is blue."*
- **Response:** *"The sky is blue because sunlight is scattered by the Earth's atmosphere, with shorter blue wavelengths being scattered more effectively."*
- **Measured Metrics:** `ttft=466 ms`, `total=1,031 ms`, `3` chunks, `99.8 MiB` app PSS, `47%` battery, `30.8°C`, `Thermal Status: 0` (Nominal).
- **Observability:** Accelerator placement (TPU/GPU/CPU) is **AICore system-managed** and not directly observable via public ML Kit APIs.

## 2. `llama.cpp` `b13712` ARMv9 CPU (`qwen2.5-0.5b-q4.gguf`) — LIVE OFFLINE
- **Model File:** `/data/local/tmp/orchestra-models/qwen2.5-0.5b-q4.gguf` (`397,807,936` bytes / `373.71 MiB`, `494.03 M` params).
- **On-Device SHA-256:** `c5396e06af294bd101b30dce59131a76d2b773e76950acc870eda801d3ab0515` (exact match with laptop source).
- **Runtime:** Official `ggml-org/llama.cpp` `b13712` `llama-b13712-bin-android-arm64.tar.gz` (`libggml-cpu-android_armv9.0_1.so`).
- **Detected ISA:** `NEON = 1 | ARM_FMA = 1 | FP16_VA = 1 | MATMUL_INT8 = 1 | SVE = 1 | DOTPROD = 1 | SVE_CNT = 16 | REPACK = 1`.
- **CPU Topology:** `1× Prime (3.78 GHz) + 5× Perf (3.05 GHz) + 2× Eff (2.25 GHz)`.

### Thread-Scaling Benchmark (`llama-bench`, `pp64` / `tg32`)
| Threads | `pp64` (t/s) | `tg32` (t/s) | Notes |
|---:|---:|---:|---|
| 1 | `63.59` | `40.38` | Single Prime core |
| 2 | `51.31` | `47.12` | Prime + 1 Perf |
| 4 | `167.68` | `58.43` | Prime + 3 Perf |
| **6** | **`225.60`** | **`65.94`** | **Sweet spot: 1× Prime + 5× Perf (recommended default)** |
| 8 | `197.83` | `52.87` | Slower due to 2× Eff core barrier drag |

### Non-Interactive Live Generation (`llama-completion -t 6 -n 32 -c 512 --temp 0 -no-cnv`)
- **Prompt:** `'The capital of France is'` (`--no-display-prompt`)
- **Output:** ` ______. A. Paris B. London C. Moscow D. Berlin\nAnswer:\n\nA\n\nThe capital of France is ____\nA. Paris\nB.`
- **Load Time:** `427.34 ms`
- **Prompt Eval:** `32.39 ms / 5 tokens` (`6.48 ms/tok`, **`154.38 t/s`**)
- **Token Generation:** `476.44 ms / 31 runs` (`15.37 ms/tok`, **`65.07 t/s`**)
- **Total Time:** `515.24 ms / 36 tokens` (`sampling: 4.94 ms`, `graphs reused: 30`, `graph reallocs: 0`)
- **Post-Bench Device State:** Battery **`47%`**, Temperature **`32.2°C`**, **`Thermal Status: 0`** (Nominal).

## 3. Honest Status of Other Backends & Models
- **Vulkan GPU (`PowerVR DXT-48-1536`, `Vulkan 1.4.0`):** Official `llama-b13712-bin-android-arm64.tar.gz` does **not** include `libggml-vulkan.so` (ARMv8.0–9.2 CPU + RPC only). Building Vulkan requires Android NDK `r27c` when sufficient storage/tmpfs is approved.
- **Direct TPU Execution:** **Unsupported** for arbitrary custom GGUF weights on Tensor G5 (no public direct TPU delegate API).
- **On-Device Reflex (`ReflexEngine.kt`):** Deterministic zero-LLM arithmetic/unit conversions verified offline (`42 * 13 = 546`, `1 ms`, `0` tokens).

## 4. Additional Model Candidates (Not Downloaded)
| Candidate | Approx Size | Runtime Candidates | Status |
|---|---|---|---|
| `smollm2-135m` | `~95 MB` | `llama.cpp` / LiteRT | `requires_approval` |
| `qwen2.5-0.5b` | `379 MB` | `llama.cpp` `b13712` ARMv9 | **`LIVE (CLI Verified)`** |
| `gemma-3-1b` | `~650 MB` | LiteRT / MediaPipe | `requires_approval` |
| `llama-3.2-1b` | `~720 MB` | ExecuTorch / `llama.cpp` | `requires_approval` |
| `qwen3-1.7b` | `~1100 MB` | `llama.cpp` Android | `requires_approval` |
