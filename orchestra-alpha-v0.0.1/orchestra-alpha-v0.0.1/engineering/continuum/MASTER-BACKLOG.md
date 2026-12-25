# Project Continuum Master Backlog

| ID | Priority | Task | Status | Acceptance Criteria |
|---|---|---|---|---|
| CONT-01 | P0 | Establish `engineering/continuum/` durable memory | In progress | All 12 control files committed on `orchestra-2.0-dev` |
| CONT-02 | P0 | Harden Tauri IPC: real child-process cancel, loopback-only Ollama URL, live Shield audit & model list commands | Ready | `cancel_request` kills tracked PID; `list_models` & `get_audit_log` typed & bounded; `execute_workflow` forces `permissions_granted=false` |
| CONT-03 | P1 | Verify live `qwen2.5:0.5b` inference end-to-end inside packaged Tauri 2 AppImage + restart persistence | Ready | Isolated Ollama `127.0.0.1:11435` -> Tauri -> Shield -> `Paris` + token count + screenshot + clean `keep_alive:0` unload |
| CONT-04 | P1 | Wire live Shield audit log in `Security.svelte` and live model discovery in `Chat.svelte` / `Compute.svelte` | Ready | Real JSONL audit rows rendered in Security tab; discovered Ollama models shown in picker |
| CONT-05 | P2 | Security & negative-path verification (malicious Markdown XSS, malformed/cyclic workflow import, permission-flag tampering, cancellation) | Ready | Automated Vitest + Rust + native Xvfb evidence; zero XSS, zero permission escalation, zero orphan processes |
| CONT-06 | P2 | Multi-resolution (`1280x720`, `1366x768`, `1920x1080`) & mouse-driven branching workflow E2E in packaged AppImage | Ready | Screenshots at all 3 resolutions + branching workflow execution verified |
| CONT-07 | P3 | Repack updated `AI-Orchestra-Next-2.0-alpha-x86_64.AppImage` + `ORCHESTRA-CONTINUUM-VERIFICATION.zip` | Ready | Updated AppImage, SHA-256 manifest, screenshots, live AI evidence, updated `NEXT-SESSION.md` |
| CONT-08 | P4 | Interactive Forge Developer workspace (lazy Monaco + scoped read-only preview + Shield-gated Git status) | Planned | Lazy Monaco chunk; zero arbitrary fs writes; disposable repo QA |
| CONT-09 | P5 | Playwright browser E2E suite (separate from native Tauri tests) | Deferred | Requires ~300 MB Chromium binary download when `/tmp` headroom allows |
| CONT-10 | P6 | Vault KeePassXC / OS keychain synthetic-credential integration | Planned | Synthetic credentials only; no raw secrets in frontend state |
