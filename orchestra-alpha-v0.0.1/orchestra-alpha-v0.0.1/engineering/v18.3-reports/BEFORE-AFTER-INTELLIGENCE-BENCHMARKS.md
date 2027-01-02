# Before-and-After Intelligence Benchmarks — V18.2 Frozen Baseline vs V18.3

## 1. Frozen V18.2 100-Task × 10-Arm × 2-Track Baseline (`2,000 / 2,000` Completed)

| Arm | Architecture | Track A (192-tok cap) | Track B (Best-Achievable) | Track B Avg Wall |
| :--- | :--- | :---: | :---: | :---: |
| A | Raw `1.5b` | 80.0% | 79.0% | 2,853.0 ms |
| B | Raw `3b` | 82.0% | 84.0% | 5,801.2 ms |
| C | Det OPIC + `1.5b` | 80.0% | 81.0% | 2,572.9 ms |
| G | Strategic `3b` → 2 Seq `1.5b` → Synth `3b` | 60.0% | **89.0%** | 23,665.5 ms |
| I | Heavy Full OHIC on all tasks | 64.0% | 34.0% | 25,612.8 ms |
| **J** | **Optimized Adaptive Orchestra Router** | **83.0%** | **86.0%** | **7,932.2 ms** |

## 2. Fresh Independently Frozen V18.3 Held-Out Benchmark (`V18.3-FRESH-HELDOUT-BENCHMARK.json`)

| Arm | Passed | Accuracy | Avg Wall | Avg Eval Tokens | Delta vs Raw 1.5B |
| :--- | :---: | :---: | :---: | :---: | :---: |
| V18.2 Raw `1.5b` | `6 / 10` | `60.0%` | `2,594.1 ms` | `35.4` | Baseline |
| **V18.3 Adaptive Router** | **`7 / 10`** | **`70.0%`** | `3,913.1 ms` | **`25.0`** | **`+10.0%` accuracy, `-29.4%` eval tokens** |

## 3. Context-Folding & Regression Gains (V18.2 → V18.3)

- **Multi-Turn Context Folding (GBrain port):** `>= 30%` prompt token reduction on 15-turn histories while retaining `100%` of `TrustedInstruction` / `VerifiedFact` constraints.
- **Automated Test Coverage Expansion:**
  - Rust Core: `300` → **`306` passing** (`0` failed, `0` warnings)
  - Desktop Vitest: `211` → **`276` passing** (`34/34` files, includes `62/62` MIT Paradev split-pane tests + Phases 9–11 Workspace OS tests)
  - Tauri Native: **`26 / 26` passing**
  - Android JVM: **`73 / 73` passing** (`13` suites)
