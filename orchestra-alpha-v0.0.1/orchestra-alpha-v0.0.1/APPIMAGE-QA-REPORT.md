# AI Orchestra 2.0 Alpha — AppImage / AppDir QA Report

**Source commit:** `30d7b8a` (`orchestra-2.0-dev`)
**Target:** Generic `x86_64-unknown-linux-gnu` (no CPU-specific flags)
**AppDir location:** `/tmp/orchestra-appimage/AI-Orchestra.AppDir` (temporary tmpfs)
**Final `.AppImage` status:** Ready to pack — awaiting owner approval to download `appimagetool-x86_64.AppImage` (~1 MB) because `appimagetool` and `mksquashfs` are not pre-installed.

## Size Comparison
| Binary | Debug | Release | Release (Stripped) | SHA-256 (Stripped) |
|---|---:|---:|---:|---|
| `ai-orchestra-desktop` | 136 MiB | 9.9 MiB | **8.0 MiB** (`8,349,408 B`) | `9cddf5a49651e7dd615235c73e00ebe657c76f54ccce1e2576050d4cbaea1f05` |
| `orchestra-core` | 69 MiB | 9.8 MiB | **8.3 MiB** (`8,692,888 B`) | `427cb1c574687bc9d46e24a1f4fbadc79ac5256dbc58285d5c6799531975dc12` |
| **Total payload** | **205 MiB** | **19.7 MiB** | **16.3 MiB** | — |

Build times (`CARGO_BUILD_JOBS=4`): `orchestra-core` `64s`, `ai-orchestra-desktop` `67s`.

## Runtime Dependencies (`ldd`)
Both binaries link dynamically only against:
- `libc.so.6`, `libm.so.6`, `libgcc_s.so.1`, `ld-linux-x86-64.so.2`
X11/Wayland/EGL/OpenGL libraries are loaded dynamically at runtime via host system libraries.

## Performance Comparison (Software-Rendered Xvfb `llvmpipe`)
| Metric | Debug Build | Stripped Release (`AppDir`) |
|---|---:|---:|
| Startup (`1366×768`) | `215 ms` | **`112 ms`** (1.92× faster) |
| Startup (`1920×1080`) | `214 ms` | **`112 ms`** (1.91× faster) |
| Idle RSS (`1366×768`) | `162 MiB` | **`154 MiB`** (`158,064 KB`) |
| Idle RSS (`1920×1080`) | `166 MiB` | **`158 MiB`** (`162,168 KB`) |

## Test Results (`scripts/test_appimage.sh`)
- **Functional E2E GUI-to-Backend (`qa_gui_functional.sh`):** **3 passed, 0 failed**
  - `Compute 42 * 13` → `546`, `deterministic_zero_llm`, `completed`, `25 ms`, `verified (deterministic-recompute)`
  - Conversation persisted across clean restart
  - Automation Studio `Run Current Graph (0 tokens)` verified
- **Multi-Resolution Navigation (`qa_gui.sh`):** **20 passed, 0 failed** (all attempt 1 across `1366×768` and `1920×1080`)
- **`desktop-file-validate`:** **PASS** (1 benign hint on dual categories `Development;Utility;`)
- **Known Limitations:** Tested on CachyOS only; `.AppImage` SquashFS packing awaits approval to download `appimagetool-x86_64.AppImage`.
