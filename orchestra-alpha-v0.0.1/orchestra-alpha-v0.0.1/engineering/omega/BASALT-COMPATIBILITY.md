# AI Orchestra V7 — RTX 5050 Blackwell Setup Runbook

## 1. Prerequisites (Do Not Assume Specs)

Before running any model on the RTX 5050 host, run the read-only preflight script on that machine:

```bash
chmod +x scripts/rtx5050_preflight.sh
./scripts/rtx5050_preflight.sh
```

Record the exact values reported by `nvidia-smi`:
- `memory.total` (MiB) — **never hardcode VRAM**; Orchestra requires the probed value.
- `compute_cap` (expected Blackwell `sm_120` / 12.0; confirm on actual hardware).
- `driver_version` and `nvcc --version`.

## 2. Default Conservative Runtime Profile (RTX 5050)

In `rust-core/src/basalt.rs`:
- **Default concurrency:** `1` active inference request (prevents VRAM thrashing and thermal throttling).
- **Default backend:** Ollama or `llama.cpp` CUDA (proven stable fallback).
- **Optional Basalt backend:** Only selected when `probed_vram_mib > 0` AND `model_mib + kv_cache_mib + 1024 MiB safety margin <= probed_vram_mib`.
- **Automatic fallback:** If VRAM headroom is insufficient, Orchestra returns `selected_backend: "ollama_or_llamacpp_fallback"` with an explicit reason rather than attempting an unsafe CUDA allocation.

## 3. Verifying Admission Locally

```bash
# Example: 8192 MiB probed VRAM, 16384 MiB RAM, 4800 MiB model + 1024 MiB KV cache
orchestra-core omega blackwell-admit "RTX 5050" 8192 16384 4800 1024

# Example: Unprobed VRAM (0) — refuses unsafe Basalt admission
orchestra-core omega blackwell-admit "RTX 5050" 0 16384 4800 1024
```

## 4. Physical Acceptance Status

- **Current status:** `DEFERRED / UNVERIFIED` — no RTX 5050 GPU is attached to the primary development laptop (`nvidia-smi` absent) and the separate RTX 5050 machine is not yet reachable over Tailscale.
