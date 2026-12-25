# Orchestra Nano — Mobile Inference Candidate Matrix

- **Target Device:** Google Pixel 10 (`frankel`, Tensor G5, `arm64-v8a`, `~11.3 GiB` RAM, Android 17).
- **Bundled in APK:** `false` (no large weights bundled inside APK).
- **Download Status:** `requires_approval` — no extra model weights downloaded or transferred to the phone without explicit owner approval.

| Candidate | Approx Size | Runtime Candidates | Status |
|---|---|---|---|
| `smollm2-135m` | `~95 MB` | `llama.cpp` / LiteRT | `requires_approval` |
| `qwen2.5-0.5b` | `~397 MB` | `llama.cpp` / LiteRT | `cached_on_laptop_only` |
| `gemma-3-1b` | `~650 MB` | LiteRT / MediaPipe | `requires_approval` |
| `llama-3.2-1b` | `~720 MB` | ExecuTorch / `llama.cpp` | `requires_approval` |
| `qwen3-1.7b` | `~1100 MB` | `llama.cpp` Android | `requires_approval` |

- **Current On-Device Intelligence:** `ReflexEngine.kt` (deterministic zero-LLM arithmetic, percentage, and unit conversions) — **verified live offline on Pixel 10** with `0` tokens and `0` network access.
