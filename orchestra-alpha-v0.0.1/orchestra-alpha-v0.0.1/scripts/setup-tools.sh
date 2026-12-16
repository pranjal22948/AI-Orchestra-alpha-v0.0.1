#!/usr/bin/env bash
set -euo pipefail
if command -v apt-get >/dev/null; then cmd=(apt-get install -y build-essential cmake git curl python3 pkg-config); elif command -v pacman >/dev/null; then cmd=(pacman -Syu --needed base-devel cmake git curl python pkgconf); elif command -v dnf >/dev/null; then cmd=(dnf install -y gcc gcc-c++ make cmake git curl python3 pkgconf-pkg-config); else echo 'Manual tool installation required'; exit 2; fi
printf '%q ' "${cmd[@]}"; echo
[[ ${1:-} == --yes ]] || exit 0
if [[ $EUID == 0 ]]; then "${cmd[@]}"; else sudo "${cmd[@]}"; fi
