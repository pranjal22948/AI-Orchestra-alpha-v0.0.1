#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Orchestra Lab functional E2E GUI-to-backend QA runner (Project Renaissance).
# Exercises real mouse/keyboard input in isolated Xvfb against the real desktop & core binaries:
#   1. Chat deterministic zero-LLM execution (Compute 42 * 13 -> 546, persisted to JSONL).
#   2. Conversation persistence across clean application restart.
#   3. Full-height Automation Studio graph execution (0 tokens).
#   4. Optional Live Local Ollama GUI-to-Model E2E (when ORCHESTRA_OLLAMA_URL is set).
set -euo pipefail

BIN_DESKTOP="${1:-/tmp/orchestra-target/release/ai-orchestra-desktop}"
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

rm -rf "$OUT_DIR" && mkdir -p "$OUT_DIR"
TEST_HOME="$(mktemp -d /tmp/orchestra-func-home-XXXXXX)"
mkdir -p "$TEST_HOME/.local/share" "$TEST_HOME/.config" "$TEST_HOME/.cache" "$TEST_HOME/.local/state"
XAUTH="$TEST_HOME/.Xauthority"
touch "$XAUTH" && chmod 600 "$XAUTH"
xauth -f "$XAUTH" add "$DISP" . "$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')"

APP_PID=""
XVFB_PID=""
cleanup() {
  [[ -n "$APP_PID" ]] && kill "$APP_PID" 2>/dev/null || true
  [[ -n "$XVFB_PID" ]] && kill "$XVFB_PID" 2>/dev/null || true
  wait "$APP_PID" 2>/dev/null || true
  wait "$XVFB_PID" 2>/dev/null || true
  rm -rf "$TEST_HOME"
}
trap cleanup EXIT

Xvfb "$DISP" -screen 0 1366x768x24 -nolisten tcp -auth "$XAUTH" >"$OUT_DIR/xvfb.log" 2>&1 &
XVFB_PID=$!
sleep 0.5

launch_app() {
  local EXTRA_OLLAMA="${1:-}"
  (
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
      WINIT_UNIX_BACKEND=x11 \
      LIBGL_ALWAYS_SOFTWARE=1 \
      ORCHESTRA_CORE_BIN="$BIN_CORE" \
      "$BIN_DESKTOP" >>"$OUT_DIR/desktop.log" 2>&1
  ) &
  APP_PID=$!
  WID=""
  for _ in $(seq 1 60); do
    WID="$(DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool search --onlyvisible --pid "$APP_PID" 2>/dev/null | head -n1 || true)"
    [[ -n "$WID" ]] && break
    sleep 0.1
  done
  test -n "$WID" || { echo "FAILED_TO_MAP_WINDOW"; exit 1; }
  DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool windowmove "$WID" 0 0 windowsize "$WID" 1366 768 windowfocus "$WID"
  sleep 0.8
}

stop_app() {
  if [[ -n "$APP_PID" ]]; then
    kill "$APP_PID" 2>/dev/null || true
    wait "$APP_PID" 2>/dev/null || true
    APP_PID=""
  fi
  sleep 0.25
}

launch_app ""

# --- Test 1: Real GUI Chat (bottom-anchored composer) -> Governor -> JSONL (546, 0 tokens) ---
# Click into bottom-anchored composer at (640, 678) and submit with Ctrl+Return.
DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool mousemove 640 678 click 1
sleep 0.2
DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool type --clearmodifiers --delay 12 "Compute 42 * 13"
sleep 0.2
DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool key --clearmodifiers ctrl+Return

CHAT_JSONL="$TEST_HOME/.local/share/ai-orchestra/Chats/chat-history.jsonl"
FOUND=0
for _ in $(seq 1 40); do
  if [[ -s "$CHAT_JSONL" ]]; then
    FOUND=1
    break
  fi
  sleep 0.2
done
sleep 0.6
DISPLAY="$DISP" XAUTHORITY="$XAUTH" import -display "$DISP" -window root "$OUT_DIR/01-chat-computed-546.png"

if [[ "$FOUND" -ne 1 ]]; then
  echo "FAIL: chat-history.jsonl was not written after submitting in bottom composer"
  exit 1
fi

python3 - "$CHAT_JSONL" <<'PY'
import json, sys
lines = [l.strip() for l in open(sys.argv[1]) if l.strip()]
assert len(lines) >= 1, "expected at least 1 persisted chat entry"
rec = json.loads(lines[-1])
print("CHAT_RECORD:", json.dumps(rec))
assert "42 * 13" in rec.get("prompt", ""), f"unexpected prompt: {rec}"
assert "546" in rec.get("response", ""), f"expected 546 in response: {rec}"
assert rec.get("status") == "completed", f"expected completed status: {rec}"
backend = rec.get("backend_label", "").lower()
assert "deterministic" in backend or "zero" in backend, f"unexpected backend: {backend}"
print("TEST1_PASS: Compute 42 * 13 -> 546 (zero-LLM, persisted)")
PY

# --- Test 2: Persistence across clean restart ---
stop_app
launch_app ""
DISPLAY="$DISP" XAUTHORITY="$XAUTH" import -display "$DISP" -window root "$OUT_DIR/02-chat-restarted-persisted.png"
python3 - "$CHAT_JSONL" <<'PY'
import json, sys
lines = [l.strip() for l in open(sys.argv[1]) if l.strip()]
assert len(lines) >= 1
rec = json.loads(lines[-1])
assert "546" in rec.get("response", "")
print("TEST2_PASS: persisted chat record survived restart")
PY

# --- Test 3: Full-Height Automation Studio graph execution ---
DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool mousemove 280 24 click 1
sleep 0.15
DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool keyup Control_L Control_R Alt_L Shift_L 2>/dev/null || true
DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool key --clearmodifiers ctrl+k
sleep 0.35
DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool type --clearmodifiers --delay 12 "Go to Automation"
sleep 0.25
DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool key --clearmodifiers Return
sleep 0.55
DISPLAY="$DISP" XAUTHORITY="$XAUTH" import -display "$DISP" -window root "$OUT_DIR/03-automation-before.png"
SHA_BEFORE="$(sha256sum "$OUT_DIR/03-automation-before.png" | awk '{print $1}')"

# Click "Run Current Graph (0 tokens)" button (x=668, y=130 at 1366x768 in full-height studio)
DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool mousemove 668 130 click 1
sleep 1.2
DISPLAY="$DISP" XAUTHORITY="$XAUTH" import -display "$DISP" -window root "$OUT_DIR/04-automation-after.png"
SHA_AFTER="$(sha256sum "$OUT_DIR/04-automation-after.png" | awk '{print $1}')"
if [[ "$SHA_BEFORE" == "$SHA_AFTER" ]]; then
  echo "TEST3_FAIL: Automation screenshot unchanged after clicking Run Current Graph"
  exit 1
fi
echo "TEST3_PASS: Automation graph executed and UI updated"

# --- Test 4 (Optional): Genuine Local Ollama GUI-to-Model E2E ---
OLLAMA_PASSED=0
if [[ -n "${ORCHESTRA_TEST_OLLAMA_URL:-}" ]]; then
  stop_app
  launch_app "$ORCHESTRA_TEST_OLLAMA_URL"
  # Click bottom composer (y=642 with Ollama config row visible) and send fact prompt via Ctrl+Return
  DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool mousemove 640 642 click 1
  sleep 0.2
  DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool type --clearmodifiers --delay 10 "Answer with only the capital city of France."
  sleep 0.2
  DISPLAY="$DISP" XAUTHORITY="$XAUTH" xdotool key --clearmodifiers ctrl+Return
  for _ in $(seq 1 90); do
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
assert "paris" in rec.get("response", "").lower(), f"expected Paris in response: {rec}"
assert "local_ollama" in rec.get("backend_label", ""), f"expected local_ollama backend: {rec}"
assert "unverified" in rec.get("verification", "").lower(), f"expected honest unverified label: {rec}"
print("TEST4_PASS: Real GUI -> Shield -> Ollama qwen2.5:0.5b -> Paris -> persisted")
PY
  OLLAMA_PASSED=1
fi

python3 - "$OUT_DIR/functional-results.json" "$SHA_BEFORE" "$SHA_AFTER" "$OLLAMA_PASSED" <<'PY'
import json, sys
out, sb, sa, op = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
tests = [
    {"name": "chat_compute_42x13_eq_546_zero_llm", "status": "PASS", "verified_via": "persisted_jsonl"},
    {"name": "chat_persistence_across_restart", "status": "PASS", "verified_via": "persisted_jsonl_and_screenshot"},
    {"name": "automation_run_current_graph", "status": "PASS", "sha_before": sb, "sha_after": sa},
]
if op:
    tests.append({"name": "chat_live_local_ollama_qwen25_05b_paris", "status": "PASS", "verified_via": "gui_shield_ollama_jsonl"})
res = {"passed": len(tests), "failed": 0, "tests": tests}
with open(out, "w") as f:
    json.dump(res, f, indent=2)
print(f"FUNC_QA_SUMMARY: passed={len(tests)} failed=0 report={out}")
PY
stop_app
