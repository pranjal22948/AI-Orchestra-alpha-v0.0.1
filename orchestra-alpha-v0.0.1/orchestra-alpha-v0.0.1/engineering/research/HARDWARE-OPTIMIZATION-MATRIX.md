# AI Orchestra — Hardware Optimization Matrix (3-Target Separation)

> **Policy:** Never extrapolate desktop RTX 5090 benchmarks to RTX 5090 Laptop (24GB GDDR7, thermal/TGP constrained). Separate **detected hardware** from **verified execution**. Maintain `>= 4 GiB` available RAM safety floor on the current development laptop.

## 1. Target 1 — Current Development Machine (`Intel Core i5-1235U`, `Iris Xe ADL GT2`, `15 GiB RAM`, CachyOS Linux)
- **Verified Hardware (Measured):** 10C/12T hybrid (2 P-cores + 8 E-cores), `Intel(R) Iris(R) Xe Graphics (ADL GT2)` (`Mesa`, Vulkan `1.4.363`), `15 GiB` RAM (`9.6–10 GiB` available), NVMe SSD, **no `/dev/accel` NPU**, **no NVIDIA GPU**.

| Subsystem | Recommended Optimization | Technology / Runtime | Status | Expected Benefit & Caveats |
|---|---|---|---|---|
| Local LLM | Quantized 0.5B–4B GGUF (`Q4_K_M`) with P-core affinity & `mmap` | `llama.cpp` (`b13712`+) / `Nemotron-Dory2.0-4B` | **Verified (`0.5B`)** | Keeps RSS `< 3.5 GiB`, preserves `4 GiB` floor; avoid 14B+ models |
| Intel iGPU | SYCL/Vulkan/OpenVINO offload for embeddings, NER, & small LLMs | `OpenVINO GenAI` (`Apache-2.0`) | **Planned (P1)** | Offloads `GLiNER`/embeddings/small LLM from CPU without heavy CUDA stack |
| Offline Voice | CPU ONNX `Moonshine` STT + `Kokoro-82M` TTS + `Silero VAD` | `sherpa-onnx` (`Apache-2.0`) | **Planned (P0)** | Real-time `< 100 ms` endpointing, `< 400 MiB` RAM, zero GPU needed |
| OS Isolation | Unprivileged user/mount/net namespaces | `Bubblewrap 0.13.1` + `Pydantic Monty` | **Verified (`bwrap`)** | `< 10 ms` sandbox startup; zero KVM requirement |
| CPU Scheduling | Pin inference threads to P-cores + `nice` background indexing | Linux `sched_setaffinity` / `cpuset` | **Planned (P1)** | Prevents E-core straggler latency in token generation |

---

## 2. Target 2 — Future Primary Workstation (`RTX 5090 Laptop GPU 24GB GDDR7`, `64GB DDR5`, NVMe SSD, Native Linux)
- **Thermal / Power Reality:** RTX 5090 Laptop (`GB203`/Blackwell mobile, 24GB GDDR7, ~150–175W TGP) has substantially lower memory bandwidth and sustained TDP than desktop RTX 5090 (32GB GDDR7, 575W). All desktop numbers must be treated as **upper-bound claims** until measured on laptop silicon.

| Subsystem | Recommended Optimization | Technology / Runtime | Status | Expected Benefit & Caveats |
|---|---|---|---|---|
| Primary MoE / Dense LLM | NVFP4 + hot/cold expert spilling (GPU VRAM + 64GB DDR5) | `Basalt` (`MIT`) + `Qwen4-35B-A3B` | **Adapter Wired / HW Gated** | Fits 30B–35B A3B MoE comfortably in 24GB GDDR7 + 64GB DDR5 |
| Low-Overhead Serving | Zero-Python Rust serving runtime + captured CUDA graphs | `NVIDIA/hyperflare-inference` (`Apache-2.0`) | **Audited (`73a95ac8`) / HW Gated** | Eliminates Python GIL/HTTP overhead for multi-agent coding loops |
| Speculative Decoding | Block-diffusion drafter (`DFlash`) or confidence-scheduled (`DSpark`) | `z-lab/dflash` (`MIT`) / `DSpark` | **Research / HW Gated** | Must benchmark independently against NVFP4; do not assume additive gains |
| KV-Cache Tiering | Prefix reuse (Radix/chunked KV) spilling cold turns to DDR5/NVMe | `LMCache` / `SGLang` (or Basalt native) | **P2 (Backend-Dependent)** | **Incompatible across engines:** `LMCache` requires vLLM/SGLang, not `Basalt` |
| Multi-Agent Concurrency | Single-model residency + 5 operating profiles (`Eco=1`..`Exp=16`) | `rust-core/src/basalt.rs` (`dc949b9`) | **Wired / HW Gated** | Prevents VRAM thrashing under 64-agent logical fan-out |
| Quad-Backend Scheduling | Route VAD/STT/NER/embeddings to Intel/AMD NPU or iGPU while dGPU runs LLM | `OpenVINO GenAI` + `NVML` + `quadBackend` | **Probed / HW Gated** | Keeps dGPU VRAM 100% free for primary reasoning/coding model |
| High-Risk Sandboxing | Optional KVM microVM tier alongside `bwrap` | `Firecracker` (`Apache-2.0`) | **P2 (Future)** | Hardware-virtualized isolation when `/dev/kvm` is available |

---

## 3. Target 3 — Mobile Target (`Google Pixel 10`, `Tensor G5`, `11.27 GiB RAM`, Android DEV DP21)
- **Verified Hardware (Measured):** Tensor G5 CPU (`65.94 tok/s` Qwen2.5 0.5B Q4 `6t`), `PowerVR DXT-48-1536` Vulkan 1.4 (`llama.cpp` compute pipeline `ErrorUnknown` quarantined), AICore `nano-v4-full` (`335 ms` TTFT, `32K` ctx), direct Tensor G5 TPU GGUF unsupported.

| Subsystem | Recommended Optimization | Technology / Runtime | Status | Expected Benefit & Caveats |
|---|---|---|---|---|
| System AI (TPU-managed) | Official ML Kit GenAI Prompt API (`nano-v4-full`) | `com.google.mlkit:genai-prompt:1.0.0` | **VERIFIED LIVE** | `335 ms` TTFT, zero app-managed weight memory, system-managed accelerator |
| Local Custom LLM (CPU) | Pinned `llama.cpp` `b13712` ARM64 JNI (`6t` optimal) | `liborchestra_llama_jni.so` (`MIT`) | **VERIFIED LIVE** | `621 ms` load, `272 ms` TTFT, `771 MiB` PSS; keep `GGML_VK_VISIBLE_DEVICES=-1` |
| GPU/NPU Fallback | Evaluate `LiteRT-LM` GPU/NPU delegate for Gemma/Qwen `.litertlm` | `google-ai-edge/LiteRT-LM` (`Apache-2.0`) | **P0 Next Test** | Bypasses `llama.cpp` PowerVR Vulkan pipeline failure via Google's official delegate |
| Offline Voice | `sherpa-onnx` ARM64 JNI + `Moonshine` + `Kokoro-82M` + `Silero VAD` | `k2-fsa/sherpa-onnx` (`Apache-2.0`) | **P0 Next Build** | Unblocks true airplane-mode JARVIS without Android cloud STT dependency |
| Battery & Thermal | `PowerManager` thermal status + `ActivityManager.MemoryInfo` residency eviction | `NanoFusionEngine` + `OpenJarvis` IPW telemetry | **Partial / P1** | Auto-unload custom LLM after idle TTL or `THERMAL_STATUS_MODERATE` |
| Distributed Offload | Direct encrypted P2P QUIC offload to Laptop / RTX 5090 | `n0-computer/iroh` (`Apache-2.0/MIT`) | **P0 (Stage H)** | Seamless LAN/WAN offload when `allowLaptop=true`, zero Tailscale requirement |

## 4. Known Hardware & Stack Incompatibilities
- **`Basalt` vs `LMCache` / `vLLM` / `SGLang`:** Separate inference servers; KV-cache pools cannot be shared across processes. Pick one active primary server per VRAM budget.
- **`llama.cpp` Vulkan on Pixel 10 PowerVR DXT-48-1536:** Confirmed `vk::Device::createComputePipeline: ErrorUnknown` (`OMEGA-BLK-VK`). Do not re-enable in main process; test only via `:vkprobe` or switch GPU workloads to `LiteRT-LM`.
- **Direct Tensor G5 TPU for GGUF:** No public Android API exists (`OMEGA-BLK-TPU`). Use AICore (`Gemini Nano`) and `LiteRT-LM` supported delegates instead.
- **`Bloodshot` MetalRT:** Apple Silicon Metal-only; incompatible with Linux/Vulkan targets.
