#!/usr/bin/env bash
set -euo pipefail
: "${MODEL:?Set MODEL to absolute GGUF path}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
read -r SLOTS CONTEXT < <(python3 -c 'import json,sys; c=json.load(open(sys.argv[1])); print(c["slots"],c["context_pool"])' "$ROOT/config/settings.json")
exec "${LLAMA_SERVER:-llama-server}" -m "$MODEL" --alias local-main --host 127.0.0.1 --port "${PORT:-8080}" -ngl "${GPU_LAYERS:-99}" -c "$CONTEXT" --parallel "$SLOTS" -fa on -ctk q8_0 -ctv q8_0
