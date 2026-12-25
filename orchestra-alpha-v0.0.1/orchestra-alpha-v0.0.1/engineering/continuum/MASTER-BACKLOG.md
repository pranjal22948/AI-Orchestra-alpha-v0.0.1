# Project Continuum Master Backlog (Phase I + Phase II, CONT-01 to CONT-36)

| ID | Priority | Track | Task | Status | Acceptance Criteria |
|---|---|---|---|---|---|
| CONT-01 | P0 | Core | Establish `engineering/continuum/` durable memory | Verified | All 12 control files committed (`af9a21c`) |
| CONT-02 | P0 | Security | Harden Tauri IPC: real PID cancel, loopback Ollama URL, `list_models`, `get_audit_log` | Verified | Rust IPC tests PASS; `permissions_granted=false` enforced server-side |
| CONT-03 | P1 | Intel | Live `qwen2.5:0.5b` inference inside packaged Tauri AppImage + restart persistence | Verified | `Paris` (`1046 ms`, `2 tok`), signed audit log, `2 msg` survived kill/restart, `keep_alive:0` clean unload |
| CONT-04 | P1 | UI | Live Shield Audit Log tab in Security & discovered models in Chat | Verified | Live `shield-audit.jsonl` rows rendered; `qwen2.5:0.5b (installed)` auto-discovered |
| CONT-05 | P2 | Security | Security & negative-path verification (bounds, cyclic import, permission strip, loopback, symlink escape) | Verified | Vitest 16/16 + Rust IPC 5/5 PASS |
| CONT-06 | P2 | QA | Multi-resolution (`1280x720`, `1366x768` dark/light, `1920x1080`) + 30fps MP4 recording | Verified | Screenshots & 480-frame MP4 archived |
| CONT-07 | P3 | Release | Repack updated AppImage + `ORCHESTRA-CONTINUUM-VERIFICATION.zip` | Verified | Verified checksums + rollbacks preserved |
| CONT-08 | P1 | Track A | Forge Developer workspace: scoped file tabs, search, line-numbered preview, live Git status & diff IPC | Verified | Root-canonicalized read-only IPC; traversal & symlink escape rejected; live-verified (`46a9f19`) |
| CONT-09 | P2 | Track H | Separate Playwright browser E2E suite | Deferred | Requires Chromium binary (~300 MB) in `/tmp`; deferred while prioritizing native Tauri AppImage QA |
| CONT-10 | P2 | Track F | Vault synthetic-credential lease/revocation/replay-protection module & unit tests | Verified | Synthetic credentials only; raw secrets never exposed to models/UI; expiry & replay tested |
| CONT-11 | P1 | Track D | User-created branching workflow execution E2E inside packaged AppImage | Verified | 5-node 2-branch parallel DAG executed via `orchestra-core workflow-run -` (`46a9f19`) |
| CONT-12 | P1 | Track E | Real child-process cancellation test + in-app live `rAF` Frame Probe in Observatory | Verified | Rust test proves 0 orphans; Observatory `rAF` probe live (`124 samples`, median `16.00 ms`) |
| CONT-13 | P2 | Track D | Atlas live provenance integration (installed models + conversations + Shield audit nodes) | Verified | Observed live records merged into Graphology Canvas2D graph without fabricated edges (`46a9f19`) |
| CONT-14 | P2 | Track C | Compute live model library table (real `list_models()` discovery + AIE stacked allocation) | Verified | Installed models table populated live & clickable into AIE planner (`46a9f19`) |
| CONT-15 | P1 | Track C | True incremental token streaming over Tauri events (`chat-token`) | Verified | `ollama-stream` -> `chat-token` -> `rAF` Chat bubble: `11, 13, 17` (`1197 ms`, `23 tok`, `9278203`) |
| CONT-16 | P1 | Track A | Forge live `git ls-files` explorer + colorized unified Git diff viewer | Verified | Real repo file listing (capped 200), colorized `+`/`-`/`@@` diffs, zero write exposure |
| CONT-17 | P2 | Track B | VEX verified experience & Chronicle live IPC + searchable Knowledge sub-tab | Verified | Scoped read-only Chronicle decisions/checkpoints + VEX records searchable & linked to Atlas |
| CONT-18 | P2 | Track B | Memory Fabric L1–L4 storage breakdown & SQLite FTS5 experience search | Planned | Real SQLite FTS5 query integration + export/recovery verification |
| CONT-19 | P2 | Track C | Agents / Nexus observable status (shared models, audit trail, First Ideology slots) | Verified | Live `qwen2.5:0.5b`, audit count, `0 / 2` slots, zero fake thoughts (`9278203`) |
| CONT-20 | P1 | Track E | Observatory real Linux CPU% (`/proc/stat`), Disk Free (GiB), & CPU thread telemetry | Verified | Dedicated CPU (%) chart + Disk/Threads cards; zero mixed units or fabricated sensors |
| CONT-21 | P2 | Track D | Automation localStorage workflow persistence across restart + Reset Default | Verified | User-edited DAG survives AppImage kill/restart; `permissions_granted=false` on restore |
| CONT-22 | P3 | Track A | Forge lazy Monaco Editor & Shield-approved write preview workflow | Planned | Local bundled Monaco workers; explicit Shield approval before any file write |
| CONT-23 | P3 | Track A | Scoped native PTY (`portable-pty`) + `xterm.js` opt-in terminal | Planned | Shield-authorized PTY session only; zero generic shell bridge |
| CONT-24 | P3 | Track C | Live GGUF metadata inspection wired into Compute AIE planner | Planned | Bounded GGUF header read via `orchestra-core`; real tensor/context fit estimates |
| CONT-25 | P4 | Track E | Interactive workload frame-time profiling (during streaming, drag, zoom, scroll) | Planned | Record median/P95/P99 during active workloads; distinguish rAF proxy from GPU presentation |
| CONT-26 | P4 | Track F | Sentinel read-only diagnostics & scoped permission lease UI in Security | Planned | Read-only host health + interactive lease expiration/revocation tests |
| CONT-27 | P4 | Track F | OS-level isolation evaluation (Bubblewrap / rootless container probe) | Planned | Strict Mode remains disabled until full execution-path enforcement is proven |
| CONT-28 | P4 | Track F | KeePassXC / OS keychain adapter design (synthetic credentials only) | Planned | Established storage interface only; no custom crypto; no real credential migration |
| CONT-29 | P5 | Track G | Echo opt-in voice foundation (`whisper.cpp` / `kokoro` feasibility & hardware matrix) | Planned | Disabled by default; explicit approval before any model downloads |
| CONT-30 | P5 | Track G | Lens sandboxed document/attachment preview foundation (`docling` evaluation) | Planned | Local extraction only; no continuous screen capture |
| CONT-31 | P4 | Track H | Repeated-operation memory growth & stability soak test (bounded 20 iterations) | Planned | Measure RSS/PSS delta across repeated chat/workflow/graph cycles |
| CONT-32 | P5 | Track H | Live mid-stream Chat cancellation E2E test inside packaged AppImage | Planned | Click Stop mid-stream; confirm partial output preserved & 0 orphan processes |
| CONT-33 | P5 | Track D | Mouse-driven Automation node creation, drag-to-connect, and undo/redo Xvfb E2E | Planned | Build custom graph via pointer events and verify exact backend output |
| CONT-34 | P6 | Track E | Hardware GPU 60Hz/120Hz presentation timing on non-Xvfb display | Blocked | Requires interactive hardware display session outside software Xvfb |
| CONT-35 | P5 | Track C | Authorized cloud-local hybrid supervision & Relay handoff E2E | Blocked | Requires authorized cloud provider credentials without paid-tier surprises |
| CONT-36 | P3 | Track I | Internal Release Candidate (`v2.0.0-alpha.2`) AppImage + full Continuum Phase II provenance bundle | Verified | All verified Phase II features packed, tested, checksummed; rollback preserved |
