#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Isolated Xvfb QA test runner for the packaged AI Orchestra Next AppImage / AppDir.
# Verifies:
#   1. Direct FUSE AppImage launch in isolated Xvfb + clean exit.
#   2. `--appimage-extract-and-run` launch in isolated Xvfb + clean exit.
#   3. Bundled `orchestra-core` CLI execution (`hardware`, `workflow-run-demo`).
#   4. Full `qa_gui_functional.sh` and multi-resolution `qa_gui.sh` against bundled binaries.
set -euo pipefail

APP_ENTRY="${1:-/tmp/orchestra-next-appimage/AI-Orchestra-Next-2.0-alpha-x86_64.AppImage}"
OUT_DIR="${2:-/tmp/orchestra-appimage-qa}"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
DISP="${ORCHESTRA_APPIMAGE_DISPLAY:-:95}"

if [[ -d /tmp/xvfb-root/usr/bin ]]; then
  export PATH="/tmp/xvfb-root/usr/bin:$PATH"
fi
if [[ -d /tmp/xvfb-root/usr/lib ]]; then
  export LD_LIBRARY_PATH="/tmp/xvfb-root/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
fi

for cmd in Xvfb xauth xdotool import python3; do
  command -v "$cmd" >/dev/null 2>&1 || { echo "MISSING_TOOL: $cmd"; exit 2; }
done
test -x "$APP_ENTRY" || { echo "MISSING_APP_ENTRY: $APP_ENTRY"; exit 2; }

rm -rf "$OUT_DIR" && mkdir -p "$OUT_DIR"

EXT_DIR=""
CUR_APP_PID=""
CUR_XVFB_PID=""
CUR_TEST_HOME=""

kill_tree() {
  local root_pid="$1"
  [[ -z "$root_pid" ]] && return 0
  local children=""
  if command -v pgrep >/dev/null 2>&1; then
    children="$(pgrep -P "$root_pid" 2>/dev/null || true)"
  fi
  for c in $children; do
    kill_tree "$c"
  done
  kill -TERM "$root_pid" 2>/dev/null || true
}

reap_isolated() {
  if [[ -n "$CUR_APP_PID" ]]; then
    kill_tree "$CUR_APP_PID"
    for _ in $(seq 1 25); do
      kill -0 "$CUR_APP_PID" 2>/dev/null || break
      sleep 0.1
    done
    if kill -0 "$CUR_APP_PID" 2>/dev/null; then
      kill -KILL "$CUR_APP_PID" 2>/dev/null || true
    fi
    wait "$CUR_APP_PID" 2>/dev/null || true
    CUR_APP_PID=""
  fi
  if [[ -n "$CUR_XVFB_PID" ]]; then
    kill -TERM "$CUR_XVFB_PID" 2>/dev/null || true
    for _ in $(seq 1 15); do
      kill -0 "$CUR_XVFB_PID" 2>/dev/null || break
      sleep 0.1
    done
    if kill -0 "$CUR_XVFB_PID" 2>/dev/null; then
      kill -KILL "$CUR_XVFB_PID" 2>/dev/null || true
    fi
    wait "$CUR_XVFB_PID" 2>/dev/null || true
    CUR_XVFB_PID=""
  fi
  if [[ -n "$CUR_TEST_HOME" && -d "$CUR_TEST_HOME" ]]; then
    rm -rf "$CUR_TEST_HOME"
    CUR_TEST_HOME=""
  fi
}

cleanup() {
  reap_isolated
  if [[ -n "$EXT_DIR" && -d "$EXT_DIR" ]]; then
    rm -rf "$EXT_DIR"
    EXT_DIR=""
  fi
}
trap cleanup EXIT INT TERM

assert_no_leftovers() {
  local home_tag="$1"
  local disp="$2"
  local hits
  hits="$(python3 - "$home_tag" "$disp" <<'PY'
import os, sys
home, disp = sys.argv[1], sys.argv[2]
out = []
for name in os.listdir("/proc"):
    if not name.isdigit():
        continue
    pid = int(name)
    if pid == os.getpid():
        continue
    try:
        cmd = open(f"/proc/{pid}/cmdline", "rb").read().replace(b"\x00", b" ").decode("utf-8", "ignore")
        env = open(f"/proc/{pid}/environ", "rb").read().replace(b"\x00", b" ").decode("utf-8", "ignore")
        if home in env or home in cmd or (f"Xvfb {disp} " in cmd):
            out.append(f"{pid}:{cmd.strip()}")
    except Exception:
        pass
print("\n".join(out))
PY
)"
  if [[ -n "$hits" ]]; then
    echo "FAIL: leftover processes detected:"
    echo "$hits"
    exit 1
  fi
}

smoke_launch_appimage() {
  local MODE="$1"
  CUR_TEST_HOME="$(mktemp -d /tmp/orchestra-appimage-home-XXXXXX)"
  local TEST_HOME="$CUR_TEST_HOME"
  mkdir -p "$TEST_HOME/.local/share/ai-orchestra" "$TEST_HOME/.config" "$TEST_HOME/.cache" "$TEST_HOME/.local/state"
  local XAUTH="$TEST_HOME/.Xauthority"
  touch "$XAUTH" && chmod 600 "$XAUTH"
  xauth -f "$XAUTH" add "$DISP" . "$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')"

  Xvfb "$DISP" -screen 0 1366x768x24 -nolisten tcp -auth "$XAUTH" >"$OUT_DIR/xvfb-${MODE}.log" 2>&1 &
  CUR_XVFB_PID=$!
  sleep 0.5

  local EXTRA_ENV=""
  if [[ "$MODE" == "extract-and-run" ]]; then
    EXTRA_ENV="APPIMAGE_EXTRACT_AND_RUN=1"
  fi

  (
    cd "$TEST_HOME"
    exec env -u WAYLAND_DISPLAY -u HYPRLAND_INSTANCE_SIGNATURE \
      ${EXTRA_ENV:+APPIMAGE_EXTRACT_AND_RUN=1} \
      HOME="$TEST_HOME" \
      XDG_DATA_HOME="$TEST_HOME/.local/share" \
      XDG_CONFIG_HOME="$TEST_HOME/.config" \
      XDG_CACHE_HOME="$TEST_HOME/.cache" \
      XDG_STATE_HOME="$TEST_HOME/.local/state" \
      ORCHESTRA_DATA_ROOT="$TEST_HOME/.local/share/ai-orchestra" \
      DISPLAY="$DISP" \
      XAUTHORITY="$XAUTH" \
      GDK_BACKEND=x11 \
      WINIT_UNIX_BACKEND=x11 \
      LIBGL_ALWAYS_SOFTWARE=1 \
      WEBKIT_DISABLE_DMABUF_RENDERER=1 \
      "$APP_ENTRY" >"$OUT_DIR/launch-${MODE}.log" 2>&1
  ) &
  CUR_APP_PID=$!

  local WID=""
  for _ in $(seq 1 150); do
    if ! kill -0 "$CUR_APP_PID" 2>/dev/null; then
      break
    fi
    WID="$(DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool search --onlyvisible --name "AI Orchestra" 2>/dev/null | head -n1 || true)"
    [[ -n "$WID" ]] && break
    sleep 0.1
  done

  if [[ -z "$WID" ]]; then
    if [[ "$MODE" == "fuse" && "${ORCHESTRA_ALLOW_NO_FUSE:-0}" == "1" ]] && grep -qiE 'fuse|fusermount' "$OUT_DIR/launch-${MODE}.log" 2>/dev/null; then
      echo "WARN: FUSE launch unavailable in current container (ORCHESTRA_ALLOW_NO_FUSE=1); see $OUT_DIR/launch-${MODE}.log"
      reap_isolated
      assert_no_leftovers "$TEST_HOME" "$DISP"
      return 0
    fi
    echo "FAIL: AppImage launch ($MODE) failed to map window"
    cat "$OUT_DIR/launch-${MODE}.log" || true
    reap_isolated
    exit 1
  fi

  DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool windowmove "$WID" 0 0 windowsize "$WID" 1366 768 windowfocus "$WID" 2>/dev/null || true
  sleep 1.2
  DISPLAY="$DISP" XAUTHORITY="$XAUTH" import -display "$DISP" -window root "$OUT_DIR/smoke-${MODE}.png"
  test -s "$OUT_DIR/smoke-${MODE}.png" || { echo "FAIL: empty screenshot for $MODE"; exit 1; }
  echo "  [PASS] AppImage $MODE launch mapped window $WID and rendered screenshot"

  reap_isolated
  assert_no_leftovers "$TEST_HOME" "$DISP"
}

if [[ -f "$APP_ENTRY" && "$APP_ENTRY" == *.AppImage ]]; then
  echo "==> [1/4] Testing FUSE AppImage launch in isolated Xvfb"
  smoke_launch_appimage "fuse"

  echo "==> [2/4] Testing --appimage-extract-and-run in isolated Xvfb"
  smoke_launch_appimage "extract-and-run"

  echo "==> [3/4] Extracting AppImage for bundled binary verification"
  EXT_DIR="$(mktemp -d /tmp/orchestra-appimage-ext-XXXXXX)"
  (cd "$EXT_DIR" && "$APP_ENTRY" --appimage-extract >/dev/null)
  APP_ROOT="$EXT_DIR/squashfs-root"
else
  APP_ROOT="$(cd "$(dirname "$APP_ENTRY")" && pwd)"
fi

if [[ -x "$APP_ROOT/usr/bin/ai-orchestra-tauri" ]]; then
  RUN_DESKTOP="$APP_ROOT/usr/bin/ai-orchestra-tauri"
elif [[ -x "$APP_ROOT/usr/bin/ai-orchestra-desktop" ]]; then
  RUN_DESKTOP="$APP_ROOT/usr/bin/ai-orchestra-desktop"
else
  echo "MISSING_BUNDLED_DESKTOP in $APP_ROOT/usr/bin"
  exit 2
fi
RUN_CORE="$APP_ROOT/usr/bin/orchestra-core"
test -x "$RUN_CORE" || { echo "MISSING_BUNDLED_CORE: $RUN_CORE"; exit 2; }

echo "==> Verifying bundled orchestra-core CLI execution"
"$RUN_CORE" --version
"$RUN_CORE" hardware >/dev/null
"$RUN_CORE" workflow-run-demo >/dev/null

echo "==> [4/4] Running functional E2E & multi-resolution GUI QA against bundled binaries"
"$SCRIPT_DIR/qa_gui_functional.sh" "$RUN_DESKTOP" "$RUN_CORE" "$OUT_DIR/functional"
"$SCRIPT_DIR/qa_gui.sh" "$RUN_DESKTOP" "$RUN_CORE" "$OUT_DIR/nav"
echo "APPIMAGE_QA_PASS: $APP_ENTRY"
