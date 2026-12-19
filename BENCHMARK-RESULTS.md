<!-- SPDX-License-Identifier: Apache-2.0 -->

# Benchmark Results — AI Orchestra v0.1.0-alpha

> **Measurement Discipline:** Physical GPU results below were measured directly on Google Colab NVIDIA L4 (`23,034 MiB`) and Tesla T4 (`15,360 MiB`) hardware, and isolated code execution was performed inside Linux Bubblewrap (`bwrap --unshare-all`) on GitHub Actions `ubuntu-latest`. **Synthetic, historical, estimated, and hardware-blocked items are explicitly labeled.**

---

## 1. Fair 6-Strategy Predictive Residency Ablation (Physical NVIDIA L4, 24 Mixed Tasks)
Workload: 24 interleaved tasks across deterministic math/resource budgeting (4), structured JSON (4), technical reasoning (4), planning/analysis (4), and Python programming (8), with explicit dependencies and deadlines.

| Strategy | Correct | Accuracy | Det Solved | Switches | Wall Time | Corr / s | GPU J / Correct | Classification |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| `fixed_8b` | 21/24 | 87.5% | 0 | 0 | 66.51 s | 0.3157 | 226.14 J | Physical L4 |
| `fixed_14b` | 22/24 | 91.7% | 0 | 0 | 117.59 s | 0.1871 | 383.04 J | Physical L4 |
| `tool_equipped_fixed_8b` | 23/24 | 95.8% | 4 | 0 | 51.70 s | 0.4449 | 160.89 J | Physical L4 |
| `tool_equipped_fixed_14b` | 23/24 | 95.8% | 4 | 0 | 93.21 s | 0.2468 | 290.75 J | Physical L4 |
| **`predictive_residency_orchestra`** | **23/24** | **95.8%** | **4** | **1** | **49.17 s** | **0.4678** | **134.18 J** | Physical L4 |

**96-Task Long-Run Mixed Workload (Physical NVIDIA L4):** `92/96 (95.8%)`, `1` model switch, `167.51 s`, `0.5492 corr/s`, `126.18 J/corr`.

---

## 2. Standalone 48-Task Coding & 6-Task Multi-File SWE (L4/T4 + Bubblewrap CI)
*Honest Disclosure: Direct single-agent `qwen3:14b` remains the verified pure-coding accuracy champion.*

| Configuration | Score | Accuracy | Held-Out | Energy / Correct | Classification |
|---|---:|---:|---:|---:|---|
| `single_agent_14b` (Gen XVII `#50460427591`) | **45/48** | **93.75%** | **16/16 (100%)** | 247.71 J | Physical L4 + Bubblewrap (Historical) |
| `orchestra_gen18_unified_14b` (`#50494388799`) | 42/48 | 87.50% | 15/16 (93.75%) | — | Physical T4 + Bubblewrap |
| `orchestra_gen17_bypass_14b` (`#50460427591`) | 41/48 | 85.42% | 15/16 (93.75%) | 259.62 J | Physical L4 + Bubblewrap (Historical) |
| `orchestra_gen17_bypass_8b` (`#50460427591`) | 40/48 | 83.33% | 15/16 (93.75%) | 155.61 J | Physical L4 + Bubblewrap |
| `single_agent_8b` (`#50460427591`) | 40/48 | 83.33% | 14/16 (87.50%) | 166.59 J | Physical L4 + Bubblewrap |
| Multi-File Python + Rust SWE (`#50494388799`) | 3/6 | 50.0% | — | — | Physical T4 + Bubblewrap (`rustc --test`) |

*Gen XIX (`c5870d5`) added `OutputType`-aware verification blocking prose LLM verifiers on `ExecutableCode` / `MultiFilePatch` / `StructuredJson` (verified via Rust unit tests and CLI smoke); its physical re-run on the 48-task suite awaits a dedicated run.*

---

## 3. Real Physical Self-Correction (Physical NVIDIA L4, `qwen3:8b`, 18 Tasks)
- **Initial Correct:** `10/18` (`55.56%`)
- **Final Correct:** **`14/18`** (`77.78%`, `+22.22 pp`)
- **False Positives (valid initial answers harmed):** **`0`**
- **Harmful/Unverified Corrections Rejected:** `4`
- **Deterministic Rust 64-Case Self-Correction Benchmark (`self-correct-bench`):** `64/64 PASS` (Synthetic/Deterministic).

---

## 4. RTX 5080 Memory-Constrained Hybrid Placement (`<= 14.5 GiB` Cap on Physical L4)
*Note: Validated on NVIDIA L4 (`23,034 MiB`) to verify memory caps—does NOT claim physical RTX 5080 Blackwell performance equivalence.*

| Tier | Model | Placement | Estimated VRAM | Measured Peak VRAM | `<= 14.5 GiB` Cap | Probe |
|---|---|---|---:|---:|:---:|---:|
| 8B Dense | `qwen3:8b` | Full GPU | 5,600 MiB | 6,316 MiB | Yes | 3/3 |
| 14B Dense | `qwen3:14b` | Full GPU | 9,400 MiB | 10,304 MiB | Yes | 3/3 |
| 30B MoE Hybrid | `qwen3:30b-a3b` | `num_gpu=26` + CPU RAM | 13,600 MiB | **10,176 MiB** | Yes (`4,672 MiB` headroom) | 2/3 |

---

## 5. Historical Champions & Blocked Hardware
- **Gen XVI Adaptive Pareto Champion (8B Reasoning, L4):** `83.33%`, `0.5398 corr/s`, `125.42 J/corr` (Historical Physical L4).
- **Gen XVII Concurrency Optimum (`qwen3:8b`, `q8_0` KV, L4):** `conc=4` -> `0.7245 corr/s`, `74.23 J/corr` (Historical Physical L4).
- **Physical RTX 5080 / Basalt Blackwell / Apple Silicon Metal & MLX:** **BLOCKED / UNVERIFIED** pending physical hardware.
