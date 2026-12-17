#!/usr/bin/env bash
set -eu
if command -v nvidia-smi >/dev/null; then nvidia-smi; elif [[ -x /usr/lib/wsl/lib/nvidia-smi ]]; then /usr/lib/wsl/lib/nvidia-smi; elif command -v nvidia-smi.exe >/dev/null; then nvidia-smi.exe; else echo 'NVIDIA telemetry unavailable; CPU-only is optional.'; fi
if command -v lspci >/dev/null; then lspci | grep -Ei 'VGA|3D|Display' || true; fi
