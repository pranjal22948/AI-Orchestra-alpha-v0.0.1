# Project Continuum Master Backlog (Full Roadmap CONT-01 to CONT-26)

| ID | Priority | Task | Status | Acceptance Criteria |
|---|---|---|---|---|
| CONT-01 | P0 | Establish `engineering/continuum/` durable memory | Verified | All 12 control files committed (`af9a21c`) |
| CONT-02 | P0 | Harden Tauri IPC: real PID cancel, loopback Ollama URL, `list_models`, `get_audit_log` | Verified | Rust IPC tests PASS; `permissions_granted=false` enforced server-side |
| CONT-03 | P1 | Live `qwen2.5:0.5b` inference inside packaged Tauri AppImage + restart persistence | Verified | `Paris` (`1046 ms`, `2 tok`), signed audit log, `2 msg` survived kill/restart, `keep_alive:0` clean unload |
| CONT-04 | P1 | Live Shield Audit Log tab in Security & discovered models in Chat | Verified | Live `shield-audit.jsonl` rows rendered; `qwen2.5:0.5b (installed)` auto-discovered |
| CONT-05 | P2 | Security & negative-path verification (bounds, cyclic import, permission strip, loopback, symlink escape) | Verified | Vitest 16/16 + Rust IPC 5/5 PASS |
| CONT-06 | P2 | Multi-resolution (`1280x720`, `1366x768` dark/light, `1920x1080`) + 30fps MP4 recording | Verified | Screenshots & 480-frame MP4 archived |
| CONT-07 | P3 | Repack updated `6.6 MiB` AppImage + `ORCHESTRA-CONTINUUM-VERIFICATION.zip` | Verified | Verified checksums + rollbacks preserved |
| CONT-08 | P1 | Forge Developer workspace: scoped file tabs, search, line-numbered preview, live Git status & diff IPC | Verified | Root-canonicalized read-only IPC; traversal & symlink escape rejected by test; Forge UI live-verified |
| CONT-09 | P2 | Separate Playwright browser E2E suite | Deferred | Requires Chromium binary (~300 MB) in `/tmp`; deferred while prioritizing native Tauri AppImage QA |
| CONT-10 | P3 | Vault KeePassXC / OS keychain synthetic-credential design & mock tests | Ready | Synthetic credentials only; zero raw secrets in frontend state |
| CONT-11 | P1 | User-created branching workflow execution E2E inside packaged AppImage | Verified | 1 trigger -> 2 parallel branches executed via `orchestra-core workflow-run -` with verified per-node results |
| CONT-12 | P1 | Real child-process cancellation test + in-app live `rAF` Frame Probe in Observatory | Verified | Rust test proves child termination with 0 orphans; Observatory runs `measureFrames()` live in WebKitGTK |
| CONT-13 | P2 | Atlas live provenance integration (installed models + conversations + Shield audit nodes) | Verified | Observed live records merged into Graphology Canvas2D graph without fabricated edges |
| CONT-14 | P2 | Compute live model library table (real `list_models()` discovery + AIE stacked allocation) | Verified | Installed models table populated live & linked to AIE planner without duplicates |
| CONT-15 | P3 | True incremental token streaming over Tauri events (`chat-token`) & live in-flight cancel E2E | Verified | Stream chunks per animation frame from `orchestra-core`; cancel terminates active `ollama-chat` |
| CONT-16 | P3 | Forge lazy Monaco Editor & reviewable Shield-gated edit workflow | Planned | Local bundled workers; writes gated by Shield approval |
| CONT-17 | P4 | VEX SQLite FTS experience retrieval & provenance viewer | Planned | Scoped read-only VEX search; zero cross-project leakage |
| CONT-18 | P4 | Memory Fabric L1–L4 & Chronicle persistent checkpoints viewer | Planned | Real storage metrics + decision/experiment history timeline |
| CONT-19 | P4 | Agents / Nexus real task timeline & OpenCode/OpenClaw adapter status | Verified | Observable task/stage/budget tracking; no fabricated thoughts |
| CONT-20 | P4 | Observatory Pulse expanded CPU / storage / token throughput metrics | Planned | Real sampled CPU/disk/inference speed; zero fabricated sensors |
| CONT-21 | P5 | Sentinel read-only diagnostics & mock privileged-helper review | Planned | Read-only system health; no unrestricted elevation |
| CONT-22 | P5 | Scoped native PTY (`portable-pty`) + `xterm.js` opt-in terminal | Planned | Shield-authorized PTY session only; zero generic shell bridge |
| CONT-23 | P5 | Echo voice / Whisper / Kokoro feasibility & push-to-talk design | Planned | Disabled by default; no continuous mic recording or unapproved model downloads |
| CONT-24 | P5 | Lens document / attachment analysis & preview pipeline | Planned | Sandboxed local extraction; no automatic screen capture |
| CONT-25 | P6 | Hardware GPU 60Hz/120Hz presentation timing & stress stability QA | Blocked | Requires interactive non-Xvfb hardware display session |
| CONT-26 | P7 | Internal Release Candidate (`v2.0.0-alpha.2`) AppImage + full verification manifest | Planned | All P0–P3 verified, zero open critical defects, complete checksum & provenance bundle |
