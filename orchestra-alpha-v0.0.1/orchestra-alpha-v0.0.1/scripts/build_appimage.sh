#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Reproducible AppDir + AppImage builder for AI Orchestra 2.0 (internal Alpha).
# Produces a portable AppDir with stripped generic x86-64 release binaries, AppRun,
# desktop entry, SVG icon, and license notices. If `appimagetool` is installed (or
# placed under /tmp/appimagetool-bin), packs AI-Orchestra-2.0-alpha-x86_64.AppImage
# and writes a SHA-256 checksum and build manifest.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/orchestra-target}"
WORK_DIR="${ORCHESTRA_APPIMAGE_WORK:-/tmp/orchestra-appimage}"
APPDIR="$WORK_DIR/AI-Orchestra.AppDir"
OUT_APPIMAGE="$WORK_DIR/AI-Orchestra-2.0-alpha-x86_64.AppImage"
GIT_COMMIT="$(git -C "$REPO_ROOT" rev-parse --short HEAD 2>/dev/null || echo unknown)"

if [[ -d /tmp/appimagetool-bin ]]; then
  export PATH="/tmp/appimagetool-bin:$PATH"
fi

echo "==> Checking release binaries in $TARGET_DIR/release"
test -x "$TARGET_DIR/release/ai-orchestra-desktop" || { echo "MISSING: $TARGET_DIR/release/ai-orchestra-desktop"; exit 1; }
test -x "$TARGET_DIR/release/orchestra-core" || { echo "MISSING: $TARGET_DIR/release/orchestra-core"; exit 1; }

echo "==> Preparing clean AppDir at $APPDIR"
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/scalable/apps" "$APPDIR/usr/share/licenses/ai-orchestra"

cp "$TARGET_DIR/release/ai-orchestra-desktop" "$APPDIR/usr/bin/ai-orchestra-desktop"
cp "$TARGET_DIR/release/orchestra-core" "$APPDIR/usr/bin/orchestra-core"
if command -v strip >/dev/null 2>&1; then
  strip --strip-unneeded "$APPDIR/usr/bin/ai-orchestra-desktop" "$APPDIR/usr/bin/orchestra-core"
fi
chmod 755 "$APPDIR/usr/bin/ai-orchestra-desktop" "$APPDIR/usr/bin/orchestra-core"

# Bundled AppRun resolves orchestra-core relative to APPDIR (never /tmp/orchestra-target/debug).
cat > "$APPDIR/AppRun" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
APPDIR="$(cd "$(dirname "$0")" && pwd)"
export ORCHESTRA_CORE_BIN="${ORCHESTRA_CORE_BIN:-$APPDIR/usr/bin/orchestra-core}"
exec "$APPDIR/usr/bin/ai-orchestra-desktop" "$@"
EOF
chmod 755 "$APPDIR/AppRun"

cat > "$APPDIR/ai-orchestra.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=AI Orchestra
Comment=Hardware-aware local and hybrid AI orchestration desktop
Exec=AppRun
Icon=ai-orchestra
Categories=Development;Utility;
Terminal=false
StartupWMClass=ai-orchestra-desktop
EOF
cp "$APPDIR/ai-orchestra.desktop" "$APPDIR/usr/share/applications/ai-orchestra.desktop"

cat > "$APPDIR/ai-orchestra.svg" <<'EOF'
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128" width="128" height="128">
  <rect width="128" height="128" rx="28" fill="#0C0D10"/>
  <circle cx="64" cy="64" r="38" fill="none" stroke="#A78BFA" stroke-width="8"/>
  <circle cx="64" cy="36" r="8" fill="#A78BFA"/>
  <circle cx="40" cy="78" r="8" fill="#E7E9EE"/>
  <circle cx="88" cy="78" r="8" fill="#E7E9EE"/>
  <line x1="64" y1="44" x2="45" y2="71" stroke="#9297A3" stroke-width="4"/>
  <line x1="64" y1="44" x2="83" y2="71" stroke="#9297A3" stroke-width="4"/>
  <line x1="48" y1="78" x2="80" y2="78" stroke="#9297A3" stroke-width="4"/>
</svg>
EOF
cp "$APPDIR/ai-orchestra.svg" "$APPDIR/usr/share/icons/hicolor/scalable/apps/ai-orchestra.svg"
ln -sf "ai-orchestra.svg" "$APPDIR/.DirIcon"

# Copy license notice if present.
for lf in "$REPO_ROOT/LICENSE" "$REPO_ROOT/NOTICE"; do
  if [[ -f "$lf" ]]; then cp "$lf" "$APPDIR/usr/share/licenses/ai-orchestra/"; fi
done

if command -v desktop-file-validate >/dev/null 2>&1; then
  desktop-file-validate "$APPDIR/ai-orchestra.desktop"
fi

cat > "$WORK_DIR/BUILD-MANIFEST.txt" <<EOF
product=AI Orchestra 2.0 Alpha (Internal)
commit=$GIT_COMMIT
arch=x86_64
desktop_size_bytes=$(stat -c%s "$APPDIR/usr/bin/ai-orchestra-desktop")
core_size_bytes=$(stat -c%s "$APPDIR/usr/bin/orchestra-core")
desktop_sha256=$(sha256sum "$APPDIR/usr/bin/ai-orchestra-desktop" | awk '{print $1}')
core_sha256=$(sha256sum "$APPDIR/usr/bin/orchestra-core" | awk '{print $1}')
EOF

echo "==> AppDir ready: $APPDIR"
ls -lh "$APPDIR/usr/bin"
cat "$WORK_DIR/BUILD-MANIFEST.txt"

if command -v appimagetool >/dev/null 2>&1; then
  echo "==> Packing AppImage with appimagetool"
  ARCH=x86_64 appimagetool --no-appstream "$APPDIR" "$OUT_APPIMAGE"
  sha256sum "$OUT_APPIMAGE" | tee "$OUT_APPIMAGE.sha256"
  ls -lh "$OUT_APPIMAGE"
else
  echo "APPIMAGETOOL_MISSING: AppDir is complete and verified; install or approve temporary appimagetool to pack .AppImage."
fi
