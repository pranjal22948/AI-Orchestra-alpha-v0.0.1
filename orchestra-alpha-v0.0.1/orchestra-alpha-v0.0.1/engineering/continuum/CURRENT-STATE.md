# Current Engineering State

- **Branch:** `orchestra-2.0-dev`
- **Latest Packaged Next AppImage:** `/tmp/orchestra-next-appimage/AI-Orchestra-Next-2.0-alpha-x86_64.AppImage` (`6.5 MiB`, `SHA-256: ee9346846fcf6052aa2ba2362eead09ac2df4ec688c729db1f48bf7d18ab01cc`)
- **Rollback AppImages Preserved:**
  - `/tmp/orchestra-next-appimage/AI-Orchestra-Next-2.0-alpha-x86_64.AppImage.prev`
  - `/tmp/orchestra-appimage/AI-Orchestra-2.0-alpha-x86_64.AppImage` (`egui`, `7.4 MiB`)
- **Verified Live Capabilities inside Packaged `6.5 MiB` Tauri 2 AppImage (14 Continuum Milestones Verified):**
  - **Chat (Deterministic + Streaming Local AI):** `42 * 13 -> 546` (`2 ms`, `0 tok`, verified); live `ollama-stream` via Tauri `chat-token` events ( -> `"The three prime numbers after 10 are 11, 13, and 17."` in `1197 ms`, `23 tok`); restart persistence (`2 msg`); clean `keep_alive: 0` unload.
  - **Agents & Nexus:** Live discovered models (`qwen2.5:0.5b`), live Shield audit count (`1 events`), First Ideology `0 / 2` slot status.
  - **Forge (Developer):** Root-canonicalized read-only `forge_git_status`, `forge_git_diff`, `forge_read_file`, tabs, filter, line numbers, Source/Diff toggle.
  - **Automation:** 5-node 2-branch parallel DAG (`AI ORCHESTRA 2.1` + `16`, `0 AI tokens`), compact toolbar fitting `1366x768`.
  - **Atlas:** Canvas2D Graphology merging live observed Ollama models, Shield audit chain, and user-session conversations.
  - **Compute:** Single Discovered Local Models table clickable into stacked ECharts AIE Hardware Cap vs Model Plan bar.
  - **Observatory:** Dual separate-unit charts + live 2s WebKitGTK rAF Frame Probe (`samples: 124 · median: 16.00 ms · P95/P99: 17.00 ms · est. missed: 1`).
  - **Security:** Live signed `shield-audit.jsonl` Audit Log tab + 5/5 Tauri IPC Rust security tests (path traversal, symlink escape, loopback-only Ollama, `permissions_granted=false`, real PID termination).
