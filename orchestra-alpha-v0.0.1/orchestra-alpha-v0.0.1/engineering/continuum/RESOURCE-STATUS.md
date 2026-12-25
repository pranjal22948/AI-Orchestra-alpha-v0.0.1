# Host Resource & Packaging Status

- **RAM available:** `8.0 GiB / 15 GiB` (floor: `>= 4 GiB` satisfied)
- **Disk `/swapfile`:** `0 B` used (`16G` configured; `zram0`: `7.5 GiB / 15.3 GiB`)
- **`/tmp` tmpfs:** `4.5 GiB / 7.7 GiB` (`58%`, `3.3 GiB` free)
- **Btrfs `/dev/nvme0n1p2`:** `corruption_errs=1817` (unchanged baseline)
- **Release Binaries (`/tmp/orchestra-target/release/`):** `orchestra-core` (`11 MiB`), `ai-orchestra-tauri` (`11 MiB`)
- **20-Iteration Soak Telemetry (`soak_phase2.sh`):** `21.324s`, `12.84%` CPU, RAM `8501 -> 8479 MiB` (`-22 MiB`), swap `7835 -> 7726 MiB`, soak RSS `+308 KiB`, soak PSS `+310 KiB`, `0` stray processes.
- **Xvfb Multi-Res App/Tree RSS:** `1280x720` (`449.8 MiB`, map `151 ms`), `1366x768` (`464.9 MiB`, map `141 ms`), `1920x1080` (`498.6 MiB`, map `141 ms`), `2560x1600` (`555.7 MiB`, map `142 ms`). Live packaged AppImage Observatory `/proc` probe: `ai-orchestra-tauri` `208.5 MiB RSS / 89.3 MiB PSS`, `WebKitWebProcess` `218.6 MiB RSS / 167.4 MiB PSS`, total `493.5 MiB RSS / 290.7 MiB PSS`.
- **Packaged AppImages:**
  - Latest `v2.0.0-alpha.2`: `/tmp/orchestra-next-appimage/AI-Orchestra-Next-2.0.0-alpha.2-x86_64.AppImage` (`7.2 MiB`, `7,510,520` bytes, SHA-256 `7a5e8dfc1dc66bd77493778e9e07d88b6b6ed972df53947358cea206d8730bfe`, manifest `/tmp/orchestra-next-appimage/BUILD-MANIFEST-2.0.0-alpha.2.txt`)
  - Alpha 1 preserved rollback: `/tmp/orchestra-next-appimage/AI-Orchestra-Next-2.0-alpha-x86_64.AppImage` (`6.5 MiB`, SHA-256 `b9711bf228c42094bb150a81ff562144bb0b4c9f7822317f13c9ac5fd7b35233`)
  - Fallback `egui`: `/tmp/orchestra-appimage/AI-Orchestra-2.0-alpha-x86_64.AppImage` (`7.4 MiB`)
