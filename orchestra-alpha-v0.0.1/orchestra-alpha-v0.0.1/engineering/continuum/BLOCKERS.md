# Active Blockers & Verified Offline Constraints

## Hardware, Environment & Scope Blockers
- **Physical 60Hz/120Hz GPU frame timing (`CONT-34`):** Cannot be measured under Xvfb software rendering (`LIBGL_ALWAYS_SOFTWARE=1`); hardware display measurement requires an interactive local display session.
- **RTX 5080 / RTX Spark physical benchmarks:** Host is Intel i5-1235U + Iris Xe (`0x8086:0x46a8`); discrete/unified high-VRAM profiles remain explicitly labelled `Simulated`.
- **Damaged Btrfs (`/mnt/btrfs-top/...`, `ENV-17-01`):** `corruption_errs=1817` on `/dev/nvme0n1p2`; preserved strictly read-only, never repaired or used for builds (active development in `/tmp/orchestra-work`).
- **Additional model downloads / paid cloud APIs (`CONT-35`):** Deferred unless explicitly approved; only pre-cached `qwen2.5:0.5b` (`397 MB`, `/tmp/ollama-models`) used.

## Verified Offline Dependency Absences (Disclosed Honestly, Never Stubbed)
- **`svelte-check`:** Absent from `desktop-next/node_modules` and `~/.npm/_cacache`. Svelte 5 compilation is verified via `vite build` + `tsc --noEmit` + `vitest run`.
- **`monaco-editor@0.56.0` (`CONT-22`):** `monaco-editor-0.56.0.tgz` (`18.2 MB` compressed, `97.9 MB` uncompressed across 1,909 files) is cached in `~/.npm/_cacache`, but its exact dependency `dompurify@3.4.8` is absent from `~/.npm/_cacache` (only `3.4.14` cached; `node_modules` uses `dompurify@3.2.x` and `marked@15.0.12`), so offline install fails exact resolution and would bloat `/tmp` tmpfs and the embedded Tauri `dist/` bundle (`1.3 MiB` -> ~10+ MiB). Forge keeps its responsive built-in accessible line-numbered code/diff editor and discloses this honestly.
- **`@xterm/xterm` & `portable-pty` (`CONT-23`):** Absent from offline npm and `/tmp/cargo` caches; PTY terminal remains detached in Forge with honest footer status.
- **`bits-ui` & `shiki`:** Absent from offline npm cache; UI uses native accessible Svelte 5 + Tailwind 4 + Lucide primitives.
- **`@playwright/test` / Chromium binary (`CONT-09`):** Absent from offline caches; GUI/E2E verification runs natively against `ai-orchestra-tauri` in isolated Xvfb (`qa_gui.sh`, `qa_gui_functional.sh`, `test_appimage.sh`).
- **`whisper-rs` / `kokoro` (`CONT-29`):** Absent from `/tmp/cargo` & model caches; `echo.rs` capability matrix remains opt-in & disabled by default with zero downloads.
- **`pdfium` / OCR models (`CONT-30`):** Absent from `/tmp/cargo` & model caches; `lens.rs` supports UTF-8 text (`txt`, `md`, `json`, `csv`) quarantine and honestly reports `pdfium/ocr models not bundled offline` for binary PDF/images.
- **`fastembed`:** Absent from `/tmp/cargo` cache; VEX relies on local SQLite FTS5 (`bm25` + `porter unicode61`) rather than uncached embedding crates.

## Gate 1 Resolution
- **`cargo fmt --check`**: Pass (34 fmt diffs across 12 files resolved via `cargo fmt`).
- **`cargo clippy --all-targets --locked --offline -D warnings`**: Pass (7 errors in rust-core and desktop-next/src-tauri/src/main.rs resolved: missing `.truncate(false)` on lock files, octal literal in test, excessive function arguments, `as_bytes` usage, `contains()` vs `iter().any()`, and `clippy::too_many_arguments` suppressions with `#[allow]`).
- **All 209 Rust core tests, 15 Tauri unit tests, 50 Vitest tests, and Vite build continue to pass.**
