# Current Engineering State

- **Branch:** `orchestra-2.0-dev`
- **Latest Packaged Next AppImage:** `/tmp/orchestra-next-appimage/AI-Orchestra-Next-2.0-alpha-x86_64.AppImage` (`6.6 MiB`, `SHA-256: 9784368bea735d25e09267ff5ccb9517e56c4a3bd9e198a869bcf641ac94727c`)
- **Rollback AppImages Preserved:**
  - `/tmp/orchestra-next-appimage/AI-Orchestra-Next-2.0-alpha-x86_64.AppImage.prev`
  - `/tmp/orchestra-appimage/AI-Orchestra-2.0-alpha-x86_64.AppImage` (`egui`, `7.4 MiB`)
- **Verified Live Pipelines inside Packaged Tauri 2 AppImage:**
  - Deterministic Chat: `Compute 42 * 13` -> `546` (`2 ms`, `0 tok`, `verified (deterministic-recompute)`)
  - Live Local LLM: `qwen2.5:0.5b (installed)` via isolated `127.0.0.1:11435` -> `Paris` (`1046 ms`, `2 tok`, `unverified-local-llm`), signed `shield-audit.jsonl` entry rendered in Security UI, conversation persisted across kill/restart, clean `keep_alive: 0` unload
  - Automation 4-node DAG: `AI Orchestra 2.1` -> `AI ORCHESTRA 2.1` -> `16` -> `16` (`0 AI tokens`)
  - Multi-resolution verified: `1280x720`, `1366x768` (dark & light), `1920x1080`
