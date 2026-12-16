#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")"
binary="${CARGO_TARGET_DIR:-rust-core/target}/release/orchestra-core"
if [[ ! -x "$binary" ]]; then
    python3 build_guard.py
    cargo build --release --locked --manifest-path rust-core/Cargo.toml
fi
exec "$binary" "$@"
