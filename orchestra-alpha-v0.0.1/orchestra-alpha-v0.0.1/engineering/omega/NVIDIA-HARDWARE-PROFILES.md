# Project Omega — Future NVIDIA Hardware Profiles (`HYPOTHETICAL_ESTIMATE`)

> **Honesty notice:** All entries below are **analytical model-fit estimates** — NOT measured benchmarks on this Intel Iris Xe host. Do not download CUDA toolchains or large models on the current laptop.

## Model-Fit Formula
```
total_ram_gb = weights_gb + kv_cache_gb + runtime_buffers_gb + os_reserve_gb
kv_cache_gb(ctx, layers, kv_heads, head_dim, bytes_per_elem=2) =
    2 * layers * kv_heads * head_dim * ctx * bytes_per_elem / 1e9
```
- **OS reserve:** `4.0 GiB` (Linux desktop) / `6.0 GiB` (Windows desktop) / `2.0 GiB` (headless unified)
- **Runtime compute buffers:** `1.2–2.5 GiB` (scales with batch size & context)

## Target Hardware Profiles (Planned Runtimes: `llama.cpp` CUDA, `TensorRT-LLM`, `vLLM`)
| Profile | VRAM | System RAM | Unified? | Recommended Dense Fit (Q4_K_M, 8K ctx) | Recommended MoE Fit (Q4_K_M, 8K ctx) |
|---|---:|---:|---:|---|---|
| **Current Laptop (Measured)** | Intel Iris Xe (shared) | `15.3 GiB` | Shared | `0.5B–3B` CPU (`6t` / Ollama) | Not recommended |
| **RTX 5080 Laptop (32 GB)** | `16 GB` | `32 GB` | No | `14B` full GPU (`~9.5 GB`), `27B–32B` hybrid CPU/GPU | `Qwen3-30B-A3B` (`~18.5 GB` hybrid) |
| **RTX 5080 Laptop (64 GB)** | `16 GB` | `64 GB` | No | `14B` full GPU, `32B` hybrid, `70B` Q4 offload (bandwidth-bound) | `Mixtral 8x7B` / `Qwen3-30B-A3B` expert-cached |
| **RTX 5080 Laptop (96 GB)** | `16 GB` | `96 GB` | No | `14B` full GPU, `70B` Q4/Q6 CPU/GPU hybrid | Large MoE (active experts GPU, inactive pinned RAM) |
| **RTX 5090 Laptop (64 GB)** | `24 GB` | `64 GB` | No | `27B–32B` full GPU (`~18–21 GB`) | `Qwen3-30B-A3B` mostly/full GPU |
| **DGX Spark (128 GB)** | `128 GB` | `128 GB` | **Yes** | `70B` Q4/Q8 unified, `120B+` Q4 | `Llama 4` / `DeepSeek` quantized MoE unified |
