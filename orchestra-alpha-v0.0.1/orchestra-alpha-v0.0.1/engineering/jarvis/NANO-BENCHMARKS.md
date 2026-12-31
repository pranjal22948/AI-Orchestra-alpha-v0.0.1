# Project JARVIS Infinity — Sustained & Quality Benchmarks (Pixel 10)

## Device & Process Memory (Measured Live)
- **Device:** Google Pixel 10 (`frankel_beta`, Tensor G5, `DEV/DP21.261204.009`, `sdk=37`, `preview_sdk=3802`)
- **CPU Topology (Auto-discovered):** `1P + 5M + 2E (3782 MHz peak) -> auto 6t`
- **Process Memory Snapshot:**
  - `llama-server` (`qwen2.5-0.5b-q4.gguf`, `c=2048`): **`687.3 MiB` RSS** (`703,836 KiB`)
  - `com.google.android.aicore`: **`121.9 MiB` RSS** (`124,872 KiB`)
  - `dev.aiorchestra.mobile` (release): **`94.1 MiB` PSS** (`96,388 KiB`), **`141.5 MiB` RSS** (`144,848 KiB`)
- **Post-Bench Device State:** Battery **`48%`**, **`30.1°C`**, **`Thermal Status: 0`** (Nominal), Headroom **`0.51`**

## Sustained Throughput (`qwen2.5-0.5b-q4.gguf`, `6t`, ChatML `llama-server`)
| Max Tokens | Predicted | Prompt (tok/s) | Gen (tok/s) | Wall (ms) | Drop vs 32t |
|---:|---:|---:|---:|---:|---:|
| 32 | 32 | `106.78` | **`64.58`** | `908.6` | baseline |
| 128 | 128 | `37.19` | **`63.32`** | `2054.0` | `-1.9%` |
| 256 | 256 | `53.91` | **`62.24`** | `4132.1` | `-3.6%` |

## Instruction-Following Quality Suite (`temp=0`, ChatML) — **7/7 PASS**
| Task | Pass | Gen (tok/s) | Wall (ms) | Output |
|---|---:|---:|---:|---|
| `arithmetic` | ✅ | `61.8` | `171.1` | `546` |
| `classification` | ✅ | `62.4` | `194.0` | `POSITIVE` |
| `summarization` | ✅ | `62.2` | `430.9` | `Photosynthesis converts sunlight, water, and carbon dioxide into glucose and oxygen in plants.` |
| `qa` | ✅ | `62.1` | `104.9` | `Paris` |
| `json` | ✅ | `62.9` | `460.8` | `{"name": "Alice", "age": 30}` (fenced JSON) |
| `coding` | ✅ | `64.3` | `327.7` | `def square(x): return x ** 2` |
| `instruction` | ✅ | `52.4` | `202.4` | `Red, Yellow, Blue` |

## Gemini Nano Baseline (Preserved)
- `com.google.mlkit:genai-prompt:1.0.0`, **`nano-v4-full`**, `tokLimit=32768`, **`ttft=466 ms`**, **`total=1,031 ms`**, `3` chunks, `30.8°C`, `Thermal 0`.
