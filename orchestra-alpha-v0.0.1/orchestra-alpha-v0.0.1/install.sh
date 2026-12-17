#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
set -euo pipefail
cd -- "$(dirname -- "$0")"

profile=desktop
mode=source
yes=0
dry=0
uninstall=0
recover=0

while (($#)); do
  case "$1" in
    --profile) profile="$2"; shift ;;
    --mode) mode="$2"; shift ;;
    --yes) yes=1 ;;
    --dry-run) dry=1 ;;
    --uninstall) uninstall=1 ;;
    --recover) recover=1 ;;
    --ram-profile) [[ "$2" == 32gb || "$2" == auto ]] || exit 2; shift ;;
    *) echo "Unknown option $1"; exit 2 ;;
  esac
  shift
done

case "$profile" in headless|desktop|benchmark) ;; *) exit 2 ;; esac
case "$mode" in source|prebuilt) ;; *) exit 2 ;; esac

if ((uninstall)); then
  echo "Uninstalling AI Orchestra local build artifacts and desktop shortcuts (preserving models and user data)..."
  ((dry)) && { echo "[dry-run] Would remove rust-target/ desktop-run.log ~/.local/share/applications/ai-orchestra.desktop"; exit 0; }
  rm -rf rust-target desktop-run.log "${HOME}/.local/share/applications/ai-orchestra.desktop"
  echo "Uninstall complete."
  exit 0
fi

if ((recover)); then
  echo "Cleaning interrupted build locks and staging temp files..."
  ((dry)) && { echo "[dry-run] Would remove partial staging files"; exit 0; }
  rm -rf data/rust/.tmp* rust-target/.rustc_info.json
fi

distro="unknown"
if [[ -f /etc/os-release ]]; then
  distro=$(grep -E '^ID=' /etc/os-release | cut -d= -f2 | tr -d '"' || echo "unknown")
fi
is_wsl=0
grep -qi microsoft /proc/sys/kernel/osrelease 2>/dev/null && is_wsl=1

if command -v apt-get >/dev/null; then
  cmd=(sudo apt-get install -y python3 git curl bubblewrap)
  gui=(build-essential pkg-config libgl1-mesa-dev libxkbcommon-dev libwayland-dev libx11-dev libxi-dev libxcursor-dev libxrandr-dev)
elif command -v pacman >/dev/null; then
  cmd=(sudo pacman -Syu --needed --noconfirm python git curl bubblewrap)
  gui=(base-devel pkgconf mesa libxkbcommon wayland libx11 libxi libxcursor libxrandr)
elif command -v dnf >/dev/null; then
  cmd=(sudo dnf install -y python3 git curl bubblewrap)
  gui=(gcc gcc-c++ make pkgconf-pkg-config mesa-libGL-devel libxkbcommon-devel wayland-devel libX11-devel libXi-devel libXcursor-devel libXrandr-devel)
else
  echo "Unsupported automatic package manager (distro=${distro}); see INSTALLATION.md"
  exit 2
fi

if [[ "$profile" == headless ]]; then
  if command -v apt-get >/dev/null; then
    cmd+=(build-essential pkg-config)
  elif command -v pacman >/dev/null; then
    cmd+=(base-devel pkgconf)
  else
    cmd+=(gcc gcc-c++ make pkgconf-pkg-config)
  fi
else
  cmd+=("${gui[@]}")
fi

echo "Detected distro=${distro} wsl2=${is_wsl} profile=${profile} mode=${mode}"
printf '%q ' "${cmd[@]}"; echo
echo "Detected engines: llama-server=$(command -v llama-server || echo none) ollama=$(command -v ollama || echo none) basalt=$(command -v basalt || echo none)"
echo "Safety policy: large model weights are NEVER auto-downloaded without explicit resource checks and user authorization."
((dry)) && exit 0

((yes)) || { read -rp 'Install packages and configure application? [y/N] ' a; [[ "$a" == y ]] || exit 1; }
command -v python3 >/dev/null || { echo "Install Python 3.10+ first for storage checks"; exit 2; }
python3 build_guard.py --storage-only
if command -v apt-get >/dev/null; then sudo apt-get update; fi
"${cmd[@]}"

if [[ "$mode" == source ]]; then
  if [[ -f "$HOME/.cargo/env" ]]; then source "$HOME/.cargo/env"; fi
  if ! command -v rustup >/dev/null; then
    tmp=$(mktemp); trap 'rm -f "$tmp"' EXIT
    curl --proto "=https" --tlsv1.2 -fsSL https://sh.rustup.rs -o "$tmp"
    sh "$tmp" -y --profile minimal --default-toolchain none
    source "$HOME/.cargo/env"
  fi
  rustup toolchain install 1.89.0 --profile minimal --component rustfmt --component clippy
  if [[ "$profile" == headless ]]; then
    python3 build.py --bootstrap-locks --headless
    python3 adaptive.py --headless --apply
  else
    python3 build.py --bootstrap-locks
    python3 adaptive.py --apply
  fi
else
  echo "Prebuilt mode selected: extract verified orchestra-alpha-linux-x86_64.tar.gz binaries into rust-target/release/ and verify SHA256SUMS.txt."
fi

python3 -m unittest discover -s tests -v
echo 'Setup complete. Run python3 monitor.py; engines and models are separate.'
