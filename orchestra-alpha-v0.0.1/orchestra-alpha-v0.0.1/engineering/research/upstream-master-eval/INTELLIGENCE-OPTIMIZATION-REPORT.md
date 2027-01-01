# Intelligence Architecture & Optimization Report (Prime Agent, GBrain, GStack, ECC, Nanolize vs. Orchestra V18.2)

## 1. High-Value Reusable Algorithms & Patterns (Post-V18.2)
1. **Prime Agent (`PrimeIntellect-ai/prime-agent` @ `24b8fd1`, MIT, 1,538 Rust files):**
   - `crates/pa-core/src/session_engine/rlm_host.rs` (2,026L): **Recursive Language Model (RLM) context-as-variables** lets sub-agents inspect large outputs by handle instead of stuffing megabytes into prompt context.
   - `crates/pa-daemon/src/agent_engine/session_engine_impl.rs` (2,189L): Native Rust **agent inbox & family lifecycle** patterns directly compatible with `rust-core/src/ohic.rs`.
2. **GBrain (`garrytan/gbrain` @ `2585a7f`, MIT, `v0.60.898.0`):**
   - `src/core/context/folding.ts` (1,545L) & `turn-context.ts` (1,591L): **Structured turn-budgeting and context folding** -> port algorithm to `rust-core/src/context.rs` (REJECT PGLite/Postgres/Bun!).
   - `src/commands/eval-longmemeval.ts` (1,545L): LongMemEval retrieval harness pattern to benchmark `OrchestraWiki` SQLite/FTS5/sqlite-vec.
3. **GStack (`garrytan/gstack` @ `9d99243`, MIT):**
   - `lib/context-bill.ts` (2,548L) & `lib/skill-contract.ts` (3,227L): **Per-skill token accounting ("context bill") and typed skill contracts** -> port to `rust-core/src/tool_compiler.rs` so lazy skills never silently bloat prompts.
4. **Nanolize (`NVlabs/nanolize` @ `7971439`, Apache-2.0):**
   - `nanolize/verification.py` (5,921L) & `nanolize/job_tools/freeze.py` (3,989L): **Immutable frozen acceptance specs & differential behavior-preserving verification** -> directly reinforces Orchestra's `VERIFY-01..04` and Singularity code optimization.
5. **ECC (`affaan-m/ECC` @ `e9d7b7f`, MIT):**
   - `skills/continuous-learning-v2/scripts/instinct-cli.py` (2,413L): Confidence-weighted instinct distillation pattern -> **ONLY** apply to Level 6 `VERIFIED` experiences in `vex.rs`, never raw unverified agent claims.

## 2. Why Orchestra V18.2 Remains Superior at the Core
None of these 5 projects combine a **non-overridable Level 0 Rust Governor (`4 GiB` RAM floor)**, **Cedar + YARA-X + Wasmtime + STRICT_OFFLINE**, **real local AI OPIC (`1.5b`) + Strategic Brain (`3b`)**, **12-state verification (`SIMULATED_TEST_ONLY` / `EXECUTED_UNVERIFIED` / `VERIFIED`)**, and **native desktop + Android 16-KiB parity**. We keep Orchestra's core intact and selectively port only the highest-leverage algorithms above.
