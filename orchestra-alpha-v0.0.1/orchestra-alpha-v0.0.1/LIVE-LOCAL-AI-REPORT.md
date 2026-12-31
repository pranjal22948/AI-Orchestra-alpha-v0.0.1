# AI Orchestra 2.0 Alpha — Live Local AI Validation Report

**Model:** `qwen2.5:0.5b` (`494.03M`, `Q4_K_M`, `397,821,319 B`, digest `a8b0c51577010a279d933d14c2a8ab4b268079d44c5c8830c0a93900f1827c67`)
**Runtime:** Isolated `ollama 0.34.2` (`127.0.0.1:11435`, `OLLAMA_MODELS=/tmp/ollama-models`, `OLLAMA_CONTEXT_LENGTH=2048`, `OLLAMA_NUM_PARALLEL=1`, `OLLAMA_NO_CLOUD=1`)
**Host:** `i5-1235U` CPU (`100% CPU`), `15 GiB` RAM, CachyOS LTS. **Not** an RTX 5080 or RTX Spark benchmark.

## Measured Inference Benchmarks (`orchestra-core ollama-models` + `/api/chat`)
| Test | Output | Load (ms) | TTFT (ms) | Wall (ms) | Prompt tok/s | Eval tok/s | Tokens | Independent Verification |
|---|---|---:|---:|---:|---:|---:|---:|---|
| Cold fact check (capital of France) | `Paris` | `783.7` | — | `1078.3` | `142.40` | `124.08` (2 tok) | `38 in / 2 out` | **PASS** |
| Warm explanation (SHA-256) | `"…256-bit (160-bit in the SHA-3 family)…"` | `1.1` | — | `907.3` | `368.12` | **`61.44`** | `45 in / 48 out` | **Hallucination caught** (unverified LLM claim; justifies `verified: false`) |
| Streaming prime check (`> 10`) | `11, 13, 17` | warm | **`121.7`** | `287.5` | — | **`66.28`** | `11 out (10 chunks)` | **PASS** |

## Memory Footprint & Unload Verification
- **Loaded (`ollama ps`):** **`456 MB`** (`100% CPU`, `CONTEXT: 2048`).
- **Available RAM:** `6.9 GiB` before → `6.5 GiB` loaded (`+0.4 GiB`, **`+2.5 GiB` above the `4 GiB` safety floor**) → `6.9 GiB` after unload.
- **Unload (`keep_alive: 0`):** `"done_reason": "unload"`, `ollama ps` empty.
- **Disk-backed swap (`/swapfile`):** `0B` used throughout.
- **Btrfs `corruption_errs`:** `1817` (unchanged).
