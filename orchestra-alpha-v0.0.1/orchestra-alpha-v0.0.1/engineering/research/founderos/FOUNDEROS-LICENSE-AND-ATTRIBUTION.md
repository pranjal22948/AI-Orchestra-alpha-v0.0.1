# License, Copyright & Third-Party Attribution Audit — Bennettxai/FounderOS

## 1. Repository & Multi-License Breakdown (`f44c33bcec0ced76df3ebbfec32be7d7115a166b`)
FounderOS is a **multi-license monorepo**. Assuming the top-level `LICENSE` (Apache-2.0) covers every directory is **legally unsafe** — our source-level audit identified four distinct license regimes:

| Scope / Path | License | Copyright Holder | Reuse Permitted in Orchestra? | Required Compliance Obligations |
| :--- | :--- | :--- | :---: | :--- |
| Root `FounderOS` / `BusinessOS` (`contracts/`, `workspace/src/renderer/space/`, `web/src/modules/`, `desktop/backend-go/`, `optimal-engine/`) | **Apache-2.0** | `Copyright 2026 MIOSA LLC and BusinessOS contributors` + `FounderOS authors` | **YES** (selective source or pattern reuse) | Retain Apache-2.0 license text, preserve `NOTICE` attributions (Apache-2.0 §4(d)), and add prominent change notices in modified files (§4(b)). |
| Ported Paradev Terminal & Pane Engine (`web/src/modules/terminals/panes/core/**`, `desktop/src/main/terminals/{env.ts, ports/scanner.ts}`, `workspace/src/vendor/paradev/**`, `workspace/src/renderer/terminal/{key-translations.ts, terminal-runtime.ts}`) | **MIT** | `Copyright (c) 2025-2026 Superset Inc.` (`https://github.com/ParadevAI/Paradev`, commits `0d1dedac` / `e86e70da`) | **YES** | Retain MIT copyright & permission notice in copied/adapted files and Orchestra's `THIRD_PARTY_NOTICES`. |
| `smol-toml` (`desktop/` config parser) | **BSD-3-Clause** | `Copyright (c) Squirrel Chat et al.` | Not needed (Rust uses existing parsers) | Retain BSD-3-Clause notice if ever used. |
| **FounderOS Glass Kit** (`web/src/styles/glass-base.css`, `web/src/styles/glass-motion.css`, `workspace/src/vendor/founderos-glass/**`) | **PROPRIETARY / `UNLICENSED`** | `© 2026 Brody Glanville. All rights reserved. Proprietary and confidential` | **NO — STRICTLY PROHIBITED** | **ZERO bytes copied.** Excluded from all Orchestra source & research reference archives. |
| **FounderOS Brand Art** (`desktop/resources/brand/founderos-app-icon.png`, `founderos-mark.png`) | **No open-source license / Trademark** | FounderOS authors | **NO — STRICTLY PROHIBITED** | Apache-2.0 §6 grants no trademark rights. Excluded completely. |
| `services/content-lab/` (fork of CINTEL `brodyautomates/contentintel@1b6e146`) | Upstream CINTEL terms | CINTEL authors | **NO — REJECTED** | Out of scope for Orchestra. |

## 2. Required Attribution Text (If Any Apache-2.0 or MIT Files Are Adapted Post-V18.2)
1. **Apache-2.0 `NOTICE` preservation:**
   > Includes concepts/schemas adapted from BusinessOS (`Copyright 2026 MIOSA LLC and BusinessOS contributors`) and FounderOS 2.0 (`https://github.com/Bennettxai/FounderOS`, commit `f44c33b`), licensed under the Apache License, Version 2.0.
2. **MIT Paradev attribution:**
   > Includes split-pane layout and terminal utilities adapted from Paradev (`https://github.com/ParadevAI/Paradev`), `Copyright (c) 2025-2026 Superset Inc.`, licensed under the MIT License.
