#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Reproducible AppDir + AppImage builder for AI Orchestra Next (Tauri 2 + Svelte 5).
# Bundles stripped release `ai-orchestra-tauri` (with embedded `dist/`) and `orchestra-core`.
# Preserves the existing egui AppImage as a separate rollback artifact.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/orchestra-target}"
OUT_DIR="${ORCHESTRA_NEXT_APPIMAGE_DIR:-/tmp/orchestra-next-appimage}"
APPDIR="$OUT_DIR/AI-Orchestra-Next.AppDir"
APPIMAGE="$OUT_DIR/AI-Orchestra-Next-2.0-alpha-x86_64.AppImage"
TOOL="${APPIMAGETOOL:-/tmp/appimagetool-bin/appimagetool}"
RUNTIME="${APPIMAGE_RUNTIME:-/tmp/appimagetool-bin/runtime-x86_64}"

test -x "$TARGET_DIR/release/ai-orchestra-tauri" || { echo "MISSING: $TARGET_DIR/release/ai-orchestra-tauri"; exit 1; }
test -x "$TARGET_DIR/release/orchestra-core" || { echo "MISSING: $TARGET_DIR/release/orchestra-core"; exit 1; }

echo "==> Preparing clean AppDir at $APPDIR"
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/scalable/apps" "$APPDIR/usr/share/licenses/ai-orchestra-next"

cp "$TARGET_DIR/release/ai-orchestra-tauri" "$APPDIR/usr/bin/ai-orchestra-tauri"
cp "$TARGET_DIR/release/orchestra-core" "$APPDIR/usr/bin/orchestra-core"
if command -v strip >/dev/null 2>&1; then
  strip --strip-unneeded "$APPDIR/usr/bin/ai-orchestra-tauri" "$APPDIR/usr/bin/orchestra-core"
fi
chmod 0755 "$APPDIR/usr/bin/ai-orchestra-tauri" "$APPDIR/usr/bin/orchestra-core"

cat > "$APPDIR/AppRun" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
export ORCHESTRA_CORE_BIN="${ORCHESTRA_CORE_BIN:-$HERE/usr/bin/orchestra-core}"
export PATH="$HERE/usr/bin${PATH:+:$PATH}"
export WEBKIT_DISABLE_DMABUF_RENDERER="${WEBKIT_DISABLE_DMABUF_RENDERER:-1}"
exec "$HERE/usr/bin/ai-orchestra-tauri" "$@"
EOF
chmod 0755 "$APPDIR/AppRun"

cat > "$APPDIR/ai-orchestra-next.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=AI Orchestra Next
GenericName=Local-First AI Workspace
Comment=Tauri 2 + Svelte 5 workspace backed by Rust orchestra-core
Exec=ai-orchestra-tauri
Icon=ai-orchestra-next
Categories=Development;Utility;
Terminal=false
StartupWMClass=ai-orchestra-tauri
EOF
cp "$APPDIR/ai-orchestra-next.desktop" "$APPDIR/usr/share/applications/ai-orchestra-next.desktop"

cp "$REPO_ROOT/desktop-next/src-tauri/icons/icon.svg" "$APPDIR/ai-orchestra-next.svg"
cp "$REPO_ROOT/desktop-next/src-tauri/icons/icon.svg" "$APPDIR/usr/share/icons/hicolor/scalable/apps/ai-orchestra-next.svg"
ln -sf "ai-orchestra-next.svg" "$APPDIR/.DirIcon"
if [[ -f "$REPO_ROOT/desktop-next/src-tauri/icons/icon.png" ]]; then
  cp "$REPO_ROOT/desktop-next/src-tauri/icons/icon.png" "$APPDIR/ai-orchestra-next.png"
fi

for lf in "$REPO_ROOT/LICENSE" "$REPO_ROOT/NOTICE"; do
  if [[ -f "$lf" ]]; then cp "$lf" "$APPDIR/usr/share/licenses/ai-orchestra-next/"; fi
done

echo "==> Packing AppImage with cached runtime"
mkdir -p "$OUT_DIR"
rm -f "$APPIMAGE"
if [[ -x "$TOOL" && -f "$RUNTIME" ]]; then
  APPIMAGE_EXTRACT_AND_RUN=1 ARCH=x86_64 "$TOOL" --runtime-file "$RUNTIME" --no-appstream "$APPDIR" "$APPIMAGE"
  chmod 0755 "$APPIMAGE"
  sha256sum "$APPIMAGE" > "$APPIMAGE.sha256"
  ls -lh "$APPIMAGE"
  cat "$APPIMAGE.sha256"
else
  echo "WARNING: appimagetool or cached runtime missing; AppDir ready at $APPDIR"
  exit 2
fi
