# Executive Summary — AI Orchestra Upstream Master Source Evaluation (8 Repositories)

**Orchestra Baseline:** V18.2 (`main` @ `4fdc4fb` / `f167d27`) · **Status:** Research & Isolated Testing Only (**ZERO production edits**).

## Key Conclusions
1. **All 8 Upstream Repositories Acquired, Verified & Audited at Source Level:** FounderOS (`f44c33b`), CompanyOS (`5ed444a1`), Soup CLI (`6f3a9ea`, `v0.78.0`), Prime Agent (`24b8fd1`), GStack (`9d99243`), GBrain (`2585a7f`, `v0.60.898.0`), ECC (`e9d7b7f`), and Nanolize (`7971439`).
2. **Two Critical License Traps Prevented:**
   - **FounderOS Glass (`web/src/styles/glass-*.css`, `founderos-glass/**`) is PROPRIETARY / `UNLICENSED`** (`© 2026 Brody Glanville`) -> strictly rejected.
   - **CompanyOS (`kortix-ai/CompanyOS`) is Elastic License 2.0 (ELv2)** -> source-available, NOT OSI open-source, incompatible with Apache-2.0 -> strictly rejected.
3. **Top Empirical Winner (`REUSE_DIRECTLY`):** FounderOS's **MIT Paradev split-pane layout engine** (`panes/core/{types,layout,utils}.ts`) passed **`62/62` isolated Vitest tests in `24 ms`** with zero React dependencies and zero edits.
4. **Top Algorithmic Wins (`ADAPT` / `PORT_TO_RUST` / `PORT_TO_SVELTE`):**
   - **Prime Agent (MIT Rust):** `rlm_host.rs` context-as-variables + native Rust agent inbox.
   - **GBrain (MIT):** `folding.ts` / `turn-context.ts` context compaction + `eval-longmemeval.ts`.
   - **GStack (MIT):** `context-bill.ts` token accounting + `skill-contract.ts`.
   - **Nanolize (Apache-2.0):** `verification.py` + `freeze.py` immutable differential verification.
   - **FounderOS (Apache-2.0 / MIT):** `contracts/canvas/*.json` window contracts + Svelte 5 port of `space-model.ts`/`ConductorDock` + MIT `env.ts` secret-stripping allowlist + "One Graph, Four Views".
5. **Soup CLI v0.78.0 (Apache-2.0 — `EXPERIMENTAL` Optional Offline Sidecar):** Confirmed the `v0.73.0` `bitsandbytes.MatMul4Bit` NF4 backward aliasing bug was fixed (`320/320` exact gradients at 72B). For Orchestra's `1.5B`/`3B` models on 8 GB RTX 5050, resident QLoRA is `2.4x–7x` faster; Soup is uniquely valuable if training `14B–32B+` teacher models on constrained 4–8 GB VRAM.
6. **Keep Orchestra's Core Intact:** Zero Electron, Go, Postgres, Redis, Elixir, PGLite, or Bun dependencies; preserve Rust Core, Tauri 2, Svelte 5, Kotlin, SQLite/FTS5/sqlite-vec, Level 0 Governor (`4 GiB` RAM floor), and Shield/Cedar/YARA-X/Wasmtime.
