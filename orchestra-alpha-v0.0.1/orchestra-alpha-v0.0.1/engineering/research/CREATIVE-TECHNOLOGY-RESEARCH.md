# AI Orchestra — Creative, Multimodal, Scientific & Quantitative Research

> **Core Strategy:** Reuse Orchestra's existing coding and reasoning models to drive **deterministic, editable open-source engines** (`Blender`, `FFmpeg`, `Typst`, `SymPy`, `Polars`, `OR-Tools`, `Z3`) rather than loading massive single-purpose generative models that exhaust local VRAM.

## 1. Creative & Multimodal Production

| Engine | Verified Commit / License | Primary Role | Orchestra Integration Strategy |
|---|---|---|---|
| **`typst/typst`** | `172df910ad` (`Apache-2.0`) | Programmatic publication-grade PDF, report & slide generation | **P1 (Pure Rust):** Coding model writes clean Typst markup → sub-second deterministic PDF compilation with zero LaTeX bloat. |
| **`FFmpeg/FFmpeg`** | Verified `HEAD` (`LGPL/GPL`) | Video/audio transcoding, trimming, waveform & media processing | **P0 External CLI:** Invoked via typed Nexus wrapper inside `sandbox.rs` (zero shell interpolation). |
| **`blender/blender`** | Verified `HEAD` (`GPL-3.0`) | Headless 3D modeling, physics simulation, procedural scenes & Cycles/EEVEE rendering | **P1 External CLI/Python:** Coding model generates Blender Python (`bpy`) scripts → headless render + visual QA loop. |
| **`docling-project/docling`** | Verified `HEAD` (`MIT`) | Complex PDF/DOCX/table/layout document understanding | **P1 Sidecar:** Feeds clean structured Markdown/tables to local LLMs without needing a giant VLM. |
| **`remotion-dev/remotion`** | Verified `HEAD` (**Source-Available**) | Programmatic React/TypeScript motion graphics & video | **P3 External Tool ONLY:** Check commercial license (>3-person company restriction); fine for personal local CLI use. |
| **`anomalyco/bloodshot`** | Verified `HEAD` (`Blood` lang) | 5 MB code-first 3D/audio pipeline | **P3 Watchlist:** Apple MetalRT-centric; not Linux/Vulkan ready. |

## 2. Scientific, Mathematical & Quantitative Intelligence

| Engine | Verified Commit / License | Role in Orchestra | Safety & Architecture Notes |
|---|---|---|---|
| **`sympy/sympy`** & **`scipy/scipy`** | Verified `HEAD` (`BSD`) | Exact symbolic algebra, calculus, linear algebra & numerical simulation | **P1 Deterministic Sidecar (`FastMCP`/`Monty`):** Eliminates LLM arithmetic/algebra hallucinations. |
| **`pola-rs/polars`** | Verified `HEAD` (`MIT`, Rust) | High-speed local CSV/Parquet/Arrow data analysis (10–50x faster than pandas) | **P1:** Native Rust core; ideal for Observatory logs, benchmarks, and financial datasets. |
| **`google/or-tools`** | Verified `HEAD` (`Apache-2.0`) | Constraint programming, routing & combinatorial optimization | **P2:** Can optimize complex multi-node schedules and resource allocation problems. |
| **`Z3Prover/z3`** | Verified `HEAD` (`MIT`) | SMT solver for formal constraint & policy verification | **P1:** Complements `Cedar` & `Kani` for proving Shield/Governor invariants. |
| **`optuna/optuna`** | Verified `HEAD` (`MIT`) | Automated hyperparameter & hardware-profile autotuning | **P2:** Automatically tunes thread counts, KV-cache budgets, and batch sizes on target hardware. |
| **`nautechsystems/nautilus_trader`** & **`QuantConnect/Lean`** | Verified `HEAD` (`LGPL-3.0` / `Apache-2.0`) | Historical simulation, backtesting & paper trading | **P2 Isolated Research Sidecar ONLY:** **Autonomous real-money transactions are strictly prohibited.** |
