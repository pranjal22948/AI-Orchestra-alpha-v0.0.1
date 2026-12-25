# Current Engineering State

- **Branch:** `orchestra-2.0-dev`
- **Latest Packaged Next AppImage:** `/tmp/orchestra-next-appimage/AI-Orchestra-Next-2.0-alpha-x86_64.AppImage` (`6.6 MiB`, `SHA-256: 6b1b54578e3bfaa672c578920a1e01e7d70d986074a182895dd2a42ab081b93a`)
- **Rollback AppImages Preserved:**
  - `/tmp/orchestra-next-appimage/AI-Orchestra-Next-2.0-alpha-x86_64.AppImage.prev`
  - `/tmp/orchestra-appimage/AI-Orchestra-2.0-alpha-x86_64.AppImage` (`egui`, `7.4 MiB`)
- **Verified Live Capabilities inside Packaged Tauri 2 AppImage:**
  - **Chat:** Deterministic `42 * 13 -> 546` (`2 ms`, `0 tok`, verified) + Live `qwen2.5:0.5b -> Paris` (`1046 ms`, `2 tok`) + restart persistence (`2 msg`) + clean `keep_alive: 0` unload
  - **Forge (Developer):** Root-canonicalized read-only `forge_git_status`, `forge_git_diff`, `forge_read_file` (128 KiB cap), multi-file tabs, filter, line numbers, live `orchestra-2.0-dev` Git status
  - **Automation:** 5-node 2-branch parallel DAG (`Branch A: Uppercase -> AI ORCHESTRA 2.1`, `Branch B: Char Count -> 16`, `0 AI tokens`) + clean toolbar fit at `1366x768`
  - **Atlas:** Canvas2D Graphology merging live observed Ollama models, Shield audit chain, and user-session conversations
  - **Compute:** Live Discovered Local Models table clickable into stacked ECharts AIE Hardware Cap vs Model Plan bar
  - **Observatory:** Separate RAM (%) & Swap (GiB) charts + live 2s WebKitGTK rAF Frame Probe (`samples: 124 · median: 16.00 ms · P95: 17.00 ms · P99: 17.00 ms · est. missed: 1`)
  - **Security:** Live signed `shield-audit.jsonl` Audit Log tab + 5/5 Tauri IPC Rust security tests (traversal, symlink escape, loopback-only Ollama, `permissions_granted=false`, real PID termination)
