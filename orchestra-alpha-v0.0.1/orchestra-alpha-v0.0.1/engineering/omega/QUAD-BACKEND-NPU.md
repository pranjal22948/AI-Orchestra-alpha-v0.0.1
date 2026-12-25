# Project Omega — Intel NPU & Quad-Backend Intelligence

> **Honesty notice:** The current development laptop (`Intel i5-1235U`, Iris Xe, `15.3 GiB` RAM) has **NO Intel NPU** (`/dev/accel/accel0` absent) and **NO NVIDIA dGPU**. All Core Ultra 9 290HX Plus + RTX 5080 / RTX 5090 entries are **hypothetical planning profiles** (`provenance: 'hypothetical'`) with `null` live telemetry until compatible hardware is acquired. No large toolchains (OpenVINO, CUDA, TensorRT-LLM) were installed on this host.

## 1. Four Independently Configurable Backends
Implemented contract & scheduler: `desktop-next/src/lib/types/quadBackend.ts` (tested in `desktop-next/tests/quad_backend.test.ts`).

| Backend | Primary Role | Runtime Candidate | Fallback Priority |
|---|---|---|---|
| **Intel CPU** (`intel-cpu`) | Reflex, compilation, agent orchestration, tokenization, offloading, deterministic verification | Native CPU / `llama.cpp` | Terminal fallback (always available) |
| **Intel NPU** (`intel-npu`) | Embeddings, ASR, VAD, classification, OCR, lightweight compatible LLMs, low-power background intelligence | OpenVINO / `openvino.genai` | → `intel-igpu` → `intel-cpu` |
| **Intel iGPU** (`intel-igpu`) | Secondary inference, compatible vision workloads, lightweight AI models | OpenVINO (`GPU`) | → `nvidia-dgpu` → `intel-cpu` |
| **NVIDIA dGPU** (`nvidia-dgpu`) | Primary coding models, large LLMs, CUDA inference, complex reasoning, multimodal models | `cuda-tensorrt-llm` / `llama.cpp` CUDA | → `intel-igpu` → `intel-cpu` |

> **Partitioning constraint:** Orchestra schedules **simultaneous independent workloads** across all four units up to per-backend concurrency limits (`partitioningAllowed: false`). It does **not** assume arbitrary single-model partitioning across Intel NPU, Intel iGPU, and NVIDIA dGPU.

## 2. Arch Linux / CachyOS & Windows NPU Driver Notes
- **Linux kernel driver:** `intel_vpu` (mainline kernel) registers **`/dev/accel/accel0`** under DRM compute accel.
- **Arch / CachyOS user-space packages (do NOT install on current Iris Xe host):**
  - `sudo pacman -S intel-npu-driver intel-npu-compiler openvino openvino-intel-npu-plugin`
  - Permissions: user must belong to the `render` group (`sudo usermod -aG render $USER`) for non-root `/dev/accel/accel0` access.
  - Diagnostics: `journalctl -kg intel_vpu`, `ls -l /dev/accel/accel0`.
- **OpenVINO compiled model caching:** Set `ov::cache_dir` (default `~/.cache/ai-orchestra/openvino`) so heavy AOT NPU graph compilation is cached on disk and reused across launches.
- **Windows:** Requires Intel NPU Driver + OpenVINO Runtime / GenAI NuGet or wheel; same `CACHE_DIR` property applies.

## 3. Deferred Hardware Benchmark Matrix (`DEFERRED_PENDING_HARDWARE`)
| Benchmark | Current Status |
|---|---|
| CPU-only execution | Available on current host (`i5-1235U`) |
| NPU-only compatible workloads | Deferred (no NPU on host) |
| Intel GPU inference | Deferred (OpenVINO not installed) |
| NVIDIA GPU inference | Deferred (no RTX 5080/5090 on host) |
| Concurrent NPU + RTX workloads | Deferred (hardware required) |
| Concurrent CPU + NPU + iGPU + RTX | Deferred (hardware required) |
| Energy, latency, throughput, BW contention, thermals | Deferred (hardware required) |
