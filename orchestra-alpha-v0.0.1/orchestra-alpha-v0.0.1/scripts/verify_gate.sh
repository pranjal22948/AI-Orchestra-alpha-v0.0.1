#!/usr/bin/env bash
set -euo pipefail
repo=$(realpath "$1"); here=$(dirname "$(realpath "$0")")
# Explicitly invoked by user; missing tools fail closed.
if find "$repo" -name '*.py' -print -quit | grep -q .; then
  for tool in ruff mypy pytest; do "$here/sandbox.sh" "$repo" "$tool" --version; done
  "$here/sandbox.sh" "$repo" ruff check --no-cache .
  "$here/sandbox.sh" "$repo" mypy --cache-dir /tmp/mypy .
  "$here/sandbox.sh" "$repo" pytest -p no:cacheprovider
else
  echo 'No Python files: configure a language-specific gate'; exit 2
fi
# Local rules only; no remote downloads in sandbox.
if [[ -f "$repo/.semgrep.yml" ]]; then "$here/sandbox.sh" "$repo" semgrep scan --config .semgrep.yml --error --metrics off; else echo 'Semgrep skipped: no local rules'; fi
