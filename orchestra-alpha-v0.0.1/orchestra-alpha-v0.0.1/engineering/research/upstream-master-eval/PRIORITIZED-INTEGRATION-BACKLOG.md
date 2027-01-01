# Prioritized Post-V18.2 Integration Backlog

**Gate:** Begins ONLY after V18.2 closes its remaining multi-hour 100-task Track A/B tournament and 60-minute continuous soak test.

1. **P0 (Pre-Integration Gate):** Complete V18.2 100-task Track A/B tournament (`scripts/run_v18_2_tournament.py`) & 60-minute sustained reliability soak.
2. **P1 — Context Folding & Token Billing (`rust-core/src/{context.rs, tool_compiler.rs}`):** Port GBrain `folding.ts` + GStack `context-bill.ts` + `skill-contract.ts` (MIT) to cut OHIC prompt tokens & latency.
3. **P1 — Orchestra Workspace OS Canvas & Windows (`desktop-next` + `orchestra-protocol`):** Adapt Apache-2.0 `contracts/canvas/*.json` + Svelte 5 port of `space-model.ts` + `ConductorDock.svelte` + "One Graph, Four Views" using V17.5 optical glass (zero proprietary FounderOS Glass).
4. **P1 — Shield-Gated Split-Pane Terminal:** Directly reuse MIT Paradev `panes/core/{types,layout,utils}.ts` (`62/62` tests passing) + Rust port of MIT `env.ts` secret-stripping allowlist + Rust PTY + Emergency Stop kill.
5. **P2 — RLM Context Variables & Differential Verification:** Adapt MIT Prime Agent `rlm_host.rs` handle passing into `ohic.rs` + Apache-2.0 Nanolize `verification.py`/`freeze.py` into Singularity & Level 6 Verifier.
6. **P2 — Token Burn Observatory:** Adapt pure math from Apache-2.0 `burn/model.ts` into `Observatory.svelte` wired to real `ModelCallTrace`.
7. **P3 — Optional Offline LoRA Specialization (RTX 5050/5090):** Evaluate resident QLoRA (for `1.5B`/`3B` OPIC & Strategic adapters) and optional Apache-2.0 **Soup CLI v0.78.0** (for `14B+` teacher models) trained strictly on Level 6 `VERIFIED` Orchestra trajectories.
