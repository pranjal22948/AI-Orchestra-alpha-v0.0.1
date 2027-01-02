# Context Efficiency Report — V18.3 (GBrain Folding + GStack Billing + Prime Agent RLM)

- **Multi-Turn Context Folding (`rust-core/src/context.rs`):**
  - Deduplicates repeated turns, folds older untrusted turns into a bounded `FOLDED_HISTORY` summary, and enforces `TurnBudget` while **never discarding `TrustedInstruction`, `VerifiedFact`, or `verified_evidence` turns**.
  - Verified in `v18_3_gbrain_context_tests`: `>= 30%` context-token reduction on 15-turn histories while retaining `100%` of security constraints (`STRICT_OFFLINE=true`) and verified SHA-256 facts.
- **Mission Token Billing & Typed Skill Contracts (`rust-core/src/tool_compiler.rs`):**
  - `MissionContextBill` tracks per-agent & aggregate mission prompt/completion tokens and fails closed before exceeding `aggregate_token_budget`.
  - `SkillContract` validates required capabilities, input/output schemas, context token caps, and independent acceptance flags before skill dispatch.
- **Bounded RLM Context Handles (`rust-core/src/ohic.rs`):**
  - `RlmContextStore` stores large evidence payloads under compact `$rlm:<id>` handles with per-entry byte caps and verified-entry preservation, while `BoundedDelegationGuard` bounds recursion depth and fanout.
