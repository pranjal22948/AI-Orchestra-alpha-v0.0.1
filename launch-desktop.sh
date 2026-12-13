#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")"
root="$PWD"
if ! command -v cargo >/dev/null; then echo 'Install Rust and Cargo first; see DESKTOP.md.' >&2; exit 1; fi
cargo run --release --manifest-path desktop/Cargo.toml -- "$root"
