#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Orchestra Lab isolated Xvfb + xauth + xdotool + ImageMagick visual QA runner.
# - Never touches the active Hyprland/Wayland session or real HOME/XDG directories.
# - Verifies each workspace screenshot changed (SHA-256 diff vs prior) before recording PASS.
# - Emits machine-readable JSON report at <OUT_DIR>/qa-gui-results.json.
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

for cmd in Xvfb xauth xdotool import sha256sum python3; do
  command -v "$cmd" >/dev/null 2>&1 || { echo "MISSING_TOOL: $cmd"; exit 2; }
done
test -x "$BIN_DESKTOP" || { echo "MISSING_DESKTOP_BIN: $BIN_DESKTOP"; exit 2; }
test -x "$BIN_CORE" || { echo "MISSING_CORE_BIN: $BIN_CORE"; exit 2; }

rm -rf "$OUT_DIR" && mkdir -p "$OUT_DIR"
RESULTS_NDJSON="$OUT_DIR/.results.ndjson"
: > "$RESULTS_NDJSON"
FAILED=0

record_result() {
  local res="$1" step="$2" status="$3" file="$4" sha="$5" attempts="$6" extra="${7:-}"
  printf '{"resolution":"%s","step":"%s","status":"%s","file":"%s","sha256":"%s","attempts":%d%s}\n' \
    "$res" "$step" "$status" "$file" "$sha" "$attempts" "$extra" >> "$RESULTS_NDJSON"
}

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
  for _ in $(seq 1 60); do
    WID="$(DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool search --onlyvisible --pid "$APP_PID" 2>/dev/null | head -n1 || true)"
    [[ -n "$WID" ]] && break
    sleep 0.1
  done
  local T1
  T1=$(date +%s%3N)
  local STARTUP_MS=$((T1 - T0))

  if [[ -z "$WID" ]]; then
    echo "FAILED_TO_MAP_WINDOW: $RES"
    record_result "$RES" "window_map" "FAIL" "" "" 60 ",\"startup_ms\":$STARTUP_MS"
    kill "$APP_PID" "$XVFB_PID" 2>/dev/null || true
    rm -rf "$TEST_HOME"
    FAILED=$((FAILED + 1))
    return
  fi

  DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool windowmove "$WID" 0 0 windowsize "$WID" "$W" "$H" windowactivate --sync "$WID" 2>/dev/null || \
    DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool windowmove "$WID" 0 0 windowsize "$WID" "$W" "$H" windowfocus "$WID"
  sleep 0.8
  local RSS_KB
  RSS_KB="$(ps -p "$APP_PID" -o rss= | tr -d ' ' || echo 0)"
  local CPU_PCT
  CPU_PCT="$(ps -p "$APP_PID" -o pcpu= | tr -d ' ' || echo 0)"
  echo "[$RES] STARTUP_MS=$STARTUP_MS RSS_KB=$RSS_KB CPU_PCT=$CPU_PCT WID=$WID"

  local SHOT="$OUT_DIR/01-chat-${RES}.png"
  DISPLAY="$DISP" XAUTHORITY="$XAUTH" import -display "$DISP" -window root "$SHOT"
  local PREV_SHA
  PREV_SHA="$(sha256sum "$SHOT" | awk '{print $1}')"
  record_result "$RES" "chat_initial" "PASS" "$(basename "$SHOT")" "$PREV_SHA" 1 ",\"startup_ms\":$STARTUP_MS,\"rss_kb\":$RSS_KB,\"cpu_pct\":$CPU_PCT"

  xkey() {
    DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool keyup Control_L Control_R Alt_L Shift_L 2>/dev/null || true
    DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool key --clearmodifiers "$@"
  }

  nav_verified() {
    local FILE="$1" STEP="$2" QUERY="$3"
    local TARGET="$OUT_DIR/${FILE}.png"
    local ATTEMPT=1
    local CUR_SHA=""
    local OK=0
    while [[ "$ATTEMPT" -le 3 ]]; do
      DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool windowfocus "$WID" 2>/dev/null || true
      # Click neutral titlebar area to ensure window focus without activating an editor
      DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool mousemove 280 28 click 1
      sleep 0.15
      xkey ctrl+k
      sleep 0.35
      DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool type --clearmodifiers --delay 12 "$QUERY"
      sleep 0.25
      xkey Return
      sleep 0.55
      DISPLAY="$DISP" XAUTHORITY="$XAUTH" import -display "$DISP" -window root "$TARGET"
      CUR_SHA="$(sha256sum "$TARGET" | awk '{print $1}')"
      if [[ "$CUR_SHA" != "$PREV_SHA" ]]; then
        OK=1
        break
      fi
      # Dismiss palette before retry if it stayed open
      xkey Escape
      sleep 0.25
      ATTEMPT=$((ATTEMPT + 1))
    done
    if [[ "$OK" -eq 1 ]]; then
      echo "  [PASS] $RES $STEP (attempt $ATTEMPT)"
      record_result "$RES" "$STEP" "PASS" "$(basename "$TARGET")" "$CUR_SHA" "$ATTEMPT"
      PREV_SHA="$CUR_SHA"
    else
      echo "  [FAIL] $RES $STEP (screenshot unchanged after 3 attempts)"
      record_result "$RES" "$STEP" "FAIL" "$(basename "$TARGET")" "$CUR_SHA" 3
      FAILED=$((FAILED + 1))
    fi
  }

  # Verify command palette opens
  DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool mousemove 280 28 click 1
  sleep 0.15
  xkey ctrl+k
  sleep 0.35
  local PALETTE_SHOT="$OUT_DIR/02-palette-${RES}.png"
  DISPLAY="$DISP" XAUTHORITY="$XAUTH" import -display "$DISP" -window root "$PALETTE_SHOT"
  local PAL_SHA
  PAL_SHA="$(sha256sum "$PALETTE_SHOT" | awk '{print $1}')"
  if [[ "$PAL_SHA" != "$PREV_SHA" ]]; then
    echo "  [PASS] $RES command_palette"
    record_result "$RES" "command_palette" "PASS" "$(basename "$PALETTE_SHOT")" "$PAL_SHA" 1
  else
    echo "  [FAIL] $RES command_palette"
    record_result "$RES" "command_palette" "FAIL" "$(basename "$PALETTE_SHOT")" "$PAL_SHA" 1
    FAILED=$((FAILED + 1))
  fi
  xkey Escape
  sleep 0.25

  nav_verified "03-home-${RES}" "home" "Go to Home"
  nav_verified "04-automation-${RES}" "automation" "Go to Automation"
  nav_verified "05-observatory-${RES}" "observatory" "Go to Observatory"
  nav_verified "06-compute-${RES}" "compute" "Go to Compute"
  nav_verified "07-shield-${RES}" "shield" "Go to Shield"
  nav_verified "08-vex-${RES}" "vex" "Go to VEX"
  nav_verified "09-settings-${RES}" "settings_dark" "Go to Settings"
  nav_verified "10-settings-light-${RES}" "settings_light" "Toggle Dark"

  kill "$APP_PID" 2>/dev/null || true
  kill "$XVFB_PID" 2>/dev/null || true
  wait "$APP_PID" 2>/dev/null || true
  wait "$XVFB_PID" 2>/dev/null || true
  rm -rf "$TEST_HOME"
}

capture_session "1366x768"
capture_session "1920x1080"

python3 - "$RESULTS_NDJSON" "$OUT_DIR/qa-gui-results.json" "$FAILED" <<'PY'
import json, sys
src, dst, failed = sys.argv[1], sys.argv[2], int(sys.argv[3])
rows = [json.loads(line) for line in open(src) if line.strip()]
passed = sum(1 for r in rows if r["status"] == "PASS")
summary = {"passed": passed, "failed": failed, "total": len(rows), "checks": rows}
with open(dst, "w") as f:
    json.dump(summary, f, indent=2)
print(f"GUI_QA_SUMMARY: passed={passed} failed={failed} total={len(rows)} report={dst}")
PY
rm -f "$RESULTS_NDJSON"
exit "$FAILED"
