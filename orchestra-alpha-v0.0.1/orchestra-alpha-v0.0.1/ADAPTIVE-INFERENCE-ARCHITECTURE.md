<!-- SPDX-License-Identifier: Apache-2.0 -->

# Orchestra 2.1 — Adaptive Inference Engine (AIE) Architecture

Status: **Research prototype** (`rust-core/src/aie.rs`, zero extra dependencies, disabled by default in Orchestra 2.0 Core Alpha).

## Research Hypothesis
Investigate whether intelligent heterogeneous inference (VRAM + pinned host RAM + selective MoE expert caching + KV-cache quantization) can let an **RTX 5080 Laptop GPU (16 GB VRAM, 32–96 GB RAM)** compete with or outperform **NVIDIA RTX Spark (64 GB unified memory)** on selected large-model workloads.

**This is a hypothesis, not an established claim.**

## Verified Upstream Landscape (Checked 2026-12-25)

| Repository | License | Stars | Last Push | Relevant Capabilities |
|---|---|---|---|---|
| `ggml-org/llama.cpp` | `MIT` | 140,544 | 2026-12-24 | MoE offload, KV quant, speculative decoding, prefix cache, native state save/load, CPU/Vulkan/SYCL/CUDA |
| `kvcache-ai/ktransformers` | `Apache-2.0` | 19,814 | 2026-12-22 | Heterogeneous CPU–GPU MoE expert execution (CUDA required) |
| `sgl-project/sglang` | `Apache-2.0` | 40,177 | 2026-12-24 | High-throughput serving, RadixAttention prefix caching |
| `NVIDIA/TensorRT-LLM` | `NOASSERTION` (Apache-2.0 + NVIDIA SLA for precompiled cubin/kernels) | 15,359 | 2026-12-24 | Blackwell NVFP4, CUDA-only fused kernels |
| `BFinn/5080-llm-configs` | `MIT` | 0 | 2026-09-22 | Measured **desktop** RTX 5080 (16 GB) + 64 GB DDR5 `llama.cpp` configs |

## Module Design (`rust-core/src/aie.rs`)
1. **Strict Memory Tier Separation (`MemoryTier`):**
   - `DedicatedVram`, `UnifiedMemory`, `SystemRam`, `SsdCache`, `RemoteGpu`.
   - `is_vram_equivalent()` is `true` **only** for `DedicatedVram`.
2. **Adaptive Memory Planner (`plan_memory()`):**
   - Computes exact budgets for weights (dense or MoE: shared + routed experts), KV cache (`f16`, `q8_0`, `q4_0`), runtime buffers, OS reserve, and per-agent reserve (`0.5 GiB`/agent).
   - Discrete GPU strategy: pin KV cache + runtime buffers + attention/shared layers in VRAM first, fill remaining VRAM with hot experts, spill remaining experts to RAM, warn loudly on SSD overflow.
   - Outputs theoretical bytes-moved-per-token decode ceiling (`measured: false, simulated: true`).
3. **MoE Expert Cache Simulator (`simulate_expert_cache()`):**
   - Compares `Static`, `Lru`, `Lfu`, `FrequencyPinned` (oracle ceiling), and `PredictivePrefetch` (1-step Markov predictor + LRU backing).
   - Guarantees `hits + misses == total_accesses` (`routing_preserved: true`) — never omits required experts or alters routing decisions.
4. **Backend Capability Registry (`backend_registry()`):**
   - Records verified upstream licenses and capabilities; `live_verified_on_host` is `false` for all entries until measured.

## Feature Maturity Matrix

| Capability | Status | Evidence |
|---|---|---|
| `MemoryTier` & strict VRAM separation | Unit-tested | `aie::tests::memory_tiers_never_equate_ram_or_ssd_to_dedicated_vram` |
| `plan_memory()` (discrete vs unified + dev host) | Unit-tested (simulated) | `aie::tests::memory_planner_separates_5080_discrete_vs_spark_unified` |
| KV-cache quantization sizing (`f16`/`q8_0`/`q4_0`) | Unit-tested | `aie::tests::kv_cache_quantization_reduces_memory_monotonically` |
| 5-policy MoE expert cache simulator | Unit-tested (synthetic trace) | `aie::tests::expert_cache_policies_preserve_routing_and_rank_skewed_trace` |
| Backend capability registry | Unit-tested (metadata verified) | `aie::tests::backend_registry_is_honest_about_live_verification` |
| Native `llama.cpp` KV/session serialization hook | Planned | Requires local/remote `llama-server` backend |
| Live RTX 5080 Laptop / Spark measurements | Blocked (no hardware) | Target hardware unavailable on current i5-1235U host |
