# RTX 5080 Hardware-Constrained Inference Mode

## Objective
Enable AI Orchestra to run on a physically larger cloud GPU (such as Google Colab A100 40GB) while enforcing the exact VRAM and RAM budgets of the target **Lenovo Legion Pro 7 (RTX 5080 Laptop GPU, 16 GiB VRAM, 32 GiB RAM)** configuration.

> **Important Scientific Disclaimer:** This mode constrains **memory admission and layer placement only**. Larger host GPUs (e.g. A100 SXM4 40GB HBM2e) have different compute and memory bandwidth than a mobile RTX 5080 Laptop GPU; constrained A100 benchmarks **never** constitute RTX 5080 performance equivalence claims.

## Target Resource Budgets
- **GPU Total VRAM:** `16,384 MiB` (16 GiB)
- **Usable VRAM Budget:** `14,336 MiB` (14 GiB)
- **GPU Safety Reserve:** `2,048 MiB` (2 GiB)
- **System RAM Total:** `32,768 MiB` (32 GiB)
- **OS / Application Reserve:** `6,144 MiB` (6 GiB)
- **Orchestration RAM Budget:** `26,624 MiB` (26 GiB)

## CLI Usage
```bash
# Plan hybrid MoE placement under A100->RTX5080 constraint (40 layers, 455 MiB/layer, 2650 MiB base, 1024 MiB KV)
orchestra-core constrain-plan a100-40g-constrained-to-rtx5080 moe 40 455 2650 1024

# Recalibrate if actual measured VRAM (15200 MiB) overshoots the 14336 MiB target budget
orchestra-core constrain-plan a100-40g-constrained-to-rtx5080 moe 40 455 2650 1024 15200
```

## Safety Guarantees
- Physical GPU VRAM and GPU temperature are always monitored **independently** of simulated target budgets.
- Generated `llama.cpp` flags (`-ngl` for dense, `-ngl 99 -ot "blk.(L..N).ffn_.*_exps.weight=CPU"` for MoE) never exceed either physical host capacity or the target RTX 5080 budget.
- Uniform layer sizes are explicitly flagged (`uniform_layer_assumption: true`) unless per-layer metadata is provided.
- Original model registry, all 16 specialist profiles, and the First Ideology (*agents are not models*) remain completely preserved.
