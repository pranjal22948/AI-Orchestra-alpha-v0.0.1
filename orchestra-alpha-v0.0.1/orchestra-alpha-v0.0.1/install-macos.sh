#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# AI Orchestra — Native macOS (Apple Silicon ARM64 / Intel) Installer & Preflight
set -euo pipefail

DRY_RUN=0
PREFIX="${HOME}/.local/share/ai-orchestra"
BIN_DIR="${HOME}/.local/bin"

for arg in "$@"; do
  case "$arg" in
    --dry-run) DRY_RUN=1 ;;
    --uninstall)
      echo "[ai-orchestra] Uninstalling from ${PREFIX} and ${BIN_DIR}..."
      rm -f "${BIN_DIR}/orchestra-core" "${BIN_DIR}/ai-orchestra-desktop"
      rm -rf "${PREFIX}"
      echo "[ai-orchestra] Uninstall complete (user models and data preserved)."
      exit 0
      ;;
  esac
done

ARCH="$(uname -m)"
OS="$(uname -s)"
if [[ "${OS}" != "Darwin" ]]; then
  echo "[ai-orchestra] ERROR: install-macos.sh is for macOS (detected ${OS})." >&2
  exit 1
fi

MEM_BYTES="$(sysctl -n hw.memsize 2>/dev/null || echo 0)"
MEM_GIB="$(( MEM_BYTES / 1024 / 1024 / 1024 ))"
echo "[ai-orchestra] Detected macOS (${ARCH}), Unified/Host Memory: ${MEM_GIB} GiB"
echo "[ai-orchestra] NOTE: Unsigned portable binary distribution (not Apple notarized)."
echo "[ai-orchestra] NOTE: No large model weights are downloaded without explicit user authorization."

if [[ "${DRY_RUN}" -eq 1 ]]; then
  echo "[ai-orchestra] DRY-RUN complete: would install into ${PREFIX} and link into ${BIN_DIR}."
  exit 0
fi

mkdir -p "${PREFIX}" "${BIN_DIR}"
if [[ -f "./rust-core/target/release/orchestra-core" ]]; then
  cp "./rust-core/target/release/orchestra-core" "${BIN_DIR}/orchestra-core"
  chmod +x "${BIN_DIR}/orchestra-core"
  echo "[ai-orchestra] Installed orchestra-core to ${BIN_DIR}/orchestra-core"
fi
if [[ -f "./desktop/target/release/ai-orchestra-desktop" ]]; then
  cp "./desktop/target/release/ai-orchestra-desktop" "${BIN_DIR}/ai-orchestra-desktop"
  chmod +x "${BIN_DIR}/ai-orchestra-desktop"
  echo "[ai-orchestra] Installed ai-orchestra-desktop to ${BIN_DIR}/ai-orchestra-desktop"
fi
