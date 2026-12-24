# AI Orchestra 2.0 Alpha — Native Linux AppImage Packaging

Reproducible internal Alpha packaging guide for x86-64 Linux.

## Scripts
- [build_appimage.sh](scripts/build_appimage.sh): Assembles `AI-Orchestra.AppDir` with stripped generic x86-64 release binaries (`ai-orchestra-desktop`, `orchestra-core`), `AppRun` (sets `ORCHESTRA_CORE_BIN="$APPDIR/usr/bin/orchestra-core"`), `.desktop` entry, original SVG icon, license notices, and `BUILD-MANIFEST.txt`. Packs `.AppImage` automatically when `appimagetool` is present.
- [test_appimage.sh](scripts/test_appimage.sh): Exercises the packaged AppDir or `.AppImage` (via `--appimage-extract` fallback) with `scripts/qa_gui_functional.sh` and `scripts/qa_gui.sh` inside isolated Xvfb.

## Runtime Library Footprint
Both binaries link dynamically only against core glibc/libgcc runtime libraries (`libc.so.6`, `libm.so.6`, `libgcc_s.so.1`, `ld-linux-x86-64.so.2`). Display/GL libraries (X11, Wayland, EGL, OpenGL) are loaded dynamically at runtime via host system libraries.

## Build (Generic x86-64, Locked)
```bash
export CARGO_TARGET_DIR=/tmp/orchestra-target
(cd rust-core && cargo build --release --locked)
(cd desktop && cargo build --release --locked)
./scripts/build_appimage.sh
```
