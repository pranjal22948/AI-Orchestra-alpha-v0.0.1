<!-- SPDX-License-Identifier: Apache-2.0 -->

# Orchestra AIE — Dense Model Optimization Engine

Status: **Research prototype & simulator** (`rust-core/src/aie.rs`). Experimental optimizations remain disabled by default until measured on target hardware.

## Verified Upstream Sources (Checked 2026-12-25)
- `ggml-org/llama.cpp` (`MIT`) — GGUF mixed-precision / IQ quants, KV-cache quantization, Flash Attention, speculative decoding, prefix cache, native state save/load.
- `NVIDIA/TensorRT-LLM` (`NOASSERTION`: Apache-2.0 + NVIDIA SLA for precompiled cubin/kernels) — Blackwell `NVFP4`, speculative decoding, fused attention kernels (CUDA required).
- `NVIDIA/Model-Optimizer` (`Apache-2.0`, 5,862★, pushed `2026-12-24`) — quantization, pruning, distillation, speculative decoding export for TensorRT-LLM / vLLM.
- `BFinn/5080-llm-configs` (`MIT`) — primary-source **desktop** RTX 5080 (16 GB VRAM) measurement: `Qwen3.8-27B` (`UD-IQ3_S`, 12 GB) reached `1,756 tok/s` prefill / `95–96 tok/s` decode at 98K context with speculative decoding (**+127%** over `42 tok/s` without).
- **TurboQuant compatibility:** not verified in upstream `llama.cpp` / `TensorRT-LLM` APIs here; marked **unverified / planned** (do not invent unsupported backend flags).

## Implemented Prototypes (`rust-core/src/aie.rs`)
1. **`QuantFormat`** (`Bf16`, `Fp8`, `Q8_0`, `Q4KM`, `Iq3S`, `Nvfp4`):
   - Explicit `bytes_per_param()`, `requires_blackwell_nvfp4()`, and `requires_quality_eval()`.
2. **`dense_profile_for_quant()`**:
   - Models 14B, 27B, 32B, and 70B dense weight footprints consistently across `QuantFormat`.
3. **`plan_dense_layers()`**:
   - Contiguous VRAM-first placement (`vram_layers + ram_layers + ssd_layers == total_layers`).
   - Never skips required layers; never treats SSD as VRAM-equivalent; flags `async_prefetch_possible` only on discrete GPUs with spilled RAM layers.
4. **`estimate_speculative_speedup()`**:
   - Analytical expected tokens per verify step `E[tokens] = (1 - α^(K+1)) / (1 - α)`.
   - Explicitly penalizes offloaded MoE inference (negative result learned from `BFinn/5080-llm-configs`) and warns when draft overhead exceeds verify savings.

## Honest Hardware Matrix (Simulated — `measured: false`)

| Dense Model | Quant | Approx. Weight Size | RTX 5080 Laptop 16 GB + 64 GB RAM | RTX Spark 64 GB Unified | Dev Host (`i5-1235U` / 16 GB) |
|---|---|---:|---|---|---|
| 14B | `q4_k_m` | ~7.7 GiB | Full VRAM fit (high BW) | Unified fit | Tight / reduced context |
| 27B | `iq3_s` | ~11.1 GiB | Full VRAM fit (speculative candidate) | Unified fit | RAM spill / infeasible |
| 32B | `q4_k_m` | ~17.6 GiB | Partial RAM spill (~2+ GiB) | Unified fit | Infeasible in RAM |
| 70B | `q4_k_m` | ~38.5 GiB | VRAM + ~25+ GiB RAM spill | Unified fit (bandwidth-limited) | Infeasible in RAM |

*All figures above are analytical sizing estimates, not measured laptop benchmarks. Quality comparisons across different quantization formats require independent evaluation suites.*
