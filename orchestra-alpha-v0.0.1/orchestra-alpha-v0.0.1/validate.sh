#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")"
python3 -m unittest discover -s tests -v
python3 -m compileall -q .
while IFS= read -r -d '' f; do bash -n "$f"; done < <(find . -name '*.sh' -print0)
if command -v cargo >/dev/null; then cargo check --manifest-path desktop/Cargo.toml; else echo 'SKIP: Cargo unavailable'; fi
