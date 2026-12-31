# AI Orchestra — Project Continuum Mission

Deliver AI Orchestra Next (`desktop-next/`: Tauri 2 + Svelte 5 + TypeScript + Tailwind 4 + Lucide + Svelte Flow + Graphology/Canvas2D + ECharts + DOMPurify/Marked) backed by the authoritative Rust `orchestra-core` (Governor, Shield, VEX, AIE, Memory Fabric, Automation, Ollama/llama.cpp adapters) while preserving `desktop/` (`egui`) and its `7.4 MiB` AppImage as rollback.

## Non-Negotiable Constraints
- Repository: `https://github.com/pranjal22948/AI-Orchestra-alpha-v0.0.1`, branch `orchestra-2.0-dev` (normal non-force push only; never merge into `main`).
- Host safety: CachyOS i5-1235U, 16 GiB RAM, Intel Iris Xe, damaged Btrfs (`corruption_errs=1817` baseline — read-only forensic evidence, never repair/scrub/balance).
- Maintain >= 4 GiB available RAM, 0 B disk `/swapfile`, bounded `/tmp` tmpfs, 1–2 Cargo jobs for heavy builds.
- No system-wide installs, privileged maintenance, reboots, Hyprland interference, or unapproved large downloads/paid APIs.
- Honest classification only: never label blocked, simulated, or mock results as live-verified.
