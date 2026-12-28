# AI Orchestra — Model & Inference Engine Research

> **Model Selection Policy:** Do not replace existing approved models (`Qwen2.5 0.5B Q4 GGUF`, `Gemini Nano v4-full`) or download large weights without explicit owner authorization.

## 1. Emerging Open-Weight Models Discovered (Hugging Face Live Discovery)

| Model | Target Hardware | Architecture / Size | Key Strength | Orchestra Fit |
|---|---|---|---|---|
| **`Qwen/Qwen4-35B-A3B`** | RTX 5090 Laptop (24GB GDDR7 + 64GB DDR5) | Multimodal MoE (`35B–57B` total / `3B` active) | Flagship reasoning/coding/vision quality at 3B-class decode cost (`583k+` HF dl; GGUF available) | **P1 — Primary future RTX 5090 candidate** |
| **`nvidia/Nemotron-Labs-Cascade-3-30B-A3B`** | RTX 5090 Laptop | Text MoE (`30B–32B` total / `3B` active) | High-efficiency reasoning MoE built for Blackwell FP4/FP8 | **P1 — Future RTX 5090 reasoning comparator** |
| **`nvidia/NVIDIA-Nemotron-Labs-Dory2.0-4B-GGUF`** | Current `i5-1235U` (15 GiB RAM) & Pixel 10 (12 GiB) | Dense `4B` GGUF | Strong local reasoning/tool calling within `< 3.2 GiB` RSS | **P1 — Future upgrade path from `0.5B`** (approval required) |
| **`TelegramMessenger/TinyASR`** | `i5-1235U` & Pixel 10 | Compact Edge ASR | #1 HF trending ultra-lightweight offline speech recognition | **P1 — Evaluate alongside `Moonshine` for JARVIS** |
| **`neuphonic/neutts-mini-1`** | `i5-1235U` & Pixel 10 | `37M` param TTS | Ultra-tiny mobile/edge TTS | **P1 — Evaluate alongside `Kokoro-82M`** |
| **`meta-models/Muse-Glimmer-1.5-30B`** | RTX 5090 Laptop | Multimodal `30B` (GGUF / GSQ-RCO quant) | Multimodal vision+text (original & community abliterated variants exist) | **P2 — Research comparator** (verify license card before use) |

## 2. Inference Engines & Speculative Acceleration Audit

| Engine / Technique | Commit / Ref | License | Primary Language | Strength & Role | Compatibility / Tradeoffs |
|---|---|---|---|---|---|
| **`ggml-org/llama.cpp`** | Pinned `b13712` (`0376b39f`) | MIT | C/C++/CUDA/Vulkan | Universal GGUF workhorse (Linux CPU, Android ARM64 JNI) | PowerVR Vulkan broken on Pixel 10 (`OMEGA-BLK-VK`); CPU verified `65.94 tok/s` |
| **`jesdga95/basalt`** | `cc03327b16` | MIT | C++/CUDA/Python | Blackwell-only MoE hot/cold VRAM↔DDR5 expert spilling + NVFP4 | **Blackwell-only**; already wired in `rust-core/src/basalt.rs` (`dc949b9`) |
| **`NVIDIA/hyperflare-inference`** | `73a95ac8c2` | Apache-2.0 | **Rust (`eos`)** + PyTorch/FlashInfer build | **NEW DISCOVERY:** Captured CUDA graphs served by a **zero-Python Rust runtime** (`eos/src/{ioring,completion,process}.rs`) for SM103/SM120/SM121 | Ideal for multi-agent coding loops on RTX 5090; competes directly with `Basalt` |
| **`google-ai-edge/LiteRT-LM`** | `fc17a81321` | Apache-2.0 | C++/Rust (`Cargo.toml`)/Kotlin | Official Google AI Edge LLM runtime with GPU/NPU delegates + constrained tool decoding | **P0 for Pixel 10** to bypass `llama.cpp` PowerVR Vulkan pipeline failure |
| **`z-lab/dflash`** | `1a3834c3bc` (`arXiv:2602.06036`) | MIT | Python/CUDA | ICML 2026 **Block Diffusion Speculative Decoding**: drafts full token block in 1 pass (`>6x` claimed lossless speedup) | Requires compatible target/drafter pair; benchmark independently vs NVFP4 |
| **`DSpark`** | `arXiv:2607.05147` | Academic | Paper | Confidence-scheduled semi-autoregressive speculative decoding (`60–85%` claimed speedup at high batch concurrency) | Solves speculative acceptance decay under multi-agent load |
| **`openvinotoolkit/openvino.genai`** | Verified `HEAD` | Apache-2.0 | C++/Python | Intel CPU + Iris Xe iGPU + Intel NPU inference | Fits current `i5-1235U` Iris Xe & future Intel Core Ultra NPU (`QUAD-BACKEND-NPU.md`) |
| **`kvcache-ai/ktransformers`** | Verified `HEAD` | Apache-2.0 | C++/CUDA/Python | CPU (AMX/AVX-512) + GPU hybrid MoE execution | Good fallback for non-Blackwell GPUs; heavier than `Basalt` |
| **`LMCache/LMCache`** | Verified `HEAD` | Apache-2.0 | Python/C++ | Multi-tier GPU/DDR5/NVMe KV-cache reuse | Requires `vLLM` or `SGLang` (incompatible with `Basalt`/`llama.cpp` KV pools) |
| **`MFlashKV`** | `arXiv:2612.09588` | Academic | Paper | Co-designed sparse attention + 2-layer lookahead HBM-SSD KV cache | Research reference for future ultra-long-context agent memory |
| **`huggingface/candle`** | Verified `HEAD` | Apache-2.0/MIT | Rust | Zero-Python pure Rust tensor runtime | Best for tiny in-process embeddings/rerankers/classifiers inside `rust-core` |

## 3. Architectural Recommendation
- **Do not run multiple heavy LLM servers simultaneously.** Maintain a single active primary LLM backend per VRAM budget via `adapters.rs` & `residency.rs`:
  - **Current `i5-1235U` Laptop:** `llama.cpp` (CPU) + optional `OpenVINO GenAI` (Iris Xe) for embeddings/NER.
  - **Future RTX 5090 Laptop:** Benchmark **`Basalt` vs `NVIDIA HyperFlare`** head-to-head on identical `Qwen4-35B-A3B` / coding tasks before committing primary default; keep `llama.cpp` as universal fallback.
  - **Pixel 10:** `Gemini Nano` (AICore TPU) + `llama.cpp` (ARM64 CPU) + evaluate `LiteRT-LM` (GPU/NPU delegate).
