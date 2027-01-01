# Soup CLI (`MakazhanAlpamys/Soup` v0.78.0) — Layer-Streaming & LoRA Feasibility Report

## 1. Verified Provenance & License
- **Repository:** `https://github.com/MakazhanAlpamys/Soup`
- **Commit:** `6f3a9ead18ecfea58e8436acfefe0df604c6c415` (`v0.78.0`)
- **License:** **Apache-2.0** (`Copyright 2026 Makazhan Alpamys and the Soup contributors`) — fully compatible with Orchestra.
- **Core Layer-Streaming Files Audited:** `src/soup_cli/trainer/stream_setup.py` (2,933 lines), `src/soup_cli/utils/layer_stream.py`, `layer_stream_runtime.py`, `stream_residency.py`, `stream_ram_cache.py`, `benchmarks/gate-h100-validation.md`.

## 2. How Layer Streaming Works & The `v0.73.0` Correctness Repair
- **Mechanism:** Base model weights remain frozen in host RAM (or disk tier) in NF4/bf16; each decoder layer is streamed over PCIe to GPU VRAM immediately before its forward/backward matmul, bounding peak VRAM to ~1 decoder layer + trainable LoRA adapters + activations + optimizer states.
- **The `v0.73.0` Silent Correctness Defect (Root Cause Confirmed in `gate-h100-validation.md`):**
  - `bitsandbytes.MatMul4Bit` stashes packed weights and `quant_state` on `ctx` as plain attributes rather than via `save_for_backward`. Under gradient checkpointing, the forward reference aliased the reusable streaming buffer and was read during backward *after* the buffer slot had been refilled for NF4 layers exceeding `163.8–171.5 MiB`.
  - **Repair Status:** **FIXED in STEP 14 (`v0.73.0`)** via forward de-aliasing. Re-gated on real **32B (`256/256` exact gradients, `+2.9%` VRAM, `-4.8%` throughput)** and real **72B (`320/320` exact gradients)**.
  - **Validity of Pre-`v0.73.0` Low-VRAM Benchmarks:** Pre-`v0.73.0` NF4 benchmarks on small layers (`< 163 MiB`, e.g., 8B models on 4 GB RTX 3050) were below the aliasing threshold, while larger NF4 layers (`32B/72B`) required the `v0.73.0` fix. Additionally, Soup's own 2026-11-07 re-measurement (`gate-h100-deepspeed-compare.md`) corrected earlier DeepSpeed claims: against properly configured HF + PEFT + DeepSpeed ZeRO-3 CPU offload (`39.79 tok/s`, `5.0 GB` peak), layer streaming is **`1.56x–1.69x`** faster (not `2.93x`), while resident ZeRO-2 / resident QLoRA is **`2.4x–7x` faster** whenever the model fits in VRAM.

## 3. Comparison vs. Unsloth, Hugging Face PEFT & Conventional QLoRA
| Method | Best VRAM Regime | Speed when Model Fits in VRAM | Speed when Model Exceeds VRAM | Multi-Adapter & GGUF Export |
| :--- | :--- | :--- | :--- | :--- |
| **Unsloth / Resident QLoRA (PEFT)** | `1.5B / 3B / 7B` on `8 GB+` GPU (RTX 5050 / 5090) | **Fastest (`2.4x–7x` faster than streaming)** | OOM | Standard PEFT safetensors + GGUF merge |
| **HF PEFT + DeepSpeed ZeRO-3 Offload** | Multi-GPU / large RAM | Slower (`cpu_adam` overhead) | `39.79 tok/s` (H100 ref) | Standard PEFT |
| **Soup CLI v0.78.0 (Layer Streaming)** | `14B–32B+` on `4–8 GB` VRAM GPUs (requires sufficient host RAM for frozen base) | Not needed when resident fits | **`1.56x–1.69x` faster than ZeRO-3 offload**, `320/320` exact gradients | Built-in `soup export` (PEFT LoRA + GGUF) |

## 4. Strategic Recommendation for Orchestra (`EXPERIMENTAL` — Optional Offline Sidecar)
1. **Do NOT embed Soup/PyTorch/CUDA into Orchestra's Rust Core or AppImage** (keeps AppImage at ~19 MiB and respects the Rust/SQLite freeze).
2. **Use Resident QLoRA (Unsloth/PEFT) first** when fine-tuning Orchestra's small specialist adapters (`qwen2.5-coder:1.5b` OPIC compiler, `3b` Strategic planner) on the reserved RTX 5050 (`8 GB` VRAM) because `1.5B` and `3B` fit completely resident in VRAM.
3. **Use Soup CLI (`v0.78.0`, Apache-2.0) as an optional offline CLI sidecar** if/when training `14B–32B` teacher models on `8 GB` VRAM, or to leverage Soup's clean declarative YAML SFT/DPO/GRPO + GGUF export workflow — feeding ONLY **Level 6 independently verified Orchestra experiences** as training data!
