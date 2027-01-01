# AI Orchestra Omega Infinity — Master Upstream Source Comparative Analysis

**Baseline:** Orchestra V18.2 (`main` @ `4fdc4fb` / `f167d27`) · **Mode:** Research & Isolated Testing Only (**ZERO production code modified**; integration deferred until V18.2 acceptance gate closes).

## 1. Verified Upstream Repositories (All 8 Audited at Source Level)

| # | Project | Official Repository | Exact Verified Commit | Version / Size | License & Critical Compliance Finding |
| :--- | :--- | :--- | :--- | :--- | :--- |
| 1 | **FounderOS** | `https://github.com/Bennettxai/FounderOS` | `f44c33bcec0ced76df3ebbfec32be7d7115a166b` | `2.0` (`401 MiB`) | Apache-2.0 root + MIT Paradev + **PROPRIETARY `UNLICENSED` FounderOS Glass (`© 2026 Brody Glanville`)** |
| 2 | **CompanyOS** | `https://github.com/kortix-ai/CompanyOS` | `5ed444a1524af33705fe7da2db4dda4db85a0ea4` | `dev` (`22,540` files) | **Elastic License 2.0 (ELv2 — source-available, NOT OSI open-source; incompatible with Apache-2.0 copying)** |
| 3 | **Soup CLI** | `https://github.com/MakazhanAlpamys/Soup` | `6f3a9ead18ecfea58e8436acfefe0df604c6c415` | `v0.78.0` | **Apache-2.0** (`Copyright 2026 Makazhan Alpamys and the Soup contributors`) |
| 4 | **Prime Agent** | `https://github.com/PrimeIntellect-ai/prime-agent` | `24b8fd1bb8b8b32fd2d4ccfa87b5ea1d9106d027` | `51 MiB` (`1,538` `.rs` files) | **MIT** (`Copyright (c) 2025-2026 Prime Intellect Ltd.`) |
| 5 | **GStack** | `https://github.com/garrytan/gstack` | `9d992431514cb481dcc87e9b262c752214694cf9` | `123 MiB` | **MIT** (`Copyright (c) 2026 Garry Tan`) |
| 6 | **GBrain** | `https://github.com/garrytan/gbrain` | `2585a7f6c450a43a78661b2863c1d0eef370d14e` | `v0.60.898.0` (`470 MiB`) | **MIT** (`Copyright (c) 2026 Garry Tan`) |
| 7 | **ECC** | `https://github.com/affaan-m/ECC` | `e9d7b7fea1f123b175ae11730b3ddb9af27930d9` | `113 MiB` | **MIT** (`Copyright (c) 2026 Affaan Mustafa`) |
| 8 | **Nanolize** | `https://github.com/NVlabs/nanolize` | `7971439b6313599fa9c301d46d97ddc61fea6276` | `134 MiB` | **Apache-2.0** (`Copyright (c) 2026 NVIDIA CORPORATION & AFFILIATES`) |

## 2. Practical Isolated Test Results (Measured, Zero Fabrication)
1. **FounderOS MIT Paradev Split-Pane Engine (`web/src/modules/terminals/panes/core/{layout.test.ts, utils.test.ts}`):** Executed directly under Orchestra's Vitest 3.2.7 in an isolated `/tmp` sandbox — **`62/62` tests PASSED in `24 ms`** (`utils.test.ts`: `55/55` in `12 ms`; `layout.test.ts`: `7/7` in `12 ms`), zero React dependency, zero edits required -> **`REUSE_DIRECTLY`**.
2. **FounderOS `web/src/modules/burn/model.test.ts`:** Failed isolated Vitest import because it references `@/components/ui/activity-grid` (part of proprietary FounderOS Glass) -> confirms pure math in `burn/model.ts` must be **`ADAPT`** only, stripping all Glass imports.
3. **Soup CLI `v0.73.0` Layer-Streaming Correctness Audit (`benchmarks/gate-h100-validation.md`):** Confirmed the exact `bitsandbytes.MatMul4Bit` backward buffer-aliasing bug (for NF4 layers > `163.8–171.5 MiB`) was **repaired in STEP 14 (`v0.73.0`)** and re-gated at `256/256` exact gradients (32B) and `320/320` exact gradients (72B). Also confirmed the honest 2026-11-07 DeepSpeed correction (`1.56x–1.69x` over ZeRO-3 CPU offload, while resident QLoRA is `2.4x–7x` faster when models fit in VRAM).

## 3. Definitive Component-by-Component Recommendations
- **KEEP_ORCHESTRA:** Level 0 Governor (`4 GiB` RAM floor), Shield/Cedar/YARA-X/Wasmtime/STRICT_OFFLINE, SQLite + FTS5 + `sqlite-vec` + Loro Memory Fabric, OPIC (`opic.rs`) + 7-level OHIC (`ohic.rs` with `VERIFY-01..04`), Android Kotlin/Compose + 16-KiB APK, V17.5 optical liquid-glass, V17.6 brand assets, offline Silero+Moonshine+Kokoro JARVIS.
- **REUSE_DIRECTLY (MIT):** Paradev split-pane tree (`web/src/modules/terminals/panes/core/{types,layout,utils}.ts`, `62/62` tests passing).
- **ADAPT / PORT_TO_RUST (MIT & Apache-2.0):**
  - **Prime Agent (MIT Rust):** `crates/pa-core/src/session_engine/rlm_host.rs` & `crates/pa-daemon/src/agent_engine/session_engine_impl.rs` (RLM context-as-variables & agent inbox handoff patterns for OHIC).
  - **GBrain (MIT):** `src/core/context/folding.ts` & `src/core/context/turn-context.ts` (context folding/compaction into `rust-core/src/context.rs`) + `src/commands/eval-longmemeval.ts` (LongMemEval harness for OrchestraWiki).
  - **GStack (MIT):** `lib/context-bill.ts` & `lib/skill-contract.ts` (strict per-turn token accounting & typed skill contracts into `tool_compiler.rs`).
  - **Nanolize (Apache-2.0):** `nanolize/verification.py` & `nanolize/job_tools/freeze.py` (differential equivalence testing & immutable frozen acceptance specs for Singularity/Verifier).
  - **FounderOS (Apache-2.0 / MIT):** `contracts/canvas/*.json` (window caps, `<= 8 KiB` props), `desktop/src/main/terminals/env.ts` (MIT secret-stripping allowlist), `workspace/src/renderer/space/space-model.ts` (Svelte 5 spatial canvas port), and "One Graph, Four Views".
  - **ECC (MIT):** `skills/continuous-learning-v2/scripts/instinct-cli.py` (pattern only — gated strictly behind Level 6 Independent Verification so unverified observations never self-promote).
- **EXPERIMENTAL (Optional Offline CLI Tool — Apache-2.0):** **Soup CLI (`v0.78.0`)** as an optional external offline LoRA/DPO/GGUF training utility for future 14B–32B+ specialist/teacher models on constrained 4–8 GB VRAM GPUs.
- **REJECT:** **CompanyOS** (`Elastic License 2.0` — source-available, incompatible with Apache-2.0), **FounderOS Glass & brand art** (proprietary `UNLICENSED`), and all Electron/React/Go/Postgres/Redis/Elixir/PGLite/Bun runtime dependencies.
