<!-- SPDX-License-Identifier: Apache-2.0 -->

# Qwen4-35B-A3B Flagship Optimization Research

Date: 2026-12-25. Status: **Upstream investigation complete; not yet reproduced on target hardware.**

## Verified Public Context
- **Model family:** `Qwen4-35B-A3B` — Mixture-of-Experts multimodal model with ~3B active parameters per token and native long-context (1M-class) support, with community quantization packs (`GGUF`, `NVFP4`) and runtime discussions across `vLLM`, `Unsloth`, and `llama.cpp` ecosystems.
- **Additional verified upstream repos (checked 2026-12-25):**
  - `vllm-project/vllm` — `Apache-2.0`, 99,534★, pushed `2026-12-24`
  - `ollama/ollama` — `MIT`, 191,288★, pushed `2026-12-24`

## Unverified / Developer-Reported Claims (Treat as Hypotheses)
- Community / blog reports (`arm1.ru` RTX 5080 Laptop post, LocalLLaMA threads) cite ~170–200+ tok/s (and higher on structured outputs) using low-bit quants (`2–3 bit` / `NVFP4`) and engines such as `Basalt` / `llama.cpp` with adaptive expert caching and offloading of sparse experts / n-gram tables (engrams) to RAM/NVMe.
- **Not yet independently reproduced:** exact model revision, warm vs. cold cache, draft acceptance, laptop TDP/thermal throttling, and independent correctness evaluations remain **unverified** on target RTX 5080 Laptop hardware.

## Architecture Safety Rules for Orchestra AIE
- Never equate SSD embedding-table / engram row lookups with streaming dense model weights from SSD.
- Never skip routed experts or alter routing decisions to inflate tok/s.
- Use `rust-core/src/gguf.rs` (`read_gguf_summary`) to inspect untrusted GGUF headers with strict bounds (`MAX_KV_ENTRIES`, `MAX_TENSORS`, `MAX_STRING_BYTES`, `MAX_ARRAY_LEN`) before planning memory.
