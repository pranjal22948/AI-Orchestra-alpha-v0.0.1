# Project Omega — Laptop `/tmp` & NDK Storage Audit

Measured on CachyOS host (`15 GiB` RAM, `6.7 GiB` available, `0 B` `/swapfile`, `/tmp` `7.7G` tmpfs with **`1.8G` free**).

## Top `/tmp` Consumers
| Path | Size | Reproducible? | Preserve? |
|---|---:|---|---|
| `/tmp/orchestra-target` | **`3.0G`** | Yes (`cargo build`) | Optional clean after approval |
| `/tmp/rustup` | `1.2G` | Toolchain | Preserve |
| `/tmp/orchestra-work` | `496M` | **Source Repo** | **NEVER delete** |
| `/tmp/cargo` | `402M` | Crate cache | Preserve for offline builds |
| `/tmp/ollama-models` | `380M` | **Qwen2.5 0.5B** | **NEVER delete** |
| `/tmp/orchestra-next-appimage` | `45M` | **Verified AppImage** | **NEVER delete** |
| `/tmp/orchestra-appimage` | `32M` | **Fallback AppImage** | **NEVER delete** |
| `/tmp/orchestra-nano-fusion-qa` | `27M` | **Verified APKs/PNGs** | **NEVER delete** |
| `/tmp/mlkit-m2` | `27M` | **ML Kit GenAI cache** | **NEVER delete** |
| `/tmp/appimage_extracted_*` | `~150M` | Yes (leftover temp) | Safe to delete |

## Android NDK `r27c` + `llama.cpp` JNI + Vulkan Peak Footprint
- `android-ndk-r27c-linux.zip`: **`~640 MiB`** compressed
- Extracted `android-ndk-r27c`: **`~2.1 GiB`**
- `llama.cpp` `--depth 1` + `build-android-vulkan/`: **`~0.6–0.9 GiB`**
- **Peak required (delete zip after extract):** **`~3.0–3.2 GiB`**

## Safe Unblock Options (Awaiting Owner Choice)
- **Option A (Fastest Local):** Authorize deleting `/tmp/orchestra-target` (`3.0G`) + `/tmp/appimage_extracted_*` (`~150M`) → frees **`~4.9 GiB`** in `/tmp` while keeping all source, Qwen weights, and both built AppImages intact.
- **Option B (Zero Cache Loss):** Attach external USB/SSD with `>= 6 GiB` free healthy space.
- **Option C (Zero Local Disk):** Run ARM64 NDK + Vulkan build in isolated GitHub Actions artifact job.
