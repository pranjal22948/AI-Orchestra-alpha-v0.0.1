# Orchestra Workspace OS — Target Design Specification (Post-V18.2)

## 1. Vision
Evolve Orchestra Desktop (`desktop-next`, Tauri 2 + Svelte 5 + Rust Core) into an optional **Spatial Workspace OS** mode alongside Simple and Professional modes — giving the owner customizable, GPU-accelerated, draggable, resizable, persistent project canvases for **Chat, Live OHIC Agents, Integrated Terminals, Research, 3D Neural Memory, Computers/Peers, Token Burn Observatory, and JARVIS Mission Control** — with **zero Electron, zero React, zero Postgres/Redis/Elixir, and zero proprietary FounderOS Glass code**.

## 2. Architecture & Data Ownership (Preserving Orchestra's Single-Binary Design)
```
Tauri 2 Native Shell (Rust, WebKitGTK GPU-accelerated)
  └── Svelte 5 Workspace OS Renderer (Apache-2.0 V17.5 optical liquid-glass)
        ├── SpaceCanvas.svelte (pan/zoom viewport, snap grid, 60 Hz RAF scheduler)
        ├── WindowFrame.svelte (draggable/resizable tile, z-order, minimize/maximize/snap)
        ├── SplitPaneHost.svelte (MIT Paradev pure-TS layout.ts port)
        ├── ConductorDock.svelte (floating bottom JARVIS + OPIC/OHIC omni-bar)
        └── 8 Native Window Kinds:
              1. chat_window      -> Existing Chat + OPIC/OHIC adaptive routing
              2. mission_topology -> Existing 3D Neural Knowledge Graph (4 views: Knowledge, Skills, Blueprint, Mission)
              3. agent_monitor    -> Real OHIC TaskDagNode + ModelCallTrace + Verification Council evidence
              4. terminal_window  -> Shield-gated Rust PTY + MIT Paradev split panes + env secret stripping
              5. research_window  -> Existing Web Intelligence + Defuddle + verified source citations
              6. memory_window    -> Existing OrchestraWiki SQLite/FTS5 + MCP Gateway scope controls
              7. compute_window   -> Local laptop + Pixel 10 + reserved RTX 5050/5090 + Model Residency A-F
              8. burn_observatory -> Real token burn heatmap + RAM/CPU/latency telemetry
  └── Narrow Typed Tauri IPC -> orchestra-core (Rust 1.89.0 + SQLite WAL)
        └── workspace_spaces table in existing SQLite DB (project-scoped persistent canvas JSON, <= 8 KiB/window)
```

## 3. Hard Safety & Performance Invariants
- **Window Cap & Memory Guard:** Level 0 Governor caps concurrent open live windows (default max `12` per space; max `4` active PTY terminals) to preserve `>= 4 GiB` available host RAM and `<= 220 MiB` WebKitGTK PSS.
- **No Software `backdrop-filter` Regression:** Window frames strictly use Orchestra V17.5's GPU-composited optical liquid-glass (`transform`/`translate3d` only) to preserve **~60 FPS** on Intel Iris Xe.
- **Shield-Gated Terminals:** Integrated terminal windows strip sensitive env vars (adapted from MIT Paradev `env.ts`), enforce workspace root scoping, require Shield approval for elevated commands, and respect `STRICT_OFFLINE` + Emergency Stop process-group kill.
- **Honest Runtime State:** Every agent window displays genuine V18.2 12-state execution statuses (`QUEUED`, `RUNNING`, `EXECUTED_UNVERIFIED`, `VERIFIED`, `FAILED`, `BLOCKED`, `SIMULATED_TEST_ONLY`) — never fabricated activity animations.
- **Zero-Regression Modes:** Simple mode remains clean, minimal consumer chat on startup; Workspace OS is an explicit switchable mode in Professional/Engineering workspaces.
