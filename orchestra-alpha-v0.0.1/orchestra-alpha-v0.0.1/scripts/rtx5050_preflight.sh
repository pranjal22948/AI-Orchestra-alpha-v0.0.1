#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# AI Orchestra Omega Infinity (V7) — RTX 5050 Blackwell Preflight Diagnostic
# Run on the dedicated NVIDIA RTX 5050 host BEFORE enabling Basalt or remote inference.
# Read-only diagnostic: makes zero system modifications.
set -uo pipefail

echo "=== AI Orchestra V7 — RTX 5050 Blackwell Preflight ==="
echo "Timestamp (UTC): $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "Hostname:        $(hostname)"
echo "Kernel:          $(uname -srmo)"
echo

echo "--- 1. NVIDIA Driver & GPU Inventory ---"
if command -v nvidia-smi >/dev/null 2>&1; then
  nvidia-smi --query-gpu=name,driver_version,memory.total,memory.free,memory.used,compute_cap,temperature.gpu,power.draw --format=csv
else
  echo "UNAVAILABLE: nvidia-smi not found (no NVIDIA driver or GPU visible on this host)."
fi
echo

echo "--- 2. CUDA Toolkit / NVCC ---"
if command -v nvcc >/dev/null 2>&1; then
  nvcc --version
else
  echo "UNAVAILABLE: nvcc not found (CUDA Toolkit required only if compiling Basalt from source)."
fi
echo

echo "--- 3. Host System RAM & Disk ---"
free -h
df -h / "$HOME"
echo

echo "--- 4. Local Ollama Runtime & Loaded Models ---"
if command -v ollama >/dev/null 2>&1; then
  ollama --version
  echo "[ollama list]"
  ollama list || true
  echo "[ollama ps]"
  ollama ps || true
else
  echo "UNAVAILABLE: ollama CLI not found."
fi
echo

echo "--- 5. Tailscale Mesh Status (Read-Only) ---"
if command -v tailscale >/dev/null 2>&1; then
  tailscale status --peers=false 2>&1 || true
else
  echo "UNAVAILABLE: tailscale CLI not found."
fi
echo

echo "--- 6. Recommended Orchestra V7 Admission Check ---"
echo "After inspecting probed VRAM (MiB) and RAM (MiB) above, run:"
echo "  orchestra-core omega blackwell-admit \"RTX 5050\" <PROBED_VRAM_MIB> <PROBED_RAM_MIB> <MODEL_MIB> <KV_CACHE_MIB>"
echo "=== Preflight Complete ==="
