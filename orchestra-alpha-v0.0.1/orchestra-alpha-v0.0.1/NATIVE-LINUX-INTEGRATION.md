<!-- SPDX-License-Identifier: Apache-2.0 -->

# Native Linux Integration (CachyOS) — Iteration 17

Date: 2026-12-25. Base commit: `d455b73` (`orchestra-2.0-dev`).

## Host Environment (Verified)
- **OS / Kernel:** CachyOS Linux, `6.18.68-1-cachyos-lts`, `x86_64` (Hyprland + Caelestia Shell).
- **CPU:** 12th Gen Intel Core i5-1235U (10 cores / 12 logical threads).
- **RAM / Swap:** `15 GiB` total (`~8.3–9.0 GiB` available), `15.3G` zram (priority `100`) + `16G` `/swapfile` (priority `-2`).
- **GPU (DRM):** `/sys/class/drm/card1/device` — `vendor=0x8086` (Intel), `device=0x46a8` (Alder Lake-UP3 GT2 / Iris Xe Graphics), `driver=i915`.
  - No dedicated NVIDIA CUDA GPU (`cuda_available: false`, `dedicated_vram_reported: false`).
- **Thermals (idle/light):** `x86_pkg_temp: 56 C`, `TCPU: 55 C`, `acpitz: 27 C`.

## Storage Safety & Forensic Workspace
- `/dev/nvme0n1p2` (`375.3 GiB` Btrfs, Data `single`, Metadata `DUP`) is at `91–92%` capacity (`~33–34 GiB` free).
- `btrfs device stats /`: `write_io_errs=0`, `read_io_errs=0`, `flush_io_errs=0`, `generation_errs=0`, `corruption_errs=1817` (increased from `1705` during read-only checksum verification of the known unreadable files).
- Top-level subvolume (`subvolid=5`) mounted read-only at `/mnt/btrfs-top`.
  - Confirmed unreadable on native Linux (`Input/output error`):
    - `AI-Orchestra-Dev/workspace/AI-Orchestra/orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/PROGRESS.md`
    - `AI-Orchestra-2.0-Iter10-Test/orchestra-core.exe`
    - `AI-Orchestra-2.0-Iter11-Test/orchestra-core.exe`
    - 6 loose `.git/objects/*` files (`ad/9091...`, `b7/56a0...`, `df/7b16...`, `4f/0321...`, `e4/5132...`, `23/b2dc...`) causing `SIGBUS` on `git status` / `git fsck`.
  - Directory listing anomaly confirmed: `AI-Orchestra-Dev/scripts` listed twice.
  - All 9 historical handoff `.zip` archives (`v0.0.5`, `Gen XI–XVIII`) passed `sha256sum -c`.
  - All 5 `AI-Orchestra-Data/Audit/*.jsonl` files, `Config/storage-config.json`, `Memory-Fabric/metadata/index.json`, and `overnight-20261221/PROGRESS.md` read cleanly.
- **Active working clone:** `/tmp/orchestra-work` (`tmpfs`, `3.8 MiB` used / `7.7 GiB` free) — zero writes to Btrfs.

## Runtime Discovery Matrix

| Tool | Version / Location | Status |
|---|---|---|
| `git` | `2.98.0` (`/usr/bin/git`) | Installed, working |
| `gh` | `2.108.0` (`/usr/bin/gh`) | Installed, authenticated (`pranjal22948`) |
| `node` / `npm` | `v24.8.0` / `11.6.0` (`~/.local/node24/bin`) | Installed |
| `python3` | `3.14.10` (`/usr/bin/python3`) | Installed, test suites pass (`10/10` root, `76` nested, `1` skipped) |
| `gcc` / `clang` | `16.2.1` / `23.1.7` | Installed |
| `cmake` / `ninja` | `4.5.2` / `1.13.2` | Installed |
| `docker` / `podman` | `29.10.2` / `6.2.1` | Installed (not yet pulled/tested for OpenShell/OpenClaw) |
| `ollama` | `0.34.2` (`/usr/local/bin/ollama`) | Running, loopback `127.0.0.1:11434` reachable, 1 model present |
| `opencode` | Desktop DB present (`~/.local/share/opencode`) | Desktop state only; CLI not on `PATH` |
| `rustc` / `cargo` / `rustup` | Not on `PATH` (`~/.cargo/registry` cache only) | Missing — Rust compilation kept remote on GitHub Actions |
| `uv` / `uvx` | Not on `PATH` | Missing — Colab MCP live handshake deferred |

## Iteration 17 Code Changes
- `rust-core/src/storage.rs`:
  - Added `StorageConfig::validate_storage_path()` rejecting empty, relative, NUL-byte, and `..` parent-traversal paths (enforced in `load_or_default()` and env overrides).
  - Refactored `default_platform()` into testable `resolve_platform_config()` supporting `XDG_DATA_HOME`, `XDG_CONFIG_HOME`, `XDG_CACHE_HOME`, `XDG_STATE_HOME` on Linux/Unix, `~/Library/*` on macOS, and per-directory `ORCHESTRA_*` overrides.
  - Added 3 unit tests covering path validation, Linux XDG + override precedence, and macOS defaults.
- `rust-core/src/platform.rs`:
  - Added `detect_linux_drm_gpu()` (honest Intel/AMD/NVIDIA vendor detection via `/sys/class/drm`, `dedicated_vram_reported: false`, `cuda_available: false` for integrated Intel GPUs).
  - Added `parse_swap_meminfo_mib()` reading `/proc/meminfo` swap totals/usage.
  - Added 2 unit tests covering PCI vendor mapping and swap parsing.
- `config/storage-config.linux.example.json`: XDG Linux template (historical Windows config untouched).
