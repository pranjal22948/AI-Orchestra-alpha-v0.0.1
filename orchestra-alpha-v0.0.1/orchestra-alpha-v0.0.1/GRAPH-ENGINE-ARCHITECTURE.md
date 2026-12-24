<!-- SPDX-License-Identifier: Apache-2.0 -->

# Orchestra Graph Engine & Visual Workflow Studio

Core implementation: `rust-core/src/graph_studio.rs` (zero extra dependencies, schema `orchestra-workflow/2.1`).

## Unified Graph Kinds
`atlas_knowledge`, `agent_relationships`, `execution_timeline`, `aie_memory`, `software_architecture`, `security_boundaries`, and `workflow_automation`.

## Guarantees
- **Bounded graph limits:** `MAX_GRAPH_NODES = 2,000`, `MAX_GRAPH_EDGES = 8,000`.
- **DAG validation:** Typed port compatibility (`Trigger`, `Text`, `Json`, `Bool`, `Number`, `Any`) + Kahn's-algorithm cycle detection.
- **Secret hygiene:** Rejects forbidden secret markers (`gho_`, `sk-`, `begin private key`, `api_key=`, `password=`).
- **Import safety:** Imported workflows default to `permissions_granted: false` and cannot auto-execute approval-gated nodes.
- **Live zero-token workflow:** `orchestra-core workflow-run-demo` executes `ManualTrigger -> Transform: Uppercase -> Transform: Char Count -> Save Result` with `ai_tokens_used: 0`.
