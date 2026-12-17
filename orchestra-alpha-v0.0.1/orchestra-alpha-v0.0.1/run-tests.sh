#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")"
python3 -m unittest discover -s tests -v
if [[ ${1:-} == --rust ]]; then python3 build_guard.py; cargo test --locked --manifest-path rust-core/Cargo.toml; fi
