# Completed & Verified Tasks

- `842b771`: Initial `desktop-next/` scaffold (Tauri 2, Svelte 5, Vite 6, Tailwind 4, Lucide, Svelte Flow, Graphology, ECharts, DOMPurify/Marked, Vitest 4/4).
- `9778f20`: Lazy workspace code-splitting (`dist/` `1.6M -> 1.2M`), tree-shaken `echarts/core`, 0 Svelte warnings.
- `705e796`: Chat Pinned/Recent grouping, inline rename, expandable details; Automation DAG validation (`workflow.ts`, 6 tests), bounded Undo/Redo, JSON import (`permissions_granted=false`), edge deletion.
- `d4e798e`: First native Tauri 2 compilation (`tauri 2.11.6`, `webkit2gtk-4.1 2.54.6`), Xvfb QA fixes (`hardware` JSON schema mapping, dark-mode `<select>` `color-scheme`, dark MiniMap).
- `77b2c74`: Operation-specific deterministic RAM admission in `rust-core/src/governor.rs` (`512 MiB` OOM floor vs `6144 MiB` model reserve) + regression test; Canvas2D Graphology Atlas renderer (`172.6 kB -> 83.9 kB`); `228px` Automation nodes; stacked Compute bar; dual Observatory charts; release Tauri (`9.2 MiB`) Xvfb E2E `Compute 42 * 13 -> 546` (`0 tok`, verified).
- `0c6d9cf`: Home/Security/Settings refinement + `scripts/build_next_appimage.sh` producing `6.6 MiB` `AI-Orchestra-Next-2.0-alpha-x86_64.AppImage`, verified at `1920x1080` & `1366x768` dark/light.
- `b3dc2ce`: Project Fluidity semantic motion tokens (`80–320ms`), `full/balanced/reduced/off` + `prefers-reduced-motion`, `frame-probe.ts` + `motion.test.ts` (Vitest 13/13), CommandPalette arrow nav, Automation floating status pill, 16s 30fps Xvfb MP4 recording, true PSS `259.2 MiB`.
