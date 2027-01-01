# Proposed Post-V18.2 Integration Backlog — Orchestra Workspace OS

**Precondition:** **DO NOT START** until V18.2's remaining multi-hour acceptance gates (complete 100-task Track A/B tournament + 60-minute continuous soak test) have passed and V18.2 is closed.

| Wave | Priority | Deliverable | Source / Pattern Basis | Estimated Effort | Verification Gate |
| :--- | :---: | :--- | :--- | :---: | :--- |
| **W1** | P1 | **Workspace Canvas Contracts & SQLite Persistence** (`workspace_spaces` schema, window caps `<= 12`, props `<= 8 KiB`, UUIDv7 IDs, `file://` embed block) | Adapted from Apache-2.0 `contracts/canvas/*.json` | Small | Rust unit tests + atomic reload across restart |
| **W2** | P1 | **Svelte 5 Spatial Window Manager & Persistent Project Canvases** (`SpaceCanvas.svelte`, `WindowFrame.svelte`, `CanvasPicker.svelte`, `ConductorDock.svelte`) | Pattern from Apache-2.0 `space-model.ts`, `TileFrame.tsx`, `ConductorDock.tsx` (written natively in Svelte 5 + V17.5 optical glass) | Medium | 60 FPS Intel Iris Xe GPU benchmark + Vitest layout tests + 0 software `backdrop-filter` |
| **W3** | P1 | **"One Graph, Four Views" Unified Projection** (`Knowledge`, `Skills`, `System Blueprint`, `Live Mission Topology`) inside `NeuralKnowledgePanel.svelte` | Pattern from `ARCHITECTURE.md §6` over existing `OrchestraWiki` + `ohic.rs` | Small | Live Tauri QA + 100K LOD `< 15 ms` preserved |
| **W4** | P2 | **Token Burn Heatmap & Model Cost Observatory** wired to real `ohic.rs` `ModelCallTrace` (`prompt_tokens`, `eval_tokens`, `duration_ms`) | Pattern from Apache-2.0 `web/src/modules/burn/model.ts` | Small | Vitest + real Ollama mission trace verification |
| **W5** | P2 | **Shield-Gated Integrated Split-Pane Terminal** (MIT Paradev `panes/core/layout.ts` + Rust PTY + MIT `env.ts` secret stripping + Emergency Stop kill) | Direct MIT port of `panes/core/layout.ts` + adapted `env.ts` | Medium | Adversarial env-leak test + Emergency Stop zero-orphan test |
| **W6** | P3 | **Machines & Distributed Peer Cards** (Local i5-1235U + Pixel 10 + reserved RTX 5050/5090 status) | UX pattern from `workspace/src/renderer/machines/` | Small | Hardware probe & `iroh` pairing status tests |
| **W7** | Defer | **Declarative User Module Builder** (`user_module` JSON widgets) | `contracts/canvas/props/user_module.json` | Defer to V19+ | Deferred until W1–W6 stabilize |
