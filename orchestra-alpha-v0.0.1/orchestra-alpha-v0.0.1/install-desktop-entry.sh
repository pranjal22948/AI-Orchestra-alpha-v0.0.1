#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")"
root="$PWD"
# Desktop Exec quoting is not shell quoting. Reject special paths rather than misinterpret them.
case "$root" in *[!a-zA-Z0-9_./\ -]*) echo 'Move project to a simple path first.' >&2; exit 1;; esac
cargo build --release --manifest-path desktop/Cargo.toml
mkdir -p "$HOME/.local/share/applications"
printf '[Desktop Entry]\nType=Application\nName=AI Orchestra Alpha\nExec="%s/desktop/target/release/ai-orchestra-desktop" "%s"\nTerminal=false\nCategories=Development;System;\n' "$root" "$root" > "$HOME/.local/share/applications/ai-orchestra.desktop"
