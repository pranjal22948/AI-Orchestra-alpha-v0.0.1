# Orchestra Workspace OS — Unified Post-V18.2 Integration Plan

**Precondition:** Execute ONLY after V18.2's remaining multi-hour acceptance gates (complete 100-task Track A/B tournament + 60-minute continuous soak) pass.

## Unified Architecture Roadmap (Zero Competing Databases, Frameworks, or Security Systems)
1. **Spatial Workspace OS Shell (Svelte 5 + Tauri 2 + V17.5 Optical Glass):**
   - Adopt Apache-2.0 `contracts/canvas/*.json` invariants (`<= 12` windows/space, `<= 8 KiB` props, UUIDv7, zero `file://` embeds) persisted in Orchestra's existing SQLite DB (`workspace_spaces` table).
   - Port spatial canvas & draggable/resizable `WindowFrame.svelte` + floating `ConductorDock.svelte` (JARVIS + OPIC/OHIC omni-bar) natively in Svelte 5 (zero React, zero proprietary FounderOS Glass).
2. **Shield-Gated Integrated Split-Pane Terminal:**
   - **Reuse directly** MIT Paradev `web/src/modules/terminals/panes/core/{types,layout,utils}.ts` (`62/62` tests verified passing in `24 ms`).
   - **Port to Rust** MIT Paradev `env.ts` allowlist + secret-stripping denylist into `rust-core/src/sandbox.rs`, backed by Rust PTY + Emergency Stop process-group kill.
3. **"One Graph, Four Views" (`NeuralKnowledgePanel.svelte`):**
   - Project existing `OrchestraWiki` + `ohic.rs` `TopologyEvent` + `ModelCapabilityEntry` into 4 views: `Knowledge`, `Skills`, `System Blueprint`, `Live Mission Topology`.
4. **Improved OPIC, OHIC & Small-Model Workers:**
   - Port GBrain `folding.ts` context compaction + GStack `context-bill.ts` token accounting + Prime Agent `rlm_host.rs` context-variable handles into `rust-core/src/{context.rs, ohic.rs, tool_compiler.rs}`.
   - Use V18.2 Pareto strategy routing (`DIRECT` for simple/extraction, `DRAFT-REFINE-SYNTHESIZE` / `STRATEGIC-SEQUENTIAL` for complex reasoning, `FULL-HIERARCHICAL` only for multi-agent tool/memory missions).
5. **Controlled Offline LoRA Specialization (Optional Sidecar):**
   - Export ONLY Level 6 `VERIFIED` Orchestra trajectories as JSONL; train specialized `1.5B` OPIC / `3B` Strategic LoRA adapters via resident QLoRA on RTX 5050 (or optional Apache-2.0 **Soup CLI v0.78.0** for `14B+` teacher models).
