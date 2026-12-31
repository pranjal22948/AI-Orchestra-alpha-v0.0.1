#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Complete All-in-One Type 2 Linux x86_64 AppImage builder for AI Orchestra Omega Infinity (V13).
# Bundles:
#   - Tauri 2 + Svelte 5 + TypeScript desktop executable (`ai-orchestra-tauri`, embedded `dist/`)
#   - Optimized Rust Core (`orchestra-core`, overflow-checks=true, all V1-V13 subsystems)
#   - Offline JARVIS voice script (`desktop_jarvis_voice.py`) + lightweight `silero_vad.onnx` (629 KiB)
#   - WASI 0.2 WIT interface (`orchestra-codemode.wit`)
#   - Full 11,894-entry ecosystem catalog (MCP, Skills, Tools, Technologies)
#   - Default first-run profile, documentation, and third-party license notices
# Preserves portable XDG storage outside the read-only AppImage and never bundles glibc/GPU drivers.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ACQ_ROOT="${ORCHESTRA_ACQ_ROOT:-/home/rd/.gemini/antigravity/scratch/orchestra-acquisition}"
TOOL_DIR="${ORCHESTRA_APPIMAGETOOL_DIR:-/home/rd/.local/share/appimagetool}"
APPIMAGETOOL="${APPIMAGETOOL:-$TOOL_DIR/appimagetool}"
RUNTIME="${APPIMAGE_RUNTIME:-$TOOL_DIR/runtime-x86_64}"

CORE_BIN="${ORCHESTRA_CORE_RELEASE:-$REPO_ROOT/rust-core/target/release/orchestra-core}"
TAURI_BIN="${ORCHESTRA_TAURI_RELEASE:-$REPO_ROOT/desktop-next/src-tauri/target/release/ai-orchestra-tauri}"

OUT_DIR="${ORCHESTRA_APPIMAGE_OUT_DIR:-$HOME/Downloads}"
STAGE_DIR="${ORCHESTRA_APPIMAGE_STAGE_DIR:-/tmp/orchestra-omega-v13-appdir}"
APPDIR="$STAGE_DIR/AI-Orchestra-Omega-V13.AppDir"
APPIMAGE="$OUT_DIR/AI-Orchestra-Omega-Infinity-V13-x86_64.AppImage"
APPIMAGE_SHA="$APPIMAGE.sha256"

test -x "$CORE_BIN" || { echo "ERROR: missing release binary $CORE_BIN" >&2; exit 1; }
test -x "$TAURI_BIN" || { echo "ERROR: missing release binary $TAURI_BIN" >&2; exit 1; }
test -x "$APPIMAGETOOL" || { echo "ERROR: missing appimagetool at $APPIMAGETOOL" >&2; exit 1; }
test -f "$RUNTIME" || { echo "ERROR: missing Type 2 runtime at $RUNTIME" >&2; exit 1; }

echo "==> Preparing clean AppDir at $APPDIR"
rm -rf "$APPDIR"
mkdir -p \
  "$APPDIR/usr/bin" \
  "$APPDIR/usr/share/applications" \
  "$APPDIR/usr/share/icons/hicolor/scalable/apps" \
  "$APPDIR/usr/share/icons/hicolor/128x128/apps" \
  "$APPDIR/usr/share/ai-orchestra/scripts" \
  "$APPDIR/usr/share/ai-orchestra/wit" \
  "$APPDIR/usr/share/ai-orchestra/catalog" \
  "$APPDIR/usr/share/ai-orchestra/models/speech" \
  "$APPDIR/usr/share/ai-orchestra/config" \
  "$APPDIR/usr/share/ai-orchestra/docs" \
  "$APPDIR/usr/share/licenses/ai-orchestra"

echo "==> Copying and stripping release binaries"
cp "$TAURI_BIN" "$APPDIR/usr/bin/ai-orchestra-tauri"
cp "$CORE_BIN" "$APPDIR/usr/bin/orchestra-core"
if command -v strip >/dev/null 2>&1; then
  strip --strip-unneeded "$APPDIR/usr/bin/ai-orchestra-tauri" "$APPDIR/usr/bin/orchestra-core"
fi
chmod 0755 "$APPDIR/usr/bin/ai-orchestra-tauri" "$APPDIR/usr/bin/orchestra-core"

echo "==> Bundling scripts, WIT schemas, catalog, lightweight VAD model, docs, and licenses"
if [[ -f "$REPO_ROOT/scripts/desktop_jarvis_voice.py" ]]; then
  cp "$REPO_ROOT/scripts/desktop_jarvis_voice.py" "$APPDIR/usr/share/ai-orchestra/scripts/"
  chmod 0755 "$APPDIR/usr/share/ai-orchestra/scripts/desktop_jarvis_voice.py"
fi
if [[ -f "$REPO_ROOT/rust-core/wit/orchestra-codemode.wit" ]]; then
  cp "$REPO_ROOT/rust-core/wit/orchestra-codemode.wit" "$APPDIR/usr/share/ai-orchestra/wit/"
fi
for cat_file in \
  "$REPO_ROOT/engineering/research/MCP-SERVER-REGISTRY.json" \
  "$REPO_ROOT/engineering/research/SKILL-REGISTRY.json" \
  "$REPO_ROOT/engineering/research/UNIVERSAL-TOOL-REGISTRY.json" \
  "$REPO_ROOT/engineering/research/TECHNOLOGY-REGISTRY.json"; do
  if [[ -f "$cat_file" ]]; then
    cp "$cat_file" "$APPDIR/usr/share/ai-orchestra/catalog/"
  fi
done

if [[ -f "$ACQ_ROOT/04-speech-models/silero_vad.onnx" ]]; then
  cp "$ACQ_ROOT/04-speech-models/silero_vad.onnx" "$APPDIR/usr/share/ai-orchestra/models/speech/"
fi

for doc in \
  "$REPO_ROOT/engineering/omega/ORCHESTRA-MASTER-SUMMARY.md" \
  "$REPO_ROOT/engineering/omega/V13-TOOL-INTELLIGENCE-REPORT.md" \
  "$REPO_ROOT/engineering/omega/ACCEPTANCE-REGISTRY.json"; do
  if [[ -f "$doc" ]]; then
    cp "$doc" "$APPDIR/usr/share/ai-orchestra/docs/"
  fi
done

for lic in \
  "$REPO_ROOT/LICENSE" \
  "$REPO_ROOT/NOTICE" \
  "$REPO_ROOT/engineering/research/LICENSE-INVENTORY.md"; do
  if [[ -f "$lic" ]]; then
    cp "$lic" "$APPDIR/usr/share/licenses/ai-orchestra/"
  fi
done
if [[ -d "$ACQ_ROOT/03-license-notices" ]]; then
  cp -r "$ACQ_ROOT/03-license-notices/"* "$APPDIR/usr/share/licenses/ai-orchestra/" 2>/dev/null || true
fi

cat > "$APPDIR/usr/share/ai-orchestra/config/default-profile.json" <<'EOF'
{
  "schema_version": "omega-v13-portable-1",
  "privacy_mode": "local_first",
  "strict_offline_default": false,
  "resource_profile": "balanced_cpu_first",
  "min_available_ram_mib": 4096,
  "prefer_existing_ollama": true,
  "ollama_loopback_url": "http://127.0.0.1:11434",
  "preserve_cpu_fallback": true,
  "keep_large_llms_external": true,
  "bundled_speech_models": [
    "models/speech/silero_vad.onnx"
  ],
  "external_model_search_paths": [
    "$XDG_DATA_HOME/ai-orchestra/models",
    "$HOME/.ollama/models",
    "/usr/share/ollama/.ollama/models"
  ]
}
EOF

echo "==> Writing portable zero-root XDG AppRun launcher"
cat > "$APPDIR/AppRun" <<'EOF'
#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Portable zero-root AppRun launcher for AI Orchestra Omega Infinity V13.
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
export APPDIR="${APPDIR:-$HERE}"
export PATH="$HERE/usr/bin${PATH:+:$PATH}"
export ORCHESTRA_CORE_BIN="${ORCHESTRA_CORE_BIN:-$HERE/usr/bin/orchestra-core}"
export ORCHESTRA_RESOURCES_DIR="$HERE/usr/share/ai-orchestra"
export ORCHESTRA_CATALOG_DIR="$HERE/usr/share/ai-orchestra/catalog"
export ORCHESTRA_WIT_DIR="$HERE/usr/share/ai-orchestra/wit"
export ORCHESTRA_BUNDLED_SPEECH_DIR="$HERE/usr/share/ai-orchestra/models/speech"

# XDG-compliant mutable directories outside the read-only AppImage (never overwrites user data)
export XDG_DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
export XDG_CONFIG_HOME="${XDG_CONFIG_HOME:-$HOME/.config}"
export XDG_CACHE_HOME="${XDG_CACHE_HOME:-$HOME/.cache}"
export XDG_STATE_HOME="${XDG_STATE_HOME:-$HOME/.local/state}"

export ORCHESTRA_DATA_ROOT="${ORCHESTRA_DATA_ROOT:-$XDG_DATA_HOME/ai-orchestra}"
export ORCHESTRA_STATE_DIR="${ORCHESTRA_STATE_DIR:-$ORCHESTRA_DATA_ROOT}"
export ORCHESTRA_CONFIG_DIR="${ORCHESTRA_CONFIG_DIR:-$XDG_CONFIG_HOME/ai-orchestra}"

mkdir -p "$ORCHESTRA_DATA_ROOT" "$ORCHESTRA_DATA_ROOT/models" "$ORCHESTRA_CONFIG_DIR" "$XDG_CACHE_HOME/ai-orchestra" "$XDG_STATE_HOME/ai-orchestra"

# First-launch non-destructive initialization
if [[ ! -f "$ORCHESTRA_CONFIG_DIR/profile.json" && -f "$HERE/usr/share/ai-orchestra/config/default-profile.json" ]]; then
  cp "$HERE/usr/share/ai-orchestra/config/default-profile.json" "$ORCHESTRA_CONFIG_DIR/profile.json"
fi

# Safe default for WebKitGTK across Wayland, X11, and software-GL environments + bounded malloc arenas (V16 PSS/USS tuned)
# V17.5 GPU-aware WebKitGTK acceleration: enable hardware compositing when a real DRM GPU
# render node (/dev/dri/renderD*) is available and software rendering is not forced.
# Never weakens WebKit sandboxing; automatically falls back on headless/Xvfb software hosts.
if [ "${ORCHESTRA_FORCE_SOFTWARE_GL:-0}" = "1" ] || [ "${LIBGL_ALWAYS_SOFTWARE:-0}" = "1" ] || [ ! -e /dev/dri/renderD128 ]; then
  export WEBKIT_DISABLE_DMABUF_RENDERER="${WEBKIT_DISABLE_DMABUF_RENDERER:-1}"
  export WEBKIT_DISABLE_COMPOSITING_MODE="${WEBKIT_DISABLE_COMPOSITING_MODE:-1}"
else
  export WEBKIT_DISABLE_DMABUF_RENDERER="${WEBKIT_DISABLE_DMABUF_RENDERER:-0}"
  export WEBKIT_DISABLE_COMPOSITING_MODE="${WEBKIT_DISABLE_COMPOSITING_MODE:-0}"
fi
export MALLOC_ARENA_MAX="${MALLOC_ARENA_MAX:-2}"
export MALLOC_TRIM_THRESHOLD_="${MALLOC_TRIM_THRESHOLD_:-65536}"
export MALLOC_MMAP_THRESHOLD_="${MALLOC_MMAP_THRESHOLD_:-65536}"
export G_SLICE="${G_SLICE:-always-malloc}"

case "${1:-}" in
  --core)
    shift
    exec "$ORCHESTRA_CORE_BIN" "$@"
    ;;
  --jarvis)
    shift
    exec python3 "$HERE/usr/share/ai-orchestra/scripts/desktop_jarvis_voice.py" "$@"
    ;;
  --self-test)
    echo "=== AI Orchestra Omega Infinity V13 AppImage Self-Test ==="
    echo "APPDIR=$HERE"
    echo "ORCHESTRA_STATE_DIR=$ORCHESTRA_STATE_DIR"
    "$ORCHESTRA_CORE_BIN" --version
    "$ORCHESTRA_CORE_BIN" hardware
    "$ORCHESTRA_CORE_BIN" omega governor-get
    "$ORCHESTRA_CORE_BIN" omega tool-select "Calculate 18.5% of 4280" 3
    "$ORCHESTRA_CORE_BIN" omega codemode-run authorized
    "$ORCHESTRA_CORE_BIN" omega codemode-run denied
    exit 0
    ;;
  --help|-h)
    cat <<HELP
AI Orchestra Omega Infinity V13 (Portable Linux x86_64 AppImage)

Usage:
  AI-Orchestra-Omega-Infinity-V13-x86_64.AppImage                Launch the Desktop Workspace
  AI-Orchestra-Omega-Infinity-V13-x86_64.AppImage --core <args>  Run bundled orchestra-core CLI
  AI-Orchestra-Omega-Infinity-V13-x86_64.AppImage --self-test    Run non-root runtime diagnostics
  AI-Orchestra-Omega-Infinity-V13-x86_64.AppImage --jarvis ...   Run offline JARVIS voice CLI
  APPIMAGE_EXTRACT_AND_RUN=1 ./AI-Orchestra-*.AppImage           Run without FUSE
HELP
    exit 0
    ;;
esac

exec "$HERE/usr/bin/ai-orchestra-tauri" "$@"
EOF
chmod 0755 "$APPDIR/AppRun"

echo "==> Writing desktop entry and icons"
cat > "$APPDIR/ai-orchestra.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=AI Orchestra Omega Infinity
GenericName=Local-First Personal AI Platform
Comment=All-in-one local AI workspace with Rust Core, V12/V13 Intelligence, Wiki, Cedar Shield & Wasmtime Code Mode
Exec=ai-orchestra-tauri
Icon=ai-orchestra
Categories=Development;
Terminal=false
StartupWMClass=ai-orchestra-tauri
EOF
cp "$APPDIR/ai-orchestra.desktop" "$APPDIR/usr/share/applications/ai-orchestra.desktop"

if command -v desktop-file-validate >/dev/null 2>&1; then
  desktop-file-validate "$APPDIR/ai-orchestra.desktop"
fi

if [[ -f "$REPO_ROOT/desktop-next/src-tauri/icons/icon.svg" ]]; then
  cp "$REPO_ROOT/desktop-next/src-tauri/icons/icon.svg" "$APPDIR/ai-orchestra.svg"
  cp "$REPO_ROOT/desktop-next/src-tauri/icons/icon.svg" "$APPDIR/usr/share/icons/hicolor/scalable/apps/ai-orchestra.svg"
fi
if [[ -f "$REPO_ROOT/desktop-next/src-tauri/icons/128x128.png" ]]; then
  cp "$REPO_ROOT/desktop-next/src-tauri/icons/128x128.png" "$APPDIR/ai-orchestra.png"
  cp "$REPO_ROOT/desktop-next/src-tauri/icons/128x128.png" "$APPDIR/usr/share/icons/hicolor/128x128/apps/ai-orchestra.png"
  ln -sf "ai-orchestra.png" "$APPDIR/.DirIcon"
elif [[ -f "$REPO_ROOT/desktop-next/src-tauri/icons/icon.png" ]]; then
  cp "$REPO_ROOT/desktop-next/src-tauri/icons/icon.png" "$APPDIR/ai-orchestra.png"
  cp "$REPO_ROOT/desktop-next/src-tauri/icons/icon.png" "$APPDIR/usr/share/icons/hicolor/128x128/apps/ai-orchestra.png"
  ln -sf "ai-orchestra.png" "$APPDIR/.DirIcon"
else
  ln -sf "ai-orchestra.svg" "$APPDIR/.DirIcon"
fi

echo "==> Running ELF dependency audit (ensuring zero glibc/driver bundling)"
ldd "$APPDIR/usr/bin/orchestra-core" | sed 's/^/  [core]  /'
ldd "$APPDIR/usr/bin/ai-orchestra-tauri" | awk 'NR<=15 {print "  [tauri] " $0}'

echo "==> Packing genuine Type 2 AppImage -> $APPIMAGE"
mkdir -p "$OUT_DIR"
rm -f "$APPIMAGE" "$APPIMAGE_SHA"
APPIMAGE_EXTRACT_AND_RUN=1 ARCH=x86_64 "$APPIMAGETOOL" \
  --runtime-file "$RUNTIME" \
  --no-appstream \
  "$APPDIR" \
  "$APPIMAGE"
chmod 0755 "$APPIMAGE"
(cd "$OUT_DIR" && sha256sum "$(basename "$APPIMAGE")" > "$APPIMAGE_SHA")

echo "==> Built AppImage successfully:"
ls -lh "$APPIMAGE" "$APPIMAGE_SHA"
cat "$APPIMAGE_SHA"
file "$APPIMAGE"
