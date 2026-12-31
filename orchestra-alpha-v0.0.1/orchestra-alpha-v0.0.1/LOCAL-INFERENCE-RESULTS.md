<!-- SPDX-License-Identifier: Apache-2.0 -->

# Local Inference Results & Inventory — Iteration 17

Date: 2026-12-25.

## Live Ollama Discovery (Loopback `http://127.0.0.1:11434`)
- **Service:** `active` (`ollama 0.34.2`, PID `740`, loopback-only).
- **Existing model inventory (`/api/tags`):**
  - Model: `qwen3.5:latest`
  - Size on disk: `6,594,474,711` bytes (`6.14 GiB`)
  - Format / Family: `gguf` / `qwen35`
  - Parameters / Quantization: `9.7B`, `Q4_K_M`
  - Context length (metadata): `262144`
  - Capabilities: `completion`, `vision`, `tools`, `thinking`
  - Digest: `6488c96fa5faab64bb65cbd30d4289e20e6130ef535a93ef9a49f42eda893ea7`

## Unattended Execution Decision (Deferred Safely)
- **No model inference was executed unattended** and **no model was downloaded**.
- **Reason (memory budget safety):** At check time, `MemAvailable` was `8,720,656 kB` (`8.32 GiB`). Loading `qwen3.5:latest` (`6.14 GiB` weights alone, before KV cache and runtime overhead) would leave `< 2.2 GiB` available RAM — below the `4.0 GiB` conservative floor and risking swap activity on `/dev/nvme0n1p2` (which has active Btrfs corruption events).
- **Recommended next action (owner approval required):** Pull a small `1B–3B` quantized model (e.g. `qwen2.5:1.5b` or `llama3.2:1b`, `~1–2 GiB`) for safe bounded CPU/Iris Xe local inference and genuine cloud-plus-local hybrid testing. See `OWNER-ACTIONS.md`.

## Intel Iris Xe Inference Options (Assessment Only)
- Hardware: Intel Alder Lake-UP3 GT2 (`0x8086:0x46a8`), driver `i915`, shared system memory only (`cuda_available: false`).
- Current safest baseline: **CPU inference** (12 logical threads, no graphics stack changes).
- Future optional experiments (require owner approval, not performed): Vulkan backend via `llama.cpp` / Ollama, or Intel oneAPI/SYCL backend. No Mesa, kernel, or firmware changes were made.
