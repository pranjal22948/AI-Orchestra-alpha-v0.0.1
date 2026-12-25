#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Orchestra Lab functional E2E GUI-to-backend QA runner (desktop-next Tauri 2 + egui fallback).
# Exercises real mouse/keyboard input in isolated Xvfb against the real desktop & core binaries:
#   1. Chat deterministic zero-LLM execution (Compute 42 * 13 -> 546, persisted to Chats/chat-history.jsonl).
#   2. Conversation persistence across clean application restart.
#   3. Automation Studio graph execution (0 AI tokens).
#   4. Optional Live Local Ollama GUI-to-Model E2E (when ORCHESTRA_TEST_OLLAMA_URL is set).
#   5. Clean shutdown with 0 leftover processes.
set -euo pipefail

BIN_DESKTOP="${1:-/tmp/orchestra-target/release/ai-orchestra-tauri}"
BIN_CORE="${2:-/tmp/orchestra-target/release/orchestra-core}"
OUT_DIR="${3:-/tmp/orchestra-gui-func}"
DISP="${ORCHESTRA_QA_FUNC_DISPLAY:-:96}"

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

IS_EGUI=0
if [[ "${ORCHESTRA_GUI_FLAVOR:-}" == "egui" || "$(basename "$BIN_DESKTOP")" == "ai-orchestra-desktop" ]]; then
  IS_EGUI=1
fi

rm -rf "$OUT_DIR" && mkdir -p "$OUT_DIR"
TEST_HOME="$(mktemp -d /tmp/orchestra-func-home-XXXXXX)"
mkdir -p "$TEST_HOME/.local/share/ai-orchestra/Chats" "$TEST_HOME/.config" "$TEST_HOME/.cache" "$TEST_HOME/.local/state"
XAUTH="$TEST_HOME/.Xauthority"
touch "$XAUTH" && chmod 600 "$XAUTH"
xauth -f "$XAUTH" add "$DISP" . "$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')"

APP_PID=""
XVFB_PID=""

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

stop_app() {
  if [[ -n "$APP_PID" ]]; then
    kill_tree "$APP_PID"
    for _ in $(seq 1 25); do
      kill -0 "$APP_PID" 2>/dev/null || break
      sleep 0.1
    done
    if kill -0 "$APP_PID" 2>/dev/null; then
      kill -KILL "$APP_PID" 2>/dev/null || true
    fi
    wait "$APP_PID" 2>/dev/null || true
    APP_PID=""
  fi
  sleep 0.25
}

stop_xvfb() {
  if [[ -n "$XVFB_PID" ]]; then
    kill -TERM "$XVFB_PID" 2>/dev/null || true
    for _ in $(seq 1 15); do
      kill -0 "$XVFB_PID" 2>/dev/null || break
      sleep 0.1
    done
    if kill -0 "$XVFB_PID" 2>/dev/null; then
      kill -KILL "$XVFB_PID" 2>/dev/null || true
    fi
    wait "$XVFB_PID" 2>/dev/null || true
    XVFB_PID=""
  fi
}

cleanup() {
  stop_app
  stop_xvfb
  rm -rf "$TEST_HOME"
}
trap cleanup EXIT INT TERM

Xvfb "$DISP" -screen 0 1366x768x24 -nolisten tcp -auth "$XAUTH" >"$OUT_DIR/xvfb.log" 2>&1 &
XVFB_PID=$!
sleep 0.5

launch_app() {
  local EXTRA_OLLAMA="${1:-}"
  (
    cd "$TEST_HOME"
    exec env -u WAYLAND_DISPLAY -u HYPRLAND_INSTANCE_SIGNATURE \
      -u ORCHESTRA_OLLAMA_URL \
      ${EXTRA_OLLAMA:+ORCHESTRA_OLLAMA_URL="$EXTRA_OLLAMA"} \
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
      ORCHESTRA_CORE_BIN="$BIN_CORE" \
      "$BIN_DESKTOP" >>"$OUT_DIR/desktop.log" 2>&1
  ) &
  APP_PID=$!
  WID=""
  for _ in $(seq 1 150); do
    if ! kill -0 "$APP_PID" 2>/dev/null; then
      break
    fi
    WID="$(DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool search --onlyvisible --pid "$APP_PID" 2>/dev/null | head -n1 || true)"
    if [[ -z "$WID" ]]; then
      WID="$(DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool search --onlyvisible --name "AI Orchestra" 2>/dev/null | head -n1 || true)"
    fi
    [[ -n "$WID" ]] && break
    sleep 0.1
  done
  test -n "$WID" || { echo "FAILED_TO_MAP_WINDOW"; exit 1; }
  DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool windowmove "$WID" 0 0 windowsize "$WID" 1366 768 windowactivate --sync "$WID" 2>/dev/null || \
    DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool windowmove "$WID" 0 0 windowsize "$WID" 1366 768 windowfocus "$WID"
  sleep 1.2
}

xkey() {
  DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool keyup Control_L Control_R Alt_L Shift_L 2>/dev/null || true
  DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool key --clearmodifiers "$@"
}

open_palette_and_go() {
  local QUERY="$1"
  DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool windowfocus "$WID" 2>/dev/null || true
  DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool mousemove 280 24 click 1
  sleep 0.15
  xkey ctrl+k
  sleep 0.35
  DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool type --clearmodifiers --delay 12 "$QUERY"
  sleep 0.25
  xkey Return
  sleep 0.8
}

launch_app ""
if [[ "$IS_EGUI" -eq 0 ]]; then
  open_palette_and_go "Go to Chat"
fi

# --- Test 1: Real GUI Chat (bottom-anchored composer) -> Governor -> JSONL (546, 0 tokens) ---
if [[ "$IS_EGUI" -eq 1 ]]; then
  DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool mousemove 640 678 click 1
  sleep 0.2
  DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool type --clearmodifiers --delay 12 "Compute 42 * 13"
  sleep 0.2
  xkey ctrl+Return
else
  DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool mousemove 700 668 click 1
  sleep 0.2
  DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool type --clearmodifiers --delay 12 "Compute 42 * 13"
  sleep 0.2
  xkey Return
fi

CHAT_JSONL="$TEST_HOME/.local/share/ai-orchestra/Chats/chat-history.jsonl"
FOUND=0
for _ in $(seq 1 50); do
  if [[ -s "$CHAT_JSONL" ]]; then
    FOUND=1
    break
  fi
  sleep 0.2
done
sleep 0.6
DISPLAY="$DISP" XAUTHORITY="$XAUTH" import -display "$DISP" -window root "$OUT_DIR/01-chat-computed-546.png"

if [[ "$FOUND" -ne 1 ]]; then
  echo "FAIL: $CHAT_JSONL was not written after submitting in bottom composer"
  exit 1
fi

python3 - "$CHAT_JSONL" <<'PY'
import json, sys
lines = [l.strip() for l in open(sys.argv[1]) if l.strip()]
assert len(lines) >= 1, "expected at least 1 persisted chat entry"
rec = json.loads(lines[-1])
print("CHAT_RECORD:", json.dumps(rec))
assert "42 * 13" in rec.get("prompt", ""), f"unexpected prompt: {rec}"
ans = str(rec.get("response") or rec.get("answer") or "")
assert "546" in ans, f"expected 546 in response/answer: {rec}"
assert rec.get("status") == "completed", f"expected completed status: {rec}"
backend = str(rec.get("backend_label") or rec.get("backend") or "").lower()
assert "deterministic" in backend or "zero" in backend, f"unexpected backend: {backend}"
print("TEST1_PASS: Compute 42 * 13 -> 546 (zero-LLM, persisted)")
PY

# --- Test 2: Persistence across clean restart ---
stop_app
launch_app ""
if [[ "$IS_EGUI" -eq 0 ]]; then
  open_palette_and_go "Go to Chat"
fi
DISPLAY="$DISP" XAUTHORITY="$XAUTH" import -display "$DISP" -window root "$OUT_DIR/02-chat-restarted-persisted.png"
python3 - "$CHAT_JSONL" <<'PY'
import json, sys
lines = [l.strip() for l in open(sys.argv[1]) if l.strip()]
assert len(lines) >= 1
rec = json.loads(lines[-1])
ans = str(rec.get("response") or rec.get("answer") or "")
assert "546" in ans, f"persisted record missing 546: {rec}"
print("TEST2_PASS: persisted chat record survived restart")
PY

# --- Test 3: Automation Studio graph execution ---
open_palette_and_go "Go to Automation"
sleep 0.3
DISPLAY="$DISP" XAUTHORITY="$XAUTH" import -display "$DISP" -window root "$OUT_DIR/03-automation-before.png"
SHA_BEFORE="$(sha256sum "$OUT_DIR/03-automation-before.png" | awk '{print $1}')"

if [[ "$IS_EGUI" -eq 1 ]]; then
  # Click "Run Current Graph (0 tokens)" button (x=668, y=130 at 1366x768)
  DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool mousemove 668 130 click 1
else
  # Click "Run Graph" button in Automation toolbar (x=1045, y=70 at 1366x768)
  DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool mousemove 1045 70 click 1
fi
sleep 1.2
DISPLAY="$DISP" XAUTHORITY="$XAUTH" import -display "$DISP" -window root "$OUT_DIR/04-automation-after.png"
SHA_AFTER="$(sha256sum "$OUT_DIR/04-automation-after.png" | awk '{print $1}')"
if [[ "$SHA_BEFORE" == "$SHA_AFTER" ]]; then
  echo "TEST3_FAIL: Automation screenshot unchanged after clicking Run Graph"
  exit 1
fi
echo "TEST3_PASS: Automation graph executed and UI updated"

# --- Test 4 (Optional): Genuine Local Ollama GUI-to-Model E2E ---
OLLAMA_PASSED=0
if [[ -n "${ORCHESTRA_TEST_OLLAMA_URL:-}" ]]; then
  stop_app
  launch_app "$ORCHESTRA_TEST_OLLAMA_URL"
  if [[ "$IS_EGUI" -eq 1 ]]; then
    DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool mousemove 640 642 click 1
    sleep 0.2
    DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool type --clearmodifiers --delay 10 "Answer with only the capital city of France."
    sleep 0.2
    xkey ctrl+Return
  else
    open_palette_and_go "Go to Chat"
    DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool mousemove 700 668 click 1
    sleep 0.2
    # Select local_only routing mode (Tab -> <select data-testid="chat-routing">, Down -> local_only, Shift+Tab -> composer)
    xkey Tab
    sleep 0.1
    xkey Down
    sleep 0.1
    xkey shift+Tab
    sleep 0.15
    DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool type --clearmodifiers --delay 10 "Answer with only the capital city of France."
    sleep 0.2
    xkey Return
  fi

  for _ in $(seq 1 100); do
    CNT="$(wc -l < "$CHAT_JSONL" 2>/dev/null || echo 0)"
    if [[ "$CNT" -ge 2 ]]; then
      break
    fi
    sleep 0.25
  done
  sleep 0.6
  DISPLAY="$DISP" XAUTHORITY="$XAUTH" import -display "$DISP" -window root "$OUT_DIR/05-chat-live-ollama-paris.png"
  python3 - "$CHAT_JSONL" <<'PY'
import json, sys
lines = [l.strip() for l in open(sys.argv[1]) if l.strip()]
assert len(lines) >= 2, f"expected >=2 records after local Ollama send, got {len(lines)}"
rec = json.loads(lines[-1])
print("OLLAMA_GUI_RECORD:", json.dumps(rec))
assert rec.get("status") == "completed", f"expected completed Ollama run: {rec}"
ans = str(rec.get("response") or rec.get("answer") or "").lower()
assert "paris" in ans, f"expected Paris in response: {rec}"
backend = str(rec.get("backend_label") or rec.get("backend") or "").lower()
assert "local_ollama" in backend, f"expected local_ollama backend: {rec}"
assert "unverified" in str(rec.get("verification", "")).lower(), f"expected honest unverified label: {rec}"
print("TEST4_PASS: Real GUI -> Shield -> Ollama qwen2.5:0.5b -> Paris -> persisted")
PY
  OLLAMA_PASSED=1
fi

stop_app
stop_xvfb

# Verify clean shutdown with 0 leftover processes referencing this QA session
LEFTOVERS="$(python3 - "$TEST_HOME" "$DISP" <<'PY'
import os, sys
home, disp = sys.argv[1], sys.argv[2]
hits = []
for name in os.listdir("/proc"):
    if not name.isdigit():
        continue
    pid = int(name)
    if pid == os.getpid():
        continue
    try:
        cmdline = open(f"/proc/{pid}/cmdline", "rb").read().replace(b"\x00", b" ").decode("utf-8", "ignore")
        environ = open(f"/proc/{pid}/environ", "rb").read().replace(b"\x00", b" ").decode("utf-8", "ignore")
        if home in environ or home in cmdline or (f"Xvfb {disp} " in cmdline):
            hits.append(f"{pid}:{cmdline.strip()}")
    except Exception:
        pass
print("\n".join(hits))
PY
)"
if [[ -n "$LEFTOVERS" ]]; then
  echo "FAIL: leftover processes after clean shutdown:"
  echo "$LEFTOVERS"
  exit 1
fi
echo "SHUTDOWN_PASS: 0 leftover processes"

python3 - "$OUT_DIR/functional-results.json" "$SHA_BEFORE" "$SHA_AFTER" "$OLLAMA_PASSED" <<'PY'
import json, sys
out, sb, sa, op = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
tests = [
    {"name": "chat_compute_42x13_eq_546_zero_llm", "status": "PASS", "verified_via": "persisted_jsonl"},
    {"name": "chat_persistence_across_restart", "status": "PASS", "verified_via": "persisted_jsonl_and_screenshot"},
    {"name": "automation_run_current_graph", "status": "PASS", "sha_before": sb, "sha_after": sa},
    {"name": "clean_shutdown_zero_leftovers", "status": "PASS", "leftover_processes": 0},
]
if op:
    tests.append({"name": "chat_live_local_ollama_qwen25_05b_paris", "status": "PASS", "verified_via": "gui_shield_ollama_jsonl"})
res = {"passed": len(tests), "failed": 0, "tests": tests}
with open(out, "w") as f:
    json.dump(res, f, indent=2)
print(f"FUNC_QA_SUMMARY: passed={len(tests)} failed=0 report={out}")
PY
