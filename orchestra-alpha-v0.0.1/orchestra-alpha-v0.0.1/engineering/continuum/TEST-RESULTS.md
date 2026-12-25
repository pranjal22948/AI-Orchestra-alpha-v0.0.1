# Verified Test Results Ledger (as of b3dc2ce)

| Suite | Scope | Result | Classification |
|---|---|---|---|
| `tsc --noEmit` | `desktop-next` TypeScript | PASS (0 errors) | Static check |
| `vitest run` | `core.test.ts` (4), `workflow.test.ts` (6), `motion.test.ts` (3) | 13/13 PASS | Unit |
| `vite build` | Production bundle + Svelte compiler | PASS (0 warnings) | Build |
| `cargo test` (`rust-core`) | `governor::tests::deterministic_uses_bounded_ram_floor_while_model_keeps_reserve` | PASS | Unit |
| Packaged AppImage Xvfb (`1920x1080` & `1366x768`) | `APPIMAGE_EXTRACT_AND_RUN=1`, bundled `orchestra-core`, `Compute 42*13 -> 546`, Automation 4-node DAG, Atlas, Compute, Observatory, Settings dark/light | PASS | Native GUI E2E |
| Isolated Xvfb MP4 recording | `fluidity-motion-1366x768.mp4` (`16.0s`, `30 fps`, `480 frames`, `2.0M`) | PASS | Motion evidence |
