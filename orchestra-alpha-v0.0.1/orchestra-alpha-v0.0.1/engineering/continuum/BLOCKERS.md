# Active Blockers & Constraints

- **Physical 60Hz/120Hz GPU frame timing:** Cannot be measured under Xvfb software rendering (`LIBGL_ALWAYS_SOFTWARE=1`); hardware display measurement requires interactive local session.
- **RTX 5080 / RTX Spark physical benchmarks:** Host is Intel i5-1235U + Iris Xe (`0x8086:0x46a8`); discrete/unified high-VRAM profiles remain explicitly labelled `Simulated`.
- **Damaged Btrfs (`/mnt/btrfs-top/...`):** `corruption_errs=1817`; preserved read-only, never repaired or used for builds.
- **Additional model downloads / paid cloud APIs:** Deferred unless explicitly approved.
