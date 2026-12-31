#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Reproducible AppDir + AppImage builder for AI Orchestra Next (Tauri 2 + Svelte 5).
# Bundles stripped release `ai-orchestra-tauri` (with embedded `dist/`) and `orchestra-core`.
# Preserves prior AppImages (2.0-alpha, .prev, and egui fallback) cleanly.
set -euo pipefail

export RUSTUP_HOME="${RUSTUP_HOME:-/tmp/rustup}"
export CARGO_HOME="${CARGO_HOME:-/tmp/cargo}"
for _bin_dir in "/home/rd/.local/node24/bin" "${CARGO_HOME}/bin" "/tmp/cargo/bin"; do
  if [[ -d "$_bin_dir" && ":$PATH:" != *":$_bin_dir:"* ]]; then
    export PATH="$_bin_dir:$PATH"
  fi
done
unset _bin_dir

VERSION="${1:-${ORCHESTRA_APPIMAGE_VERSION:-2.0.0-alpha.2}}"
REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/orchestra-target}"
OUT_DIR="${ORCHESTRA_NEXT_APPIMAGE_DIR:-/tmp/orchestra-next-appimage}"
APPDIR="$OUT_DIR/AI-Orchestra-Next.AppDir"
APPIMAGE="$OUT_DIR/AI-Orchestra-Next-${VERSION}-x86_64.AppImage"
MANIFEST="$OUT_DIR/BUILD-MANIFEST-${VERSION}.txt"
TOOL="${APPIMAGETOOL:-/tmp/appimagetool-bin/appimagetool}"
RUNTIME="${APPIMAGE_RUNTIME:-/tmp/appimagetool-bin/runtime-x86_64}"

test -x "$TARGET_DIR/release/ai-orchestra-tauri" || { echo "MISSING: $TARGET_DIR/release/ai-orchestra-tauri"; exit 1; }
test -x "$TARGET_DIR/release/orchestra-core" || { echo "MISSING: $TARGET_DIR/release/orchestra-core"; exit 1; }

echo "==> Preparing clean AppDir at $APPDIR (version=${VERSION})"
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

cat > "$APPDIR/ai-orchestra-next.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=AI Orchestra Next
GenericName=Local-First AI Workspace
Comment=Tauri 2 + Svelte 5 workspace backed by Rust orchestra-core (${VERSION})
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

echo "==> Packing AppImage with cached runtime ($APPIMAGE)"
mkdir -p "$OUT_DIR"
if [[ -f "$APPIMAGE" ]]; then
  echo "==> Backing up existing $APPIMAGE to $APPIMAGE.prev"
  cp -f "$APPIMAGE" "$APPIMAGE.prev"
fi
rm -f "$APPIMAGE"

if [[ -x "$TOOL" && -f "$RUNTIME" ]]; then
  APPIMAGE_EXTRACT_AND_RUN=1 ARCH=x86_64 "$TOOL" --runtime-file "$RUNTIME" --no-appstream "$APPDIR" "$APPIMAGE"
  chmod 0755 "$APPIMAGE"
  sha256sum "$APPIMAGE" > "$APPIMAGE.sha256"

  TS_UTC="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  GIT_BRANCH="$(git -C "$REPO_ROOT" rev-parse --abbrev-ref HEAD 2>/dev/null || echo unknown)"
  GIT_COMMIT="$(git -C "$REPO_ROOT" rev-parse HEAD 2>/dev/null || echo unknown)"
  RUSTC_VER="$(rustc --version 2>/dev/null || echo unavailable)"
  NODE_VER="$(node --version 2>/dev/null || echo unavailable)"
  EXCLUSIONS_STATUS="$(git -C "$REPO_ROOT" status --short -- ../../AGENTS.md desktop/data/shield-audit.jsonl 2>/dev/null || true)"
  TAURI_BYTES="$(stat -c %s "$APPDIR/usr/bin/ai-orchestra-tauri")"
  CORE_BYTES="$(stat -c %s "$APPDIR/usr/bin/orchestra-core")"
  APPIMAGE_BYTES="$(stat -c %s "$APPIMAGE")"

  cat > "$MANIFEST" <<MANIFEST_EOF
timestamp_utc: ${TS_UTC}
version: ${VERSION}
branch: ${GIT_BRANCH}
git_commit: ${GIT_COMMIT}
build_flags: --release --offline --features tauri/custom-protocol
rustc_version: ${RUSTC_VER}
node_version: ${NODE_VER}
binary_sizes_bytes:
  ai-orchestra-tauri: ${TAURI_BYTES}
  orchestra-core: ${CORE_BYTES}
  appimage: ${APPIMAGE_BYTES}
sha256:
  appimage: $(cat "$APPIMAGE.sha256")
  ai-orchestra-tauri: $(sha256sum "$APPDIR/usr/bin/ai-orchestra-tauri")
  orchestra-core: $(sha256sum "$APPDIR/usr/bin/orchestra-core")
dirty_exclusions_check:
${EXCLUSIONS_STATUS:-  (clean / none)}
MANIFEST_EOF

  ls -lh "$APPIMAGE" "$APPIMAGE.sha256" "$MANIFEST"
  cat "$APPIMAGE.sha256"
else
  echo "WARNING: appimagetool or cached runtime missing; AppDir ready at $APPDIR"
  exit 2
fi
