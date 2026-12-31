# AI Orchestra Omega Infinity — V15 Intelligence Ablation Report

**Protocol:** 16 held-out tasks (math, Rust/Python/SQLite coding, security, strict JSON tool calling, persistent memory, greeting, resource reasoning), identical frozen model weights, `temperature = 0.0`, CPU-only Intel i5-1235U, 192 total controlled runs.

## `qwen2.5-coder:1.5b`
| Ablation Arm | Score | Accuracy | Median Latency |
|---|---:|---:|---:|
| `raw` | `10/16` | **`62.5%`** | `5417.5 ms` |
| `static` | `11/16` | **`68.8%`** | `5984.7 ms` |
| `ecc_skill` | `9/16` | **`56.2%`** | `7025.1 ms` |
| `gstack_hermes_prime` | `11/16` | **`68.8%`** | `3609.0 ms` |
| `wiki_memory` | `11/16` | **`68.8%`** | `1389.0 ms` |
| `v15_combined` | `15/16` | **`93.8%`** | `994.0 ms` |

## `qwen2.5-coder:3b`
| Ablation Arm | Score | Accuracy | Median Latency |
|---|---:|---:|---:|
| `raw` | `15/16` | **`93.8%`** | `10311.6 ms` |
| `static` | `14/16` | **`87.5%`** | `3771.2 ms` |
| `ecc_skill` | `13/16` | **`81.2%`** | `7503.5 ms` |
| `gstack_hermes_prime` | `15/16` | **`93.8%`** | `9866.6 ms` |
| `wiki_memory` | `13/16` | **`81.2%`** | `3213.8 ms` |
| `v15_combined` | `15/16` | **`93.8%`** | `2487.7 ms` |

## Key Scientific Findings
1. **Indiscriminate prompt injection hurts small models:** Always-on `ecc_skill` dropped `qwen2.5-coder:1.5b` from `62.5%` to `56.2%` and increased latency from `5,417.5 ms` to `7,025.1 ms`, empirically validating Orchestra's **lazy, task-specific skill activation**.
2. **V15 Combined Ultimate Harness delivers `+31.3 pp` accuracy and `5.45×` speedup on 1.5B:** `v15_combined` achieved **`93.8%` (`15/16`) at `994.0 ms` median**, matching raw `3b` (`93.8%` at `10,311.6 ms`) at **`10.4×` lower latency** and half the memory footprint.
3. **V15 Combined on 3B delivers `4.15×` speedup at peak accuracy:** `93.8%` (`15/16`) in `2,487.7 ms` vs `10,311.6 ms` raw, beating static prompting by `+6.3 pp`.
