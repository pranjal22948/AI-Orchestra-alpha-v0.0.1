# Architecture Decisions

- **DEC-01:** Tauri 2 + Svelte 5 (`desktop-next/`) is the primary UI; `egui` (`desktop/`) preserved as `7.4 MiB` fallback AppImage.
- **DEC-02:** Rust `orchestra-core` remains authoritative for Governor admission, Shield policy/audit, Vault lease enforcement, and workflow validation; Tauri IPC exposes narrow typed commands only (zero generic `execute_shell` or arbitrary fs commands).
- **DEC-03:** Atlas uses Graphology + Canvas2D renderer for guaranteed visibility under both software Xvfb and GPU displays.
- **DEC-04:** Deterministic arithmetic uses a `512 MiB` OOM floor while model workloads retain the `6144 MiB` reserve floor.
- **DEC-05:** Local Ollama endpoints passed via env/IPC are strictly validated to loopback (`127.0.0.1` / `localhost` / `[::1]`) with no embedded userinfo/credentials.
- **DEC-06:** All subprocess and filesystem/SQLite Tauri commands use `async fn` + `tauri::async_runtime::spawn_blocking` so GTK/WebKit never stalls during live `ollama-stream` generation or mid-stream `cancel_request`.
- **DEC-07:** Shield-gated Forge writes/stages/commits require single-use scoped approvals bound to `(action, resource, scope, content_sha256, nonce, token_hash)` with `requester_id != approver_id`; raw `approval_token` remains in Tauri backend memory (`ApprovalTokens`) and is never exposed to frontend JS.
- **DEC-08:** Synthetic Vault leases are enforced in Rust (`$ORCHESTRA_DATA_ROOT/Vault/vault-state.json`, `fs2`-locked) for native Tauri runs, while `BrowserVaultFallback` remains isolated to standalone browser previews.
- **DEC-09:** Sentinel `strict_sandbox_mode` remains explicitly `false` until full execution-path OS isolation (beyond `bwrap` availability probing) is enforced on all child runners.
- **DEC-10:** Offline cache absences (`svelte-check`, `monaco-editor` unlinked in `node_modules`, `@xterm/xterm`, `portable-pty`, `bits-ui`, Playwright Chromium, `whisper-rs`, `pdfium`, `fastembed`) are documented honestly in `BLOCKERS.md` and UI state rather than fabricated.
