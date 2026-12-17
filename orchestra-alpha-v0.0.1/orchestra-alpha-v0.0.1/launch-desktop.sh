#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")"
binary="${CARGO_TARGET_DIR:-desktop/target}/release/ai-orchestra-desktop"
if [[ ! -x "$binary" ]]; then
    python3 build_guard.py
    cargo build --release --locked --manifest-path desktop/Cargo.toml
fi
exec "$binary" "$PWD"
