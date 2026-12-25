# Orchestra Nano — On-Device Android Inference Research (Track 1)

No model weights or Android NDK have been downloaded without owner approval. Summary of compatible backends for **Google Pixel 10 (`frankel`, Tensor G5, `arm64-v8a`, `~11.3 GiB` RAM, Android 17)**:

| Backend | Format | Approx Tooling / Download | `qwen2.5:0.5b` Reuse | Status |
|---|---|---|---|---|
| **`llama.cpp` Android (`JNI`)** | GGUF Q4_K_M | Android NDK (`~600 MB`) + CMake | **Direct reuse** of existing `/tmp/ollama-models` `380 MB` GGUF blob | Recommended first backend once NDK + transfer approved |
| **Google AI Edge LiteRT** | `.tflite` / `.task` | MediaPipe GenAI AAR (`~40 MB`) + converted weights | Requires conversion (not raw Ollama GGUF) | Candidate #2 |
| **ExecuTorch** | `.pte` | PyTorch Mobile runtime | Requires export/conversion | Future evaluation |

- **Current Verified On-Device Tier:** `ReflexEngine.kt` (deterministic zero-LLM, `1 ms`, `0 tok`, `0` network).
- **Current Verified LLM Tier:** Laptop `qwen2.5:0.5b` streamed live over authenticated `adb reverse` (`152 ms`, `3 tok` for `Paris.`).
