#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")"
profile=benchmark; dry=0; assume=0
while (($#)); do case "$1" in --profile) profile="$2"; shift;; --dry-run) dry=1;; --yes) assume=1;; *) echo "Unknown option: $1"; exit 2;; esac; shift; done
case "$profile" in gui|benchmark|standard|developer|full|portable) ;; *) echo 'Unsupported profile; engines are manual'; exit 2;; esac
. /etc/os-release
 echo "Distribution: $ID; profile: $profile"
if grep -qi microsoft /proc/sys/kernel/osrelease; then echo 'WSL detected: verify Windows backing drive has at least 15 GiB free.'; fi
case "$ID" in bazzite|silverblue|kinoite|steamos|nixos|alpine) echo "See PLATFORM-SUPPORT.md for dedicated environment requirements"; exit 2;; esac
case " $ID ${ID_LIKE:-} " in
 *debian*|*ubuntu*) cmd=(sudo apt-get install -y python3 git curl build-essential pkg-config libssl-dev libx11-dev libxi-dev libxcursor-dev libxrandr-dev libxkbcommon-dev libwayland-dev libgl1-mesa-dev libegl-dev bubblewrap);;
 *arch*|*cachyos*|*manjaro*) cmd=(sudo pacman -S --needed base-devel python git curl pkgconf openssl libx11 libxi libxcursor libxrandr libxkbcommon wayland mesa bubblewrap);;
 *fedora*|*rhel*) cmd=(sudo dnf install python3 git curl gcc gcc-c++ pkgconf-pkg-config openssl-devel libX11-devel libXi-devel libXcursor-devel libXrandr-devel libxkbcommon-devel wayland-devel mesa-libGL-devel bubblewrap);;
 *suse*) cmd=(sudo zypper install python3 git curl gcc gcc-c++ pkg-config libopenssl-devel libX11-devel libXi-devel libXcursor-devel libXrandr-devel libxkbcommon-devel wayland-devel Mesa-libGL-devel bubblewrap);;
 *void*) cmd=(sudo xbps-install -S python3 git curl base-devel pkg-config openssl-devel libX11-devel libXi-devel libXcursor-devel libXrandr-devel libxkbcommon-devel wayland-devel MesaLib-devel bubblewrap);;
 *gentoo*) cmd=(sudo emerge --ask dev-lang/python dev-vcs/git net-misc/curl dev-util/pkgconf dev-libs/openssl x11-libs/libX11 x11-libs/libXi x11-libs/libXcursor x11-libs/libXrandr x11-libs/libxkbcommon dev-libs/wayland media-libs/mesa sys-apps/bubblewrap);;
 *) echo 'Unsupported automatic package manager; see PLATFORM-SUPPORT.md'; exit 2;; esac
printf '%q ' "${cmd[@]}"; echo
if ((dry)); then exit; fi
if ((!assume)); then read -rp 'Install dependencies and build GUI? [y/N] ' yes; [[ $yes == [yY] ]] || exit 1; fi
if grep -qi microsoft /proc/sys/kernel/osrelease; then command -v python3 >/dev/null || { echo "Install Python first to check host disk space"; exit 2; }; python3 setup_plan.py --check-space; fi
[[ $(df -Pk . | awk 'END{print $4}') -ge 15728640 ]] || { echo 'Need 15 GiB free'; exit 2; }
if [[ ${cmd[1]} == apt-get ]]; then sudo apt-get update; fi
if [[ ${cmd[1]} == pacman ]]; then cmd=(sudo pacman -Syu --needed "${cmd[@]:4}"); fi
"${cmd[@]}"
if ! command -v cargo >/dev/null; then t=$(mktemp); curl -fsSL https://sh.rustup.rs -o "$t"; sh "$t" -y --profile minimal; rm -f "$t"; source "$HOME/.cargo/env"; fi
if [[ $profile == full ]]; then echo "Full profile: external engines and model weights still require manual setup"; fi
python3 -m unittest discover -s tests -v
cargo build --release --manifest-path desktop/Cargo.toml
bash install-desktop-entry.sh
 echo 'Installed. Run bash launch-desktop.sh. Benchmarks are opt-in.'
