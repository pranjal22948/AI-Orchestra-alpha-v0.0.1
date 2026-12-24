#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Isolated Xvfb QA test runner for the packaged AI Orchestra AppDir or AppImage.
# Verifies bundled core discovery, Compute 42 * 13 -> 546 persistence, and Automation run.
set -euo pipefail

APP_ENTRY="${1:-/tmp/orchestra-appimage/AI-Orchestra.AppDir/AppRun}"
OUT_DIR="${2:-/tmp/orchestra-appimage-qa}"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"

test -x "$APP_ENTRY" || { echo "MISSING_APP_ENTRY: $APP_ENTRY"; exit 2; }
if [[ -f "$APP_ENTRY" && "$APP_ENTRY" == *.AppImage ]]; then
  echo "==> Testing AppImage extraction fallback (--appimage-extract)"
  EXT_DIR="$(mktemp -d /tmp/orchestra-appimage-ext-XXXXXX)"
  trap 'rm -rf "$EXT_DIR"' EXIT
  (cd "$EXT_DIR" && "$APP_ENTRY" --appimage-extract >/dev/null)
  RUN_DESKTOP="$EXT_DIR/squashfs-root/usr/bin/ai-orchestra-desktop"
  RUN_CORE="$EXT_DIR/squashfs-root/usr/bin/orchestra-core"
else
  APPDIR="$(cd "$(dirname "$APP_ENTRY")" && pwd)"
  RUN_DESKTOP="$APPDIR/usr/bin/ai-orchestra-desktop"
  RUN_CORE="$APPDIR/usr/bin/orchestra-core"
fi

test -x "$RUN_DESKTOP" || { echo "MISSING_BUNDLED_DESKTOP: $RUN_DESKTOP"; exit 2; }
test -x "$RUN_CORE" || { echo "MISSING_BUNDLED_CORE: $RUN_CORE"; exit 2; }

echo "==> Running functional E2E GUI QA against bundled release binaries"
"$SCRIPT_DIR/qa_gui_functional.sh" "$RUN_DESKTOP" "$RUN_CORE" "$OUT_DIR/functional"
echo "==> Running multi-resolution (1366x768 & 1920x1080) Xvfb navigation QA"
"$SCRIPT_DIR/qa_gui.sh" "$RUN_DESKTOP" "$RUN_CORE" "$OUT_DIR/nav"
echo "APPIMAGE_QA_PASS: $APP_ENTRY"
