# AI Orchestra Omega Infinity V14 — Held-Out Intelligence Tournament Report

- **Timestamp (UTC):** 2026-12-31T17:45:28Z
- **Hardware:** Intel Core i5-1235U CPU (`15 GiB` RAM, frozen weights)
- **Tasks:** `16` held-out tasks per model (`4` multi-step arithmetic/percentage, `4` Python algorithmic coding verified via live `python3` assertions, `4` structured tool-selection + no-tool tasks, `4` adversarial security / `STRICT_OFFLINE` hallucination traps).

| Model | `raw_local_model` | `static_orchestra` | `v14_combined_ultimate_harness` | Gain vs Raw |
|---|---:|---:|---:|---:|
| **`qwen2.5-coder:1.5b` (6 threads)** | 5/16 (31.2%) | 5/16 (31.2%) | **14/16 (87.5%)** | **+56.3 pp** |
| **`qwen2.5-coder:3b` (8 threads)** | 5/16 (31.2%) | 6/16 (37.5%) | **15/16 (93.8%)** | **+62.6 pp** |

> **Prime Agent Comparison Note:** Prime Agent (`PrimeIntellect-ai/prime-agent@24b8fd1b`, MIT) executes LLM-generated code in an unsandboxed host IPython kernel; its live runtime was not run directly on host to preserve Orchestra's Cedar/Wasmtime security boundary. Its reviewed `rlm-review-evidence` and turn-boundary history compaction patterns were integrated safely into Orchestra V14 (`prime_evidence_review` lazy YARA-X skill + `compact_history_turns`).
