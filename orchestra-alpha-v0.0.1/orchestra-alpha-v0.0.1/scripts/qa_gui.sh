#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Isolated Xvfb + xauth + xdotool + ImageMagick visual QA runner for AI Orchestra desktop.
# Never touches the active Hyprland/Wayland session or real HOME/XDG directories.
# Supports either system-installed tools or temporary extraction under /tmp/xvfb-root.
set -euo pipefail

BIN_DESKTOP="${1:-/tmp/orchestra-target/debug/ai-orchestra-desktop}"
BIN_CORE="${2:-/tmp/orchestra-target/debug/orchestra-core}"
OUT_DIR="${3:-/tmp/orchestra-gui-shots}"
DISP="${ORCHESTRA_QA_DISPLAY:-:97}"

if [[ -d /tmp/xvfb-root/usr/bin ]]; then
  export PATH="/tmp/xvfb-root/usr/bin:$PATH"
fi
if [[ -d /tmp/xvfb-root/usr/lib ]]; then
  export LD_LIBRARY_PATH="/tmp/xvfb-root/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
fi

for cmd in Xvfb xauth xdotool import; do
  command -v "$cmd" >/dev/null 2>&1 || { echo "MISSING_TOOL: $cmd"; exit 2; }
done
test -x "$BIN_DESKTOP" || { echo "MISSING_DESKTOP_BIN: $BIN_DESKTOP"; exit 2; }
test -x "$BIN_CORE" || { echo "MISSING_CORE_BIN: $BIN_CORE"; exit 2; }

mkdir -p "$OUT_DIR"

capture_session() {
  local RES="$1"
  local W="${RES%x*}"
  local H="${RES#*x}"
  local TEST_HOME
  TEST_HOME="$(mktemp -d /tmp/orchestra-gui-home-XXXXXX)"
  mkdir -p "$TEST_HOME/.local/share" "$TEST_HOME/.config" "$TEST_HOME/.cache" "$TEST_HOME/.local/state"
  local XAUTH="$TEST_HOME/.Xauthority"
  touch "$XAUTH" && chmod 600 "$XAUTH"
  xauth -f "$XAUTH" add "$DISP" . "$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')"

  Xvfb "$DISP" -screen 0 "${W}x${H}x24" -nolisten tcp -auth "$XAUTH" >"$OUT_DIR/xvfb-${RES}.log" 2>&1 &
  local XVFB_PID=$!
  sleep 0.5

  local T0
  T0=$(date +%s%3N)
  (
    cd "$TEST_HOME"
    exec env -u WAYLAND_DISPLAY -u HYPRLAND_INSTANCE_SIGNATURE \
      HOME="$TEST_HOME" \
      XDG_DATA_HOME="$TEST_HOME/.local/share" \
      XDG_CONFIG_HOME="$TEST_HOME/.config" \
      XDG_CACHE_HOME="$TEST_HOME/.cache" \
      XDG_STATE_HOME="$TEST_HOME/.local/state" \
      DISPLAY="$DISP" \
      XAUTHORITY="$XAUTH" \
      WINIT_UNIX_BACKEND=x11 \
      LIBGL_ALWAYS_SOFTWARE=1 \
      ORCHESTRA_CORE_BIN="$BIN_CORE" \
      "$BIN_DESKTOP" >"$OUT_DIR/desktop-${RES}.log" 2>&1
  ) &
  local APP_PID=$!

  local WID=""
  for _ in $(seq 1 50); do
    WID="$(DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool search --onlyvisible --pid "$APP_PID" 2>/dev/null | head -n1 || true)"
    [[ -n "$WID" ]] && break
    sleep 0.1
  done
  local T1
  T1=$(date +%s%3N)
  if [[ -z "$WID" ]]; then
    echo "FAILED_TO_MAP_WINDOW: $RES"
    kill "$APP_PID" "$XVFB_PID" 2>/dev/null || true
    rm -rf "$TEST_HOME"
    exit 1
  fi
  echo "[$RES] STARTUP_MS=$((T1 - T0)) WID=$WID"

  DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool windowmove "$WID" 0 0 windowsize "$WID" "$W" "$H" windowfocus "$WID"
  sleep 0.8
  ps -p "$APP_PID" -o pid,rss,vsz,pcpu,pmem,comm || true
  DISPLAY="$DISP" XAUTHORITY="$XAUTH" import -display "$DISP" -window root "$OUT_DIR/01-chat-${RES}.png"

  if [[ "$RES" == "1366x768" ]]; then
    DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool key ctrl+k
    sleep 0.35
    DISPLAY="$DISP" XAUTHORITY="$XAUTH" import -display "$DISP" -window root "$OUT_DIR/02-palette-${RES}.png"
    DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool key Escape
    sleep 0.25

    nav_shot() {
      local NAME="$1"
      local QUERY="$2"
      DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool key ctrl+k
      sleep 0.3
      DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool type --delay 15 "$QUERY"
      sleep 0.25
      DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool key Return
      sleep 0.55
      DISPLAY="$DISP" XAUTHORITY="$XAUTH" import -display "$DISP" -window root "$OUT_DIR/${NAME}.png"
    }

    nav_shot "03-home-${RES}" "Go to Home"
    nav_shot "04-automation-${RES}" "Go to Automation"
    nav_shot "05-observatory-${RES}" "Go to Observatory"
    nav_shot "06-compute-${RES}" "Go to Compute"
    nav_shot "07-shield-${RES}" "Go to Shield"
    nav_shot "08-vex-${RES}" "Go to VEX"
    nav_shot "09-settings-${RES}" "Go to Settings"
    nav_shot "10-settings-light-${RES}" "Toggle Dark"
  fi

  kill "$APP_PID" 2>/dev/null || true
  kill "$XVFB_PID" 2>/dev/null || true
  wait "$APP_PID" 2>/dev/null || true
  wait "$XVFB_PID" 2>/dev/null || true
  rm -rf "$TEST_HOME"
}

capture_session "1366x768"
capture_session "1920x1080"
echo "GUI_QA_DONE: screenshots written to $OUT_DIR"
ls -lh "$OUT_DIR"/*.png
