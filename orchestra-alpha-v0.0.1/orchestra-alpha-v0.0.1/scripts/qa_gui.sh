#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Isolated Xvfb + xdotool + ImageMagick visual QA runner for AI Orchestra desktop.
# Never touches the active Hyprland/Wayland session or real HOME/XDG directories.
# Requires: Xvfb, xdotool, import (ImageMagick), and built desktop/core binaries.
set -euo pipefail

BIN_DESKTOP="${1:-/tmp/orchestra-target/debug/ai-orchestra-desktop}"
BIN_CORE="${2:-/tmp/orchestra-target/debug/orchestra-core}"
OUT_DIR="${3:-/tmp/orchestra-gui-shots}"
DISP=":99"

for cmd in Xvfb xdotool import; do
  command -v "$cmd" >/dev/null 2>&1 || { echo "MISSING_TOOL: $cmd"; exit 2; }
done
test -x "$BIN_DESKTOP" || { echo "MISSING_DESKTOP_BIN: $BIN_DESKTOP"; exit 2; }
test -x "$BIN_CORE" || { echo "MISSING_CORE_BIN: $BIN_CORE"; exit 2; }

TEST_HOME="$(mktemp -d /tmp/orchestra-gui-home-XXXXXX)"
mkdir -p "$OUT_DIR" "$TEST_HOME/.local/share" "$TEST_HOME/.config" "$TEST_HOME/.cache" "$TEST_HOME/.local/state"

cleanup() {
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; fi
  if [[ -n "${XVFB_PID:-}" ]]; then kill "$XVFB_PID" 2>/dev/null || true; fi
  rm -rf "$TEST_HOME"
}
trap cleanup EXIT

Xvfb "$DISP" -screen 0 1366x768x24 -nolisten tcp >/dev/null 2>&1 &
XVFB_PID=$!
sleep 0.8

env HOME="$TEST_HOME" \
    XDG_DATA_HOME="$TEST_HOME/.local/share" \
    XDG_CONFIG_HOME="$TEST_HOME/.config" \
    XDG_CACHE_HOME="$TEST_HOME/.cache" \
    XDG_STATE_HOME="$TEST_HOME/.local/state" \
    DISPLAY="$DISP" \
    LIBGL_ALWAYS_SOFTWARE=1 \
    ORCHESTRA_CORE_BIN="$BIN_CORE" \
    "$BIN_DESKTOP" >/tmp/orchestra-gui.log 2>&1 &
APP_PID=$!
sleep 2.0

import -display "$DISP" -window root "$OUT_DIR/01-initial-1366x768.png"
DISPLAY="$DISP" xdotool key ctrl+k
sleep 0.5
import -display "$DISP" -window root "$OUT_DIR/02-command-palette.png"
DISPLAY="$DISP" xdotool key Escape
sleep 0.3
echo "GUI_QA_DONE: screenshots written to $OUT_DIR"
ls -lh "$OUT_DIR"
