<!-- SPDX-License-Identifier: Apache-2.0 -->

# Hardware Comparison — Simulated Targets vs Dev Host

> **IMPORTANT:** Only the dev host (`intel-iris-xe-16g`) is physically present. All RTX 5080 Laptop and RTX Spark figures below are **nominal/simulated planning estimates** (`measured: false, simulated: true`).

| Target ID | Memory Architecture | Dedicated VRAM | System RAM | Est. VRAM BW | Est. RAM BW | Est. PCIe BW | CUDA / NVFP4 |
|---|---|---:|---:|---:|---:|---:|---|
| `intel-iris-xe-16g` *(actual dev host)* | Unified (i915 shared) | 0 GiB | 15.3 GiB | n/a | ~40 GB/s | n/a | **No / No** |
| `rtx-5080-laptop-32g` *(simulated)* | Discrete + DDR5 | 15.92 GiB | 32 GiB | ~896 GB/s | ~65 GB/s | ~25 GB/s | Yes / Yes |
| `rtx-5080-laptop-64g` *(simulated)* | Discrete + DDR5 | 15.92 GiB | 64 GiB | ~896 GB/s | ~65 GB/s | ~25 GB/s | Yes / Yes |
| `rtx-5080-laptop-96g` *(simulated)* | Discrete + DDR5 | 15.92 GiB | 96 GiB | ~896 GB/s | ~65 GB/s | ~25 GB/s | Yes / Yes |
| `rtx-spark-64g` *(simulated)* | Unified LPDDR5x | 0 (shared) | 64 GiB | n/a | ~273 GB/s | n/a | Yes / Yes |
| `rtx-spark-128g` *(simulated)* | Unified LPDDR5x | 0 (shared) | 128 GiB | n/a | ~273 GB/s | n/a | Yes / Yes |

## Analytical Trade-Off (Hypothesis to Test)
- **Dense models fitting inside 15.92 GiB VRAM** (8B–14B, quantized 27B): RTX 5080 Laptop GDDR7 (~896 GB/s) has a large bandwidth advantage over unified LPDDR5x (~273 GB/s), especially with speculative decoding.
- **Large dense models (>16 GiB) or low-locality MoEs**: Unified memory avoids the PCIe/DDR5 bottleneck entirely and should outperform 16 GB discrete + host RAM spill.
- **Sparse MoEs with skewed expert routing & effective VRAM caching**: Outcome depends directly on **measured expert cache hit rate** and PCIe/DDR5 transfer latency — to be tested under `INFERENCE-BENCHMARK-PROTOCOL.md`.
