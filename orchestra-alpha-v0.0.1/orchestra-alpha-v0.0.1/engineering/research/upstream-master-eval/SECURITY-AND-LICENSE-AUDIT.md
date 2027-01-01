# Master Security & License Audit — All 8 Upstream Repositories

| Repository | Commit | Top-Level License | Subdirectory / File-Level Traps Found | Safe for Apache-2.0 Orchestra? |
| :--- | :--- | :--- | :--- | :---: |
| **FounderOS** (`Bennettxai/FounderOS`) | `f44c33b` | Apache-2.0 | **CRITICAL:** `web/src/styles/{glass-base.css,glass-motion.css}` & `workspace/src/vendor/founderos-glass/**` are **PROPRIETARY / `UNLICENSED`** (`© 2026 Brody Glanville`). Brand icons have no license. Paradev files are **MIT** (`Superset Inc.`). | **PARTIAL** (Apache-2.0 & MIT files ONLY; strictly exclude Glass & brand art) |
| **CompanyOS** (`kortix-ai/CompanyOS`) | `5ed444a1` | **Elastic License 2.0 (ELv2)** | Source-available, NOT OSI open-source; prohibits managed/commercial derivative copying under Apache-2.0. | **NO — REJECT** |
| **Soup CLI** (`MakazhanAlpamys/Soup`) | `6f3a9ea` | Apache-2.0 | Clean `LICENSE` + `NOTICE` (`Copyright 2026 Makazhan Alpamys`). Optional Python/PyTorch/CUDA deps kept strictly external to Orchestra binary. | **YES** (optional offline CLI sidecar) |
| **Prime Agent** (`PrimeIntellect-ai/prime-agent`) | `24b8fd1` | MIT | Clean MIT (`Prime Intellect Ltd.`). Watch Python IPython REPL security boundary — keep Rust host patterns only, never unrestricted Python eval. | **YES** (Rust patterns with Orchestra Shield) |
| **GStack** (`garrytan/gstack`) | `9d99243` | MIT | Clean MIT (`Garry Tan`). Strip Claude-Code-specific hooks; port pure TS/contract logic to Rust. | **YES** |
| **GBrain** (`garrytan/gbrain`) | `2585a7f` | MIT | Clean MIT (`Garry Tan`). Reject PGLite/Postgres/Bun runtime; port context-folding algorithm only. | **YES** (algorithm port) |
| **ECC** (`affaan-m/ECC`) | `e9d7b7f` | MIT | Clean MIT (`Affaan Mustafa`). Unverified continuous-learning instincts risk memory poisoning -> MUST gate behind Level 6 Verifier. | **YES** (with Level 6 verification gate) |
| **Nanolize** (`NVlabs/nanolize`) | `7971439` | Apache-2.0 | Clean Apache-2.0 (`NVIDIA CORPORATION`). | **YES** |
