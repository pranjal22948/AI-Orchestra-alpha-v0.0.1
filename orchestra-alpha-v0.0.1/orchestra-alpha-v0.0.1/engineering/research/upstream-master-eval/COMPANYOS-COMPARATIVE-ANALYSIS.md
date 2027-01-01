# Orchestra V18.2 vs. FounderOS vs. CompanyOS — Comparative Audit

## 1. Repository Identity Verification
- **FounderOS:** `https://github.com/Bennettxai/FounderOS` @ `f44c33b` (Apache-2.0 + MIT Paradev + Proprietary Glass).
- **CompanyOS:** `https://github.com/kortix-ai/CompanyOS` @ `5ed444a1` (Kortix monorepo, `22,540` files, **Elastic License 2.0 — ELv2**). No alternative OSI-licensed `CompanyOS` repository matches the requested multi-agent company OS; ELv2 is source-available, NOT OSI open-source, and prohibits copying into Apache-2.0 projects without separate commercial permission.

## 2. Capability Comparison (Actual Code, Not Marketing)

| Capability | Orchestra V18.2 (`f167d27`) | FounderOS (`f44c33b`) | CompanyOS (`5ed444a1`) | Best Choice for Orchestra |
| :--- | :--- | :--- | :--- | :--- |
| **Hierarchical Governance & Security** | Level 0 Rust Governor (`4 GiB` floor) + Cedar + YARA-X + Wasmtime + `STRICT_OFFLINE` | Go RBAC + MIT Paradev env strip | TypeScript sandbox server + cloud billing/Stripe | **KEEP_ORCHESTRA** (+ port MIT env strip) |
| **Multi-Brain & Specialist Delegation** | OPIC (`1.5b`) + Strategic (`3b`) + 8 Specialist Departments + Kahn DAG + `VERIFY-01..04` | Go `internal/agents/orchestration*.go` | `apps/kortix-sandbox-agent-server/src/harness/pi/runtime.ts` | **KEEP_ORCHESTRA** (strictest verification & local-first) |
| **Shared Organizational Memory** | Unified SQLite + WAL + FTS5 + `sqlite-vec` + Loro + Scoped MCP Gateway (`9/9` tools) | Postgres + Elixir `OptimalEngine` | `apps/capture/src/memory/` (Rust, ELv2) + cloud DB | **KEEP_ORCHESTRA** (+ "One Graph, Four Views" UX) |
| **Draggable Windows & Project Canvases** | Fixed tabs + 3D Neural Graph | `contracts/canvas/*.json` + `space-model.ts` + `TileFrame.tsx` + `ConductorDock.tsx` (Apache-2.0) | Electron + React web workspace (ELv2) | **PORT_TO_SVELTE from FounderOS (Apache-2.0)** |
| **Integrated Split-Pane Terminal** | Forge tools only | MIT Paradev `panes/core/` (`62/62` tests pass!) + `env.ts` | Electron sandbox terminal (ELv2) | **REUSE_DIRECTLY (MIT Paradev)** |
| **Token & Resource Monitoring** | `Observatory.svelte` + `ohic.rs` `ModelCallTrace` | `web/src/modules/burn/model.ts` + `usage/` | Stripe billing & usage ledger (ELv2) | **ADAPT FounderOS burn math** |
| **Packaging & RAM Footprint** | `19 MiB` Tauri AppImage + `14 MiB` Android 16-KiB APK | Heavy Electron + Go + Postgres + Redis + Elixir | Heavy Electron + Bun/Node + Docker + cloud infra | **KEEP_ORCHESTRA** |

## 3. Final CompanyOS Verdict: **REJECT (License + Architecture)**
Zero source code from `kortix-ai/CompanyOS` may be copied into Orchestra due to **Elastic License 2.0 (ELv2)** incompatibility and its cloud/Electron/Stripe SaaS architecture.
