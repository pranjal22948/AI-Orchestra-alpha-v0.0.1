# Architecture Decisions

- **DEC-01:** Tauri 2 + Svelte 5 (`desktop-next/`) is the primary UI; `egui` (`desktop/`) preserved as `7.4 MiB` fallback AppImage.
- **DEC-02:** Rust `orchestra-core` remains authoritative for Governor admission, Shield policy/audit, and workflow validation; Tauri IPC exposes narrow typed commands only (zero generic `execute_shell` or arbitrary fs commands).
- **DEC-03:** Atlas uses Graphology + Canvas2D renderer for guaranteed visibility under both software Xvfb and GPU displays (`83.9 kB` chunk).
- **DEC-04:** Deterministic arithmetic uses a `512 MiB` OOM floor while model workloads retain the `6144 MiB` reserve floor.
- **DEC-05:** Local Ollama endpoints passed via env/IPC are strictly validated to loopback (`127.0.0.1` / `localhost` / `[::1]`).
