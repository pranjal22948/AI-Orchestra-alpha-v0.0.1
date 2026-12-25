# Host Resource & Packaging Status

- **RAM available (post-Gate 1):** `7.2 GiB / 15 GiB` (floor: `>= 4 GiB` satisfied)
- **Disk `/swapfile`:** `0 B` used (`16G` configured; `zram0`: `9.0 GiB / 15.3 GiB`)
- **`/tmp` tmpfs:** `4.8 GiB / 7.7 GiB` (`63%`, `2.9 GiB` free)
- **Btrfs `/dev/nvme0n1p2`:** `corruption_errs=1817` (unchanged baseline; `write/read/flush/gen_errs=0`)
- **Release Binaries (`/tmp/orchestra-target/release/`):** `orchestra-core` (`10.4 MiB`, `10,940,544` B; stripped in AppDir `9,372,824` B), `ai-orchestra-tauri` (`10.8 MiB`, `11,355,720` B; stripped in AppDir `8,709,096` B)
- **20-Iteration Soak Telemetry (`soak_phase2.sh 20`):** `20.028s`, `8.79%` CPU, RAM available `7360 -> 7362 MiB` (`+2 MiB`), swap `9252 -> 9251 MiB`, disk `/swapfile` `0 B`, soak RSS `+288 KiB`, soak PSS `+288 KiB`, `0` stray processes.
- **Xvfb Multi-Res App RSS & Live Observatory Probe:** `1280x720` (`420.9 MiB` RSS, map `135 ms`), `1366x768` (`425.8 MiB` RSS, map `141 ms`), `1920x1080` (`459.9 MiB` RSS, map `136 ms`), `2560x1600` (`521.1 MiB` RSS, map `144 ms`). Live packaged AppImage Observatory `/proc` probe: `ai-orchestra-tauri` `180.0 MiB RSS / 91.8 MiB PSS`, `WebKitWebProcess` `219.5 MiB RSS / 169.0 MiB PSS`, total (3 procs) `467.5 MiB RSS / 298.1 MiB PSS`.
- **Packaged AppImages & Verification Archive:**
  - Latest `v2.0.0-alpha.2` (`963fde6`): `/tmp/orchestra-next-appimage/AI-Orchestra-Next-2.0.0-alpha.2-x86_64.AppImage` (`7.1 MiB`, `7,494,136` bytes, SHA-256 `ce6c25299c9daec4872d0dfaae4c35151a8b5f3b5c9b4b15ca26c795a1342da5`, manifest `/tmp/orchestra-next-appimage/BUILD-MANIFEST-2.0.0-alpha.2.txt`)
  - Alpha 1 preserved rollback: `/tmp/orchestra-next-appimage/AI-Orchestra-Next-2.0-alpha-x86_64.AppImage` (`6.6 MiB`, `6,920,696` bytes, SHA-256 `d56f147a6bc650cc564437457b5b9651e001cfa616cf90b993dc879dea8d7c87`)
  - Fallback `egui`: `/tmp/orchestra-appimage/AI-Orchestra-2.0-alpha-x86_64.AppImage` (`7.4 MiB`, `7,694,840` bytes, SHA-256 `599ea2eedd6df087fae82bb783f66934df92c9592ef377c3a9249def2a2041e4`)
  - Section 32 Archive: `/home/rd/Downloads/ORCHESTRA-CONTINUUM-PHASE3-VERIFICATION.zip` (+ `.sha256`)
