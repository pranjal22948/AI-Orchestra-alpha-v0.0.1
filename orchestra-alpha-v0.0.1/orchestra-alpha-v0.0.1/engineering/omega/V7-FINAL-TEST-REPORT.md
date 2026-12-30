# AI Orchestra Omega Infinity (V7) — Final Test & Benchmark Report

## 1. Automated Regression Test Results

| Suite | Passed | Failed | Ignored | Warnings | Environment |
| :--- | :---: | :---: | :---: | :---: | :--- |
| **Rust Core Unit Tests** (`rust-core`) | **247** | 0 | 3 | 0 | Rust 1.89.0, `overflow-checks = true`, Linux x86_64 |
| **Rust Core Integration (`challenger_concurrency_gguf`)** | **6** | 0 | 0 | 0 | Rust 1.89.0 |
| **Rust Core Integration (`challenger_security`)** | **5** | 0 | 0 | 0 | Rust 1.89.0 |
| **Rust Core Integration (`cli_2_0`)** | **21** | 0 | 0 | 0 | Rust 1.89.0 |
| **Desktop TypeScript (`tsc --noEmit`)** | **PASS** | 0 | 0 | 0 | TypeScript strict check |
| **Desktop Vitest (`desktop-next`)** | **195** | 0 | 0 | 0 | Vitest 3.2.7 (25/25 files) |
| **Desktop Production Build (`vite build`)** | **PASS** | 0 | 0 | 0 | Vite 6.4.6 (`5.15 s`) |
| **Android JVM Unit Tests (`testDebugUnitTest`)** | **68** | 0 | 0 | 0 | Gradle 8.9, JDK 17 |
| **Tauri Native Release Tests (`src-tauri`)** | **26** | 0 | 0 | 0 | Verified during release build stage |

### Audited Ignored Tests (3 in `rust-core`, unchanged and transparent)
1. `singularity::tests::live_qwen25_coder_1_5b_singularity_worktree_mission` (requires live Ollama model; previously run & documented)
2. `singularity::tests::live_qwen25_coder_3b_singularity_worktree_mission` (previously PASS Attempt 1 in `18.87 s`)
3. `web_intel::tests::live_https_web_intel_two_independent_sources` (requires live outbound HTTPS; previously PASS in `2.90 s`)

## 2. V7 Live 12-Task Held-Out Local Intelligence Tournament (`qwen2.5-coder:1.5b`)

Equal aggregate compute budget (max 2 LLM calls per task), frozen weights, independent `g++ -std=c++17` compilation & runtime verification (with 3 s infinite-loop timeout guard):

| Mode | Passed / Total | Pass Rate | Verification Failures | Total Tokens | Wall Clock |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **`wiki_assisted_collective`** | **10 / 12** | **83.3%** | **4** | **3,281** | **62.74 s** |
| **`harness2_gepa_adaptive`** | **9 / 12** | **75.0%** | 6 | 3,954 | 78.72 s |
| **`static_single`** | **5 / 12** | **41.7%** | 16 | 3,996 | 74.28 s |

Artifact: `07-benchmark-results/v7_12task_tournament_qwen1.5b.json`

## 3. V7 Live End-to-End Offline Desktop JARVIS Voice Verification

Verified locally on Intel Core i5-1235U CPU with `sherpa-onnx 2.0.4` + PipeWire 1.6.12 (`pw-record`) + Silero VAD + Moonshine Tiny INT8 + local Ollama `qwen2.5-coder:1.5b` + Kokoro INT8 TTS (dynamic offline G2P lexicon):

- **Full E2E Speech-to-LLM-to-Speech (`0.wav` → WAV):**
  - Silero VAD: `35.69 ms` (`1` speech segment)
  - Moonshine Tiny INT8 ASR: `656.88 ms`
  - Ollama `qwen2.5-coder:1.5b`: `71.45 ms` TTFT, `812.55 ms` total
  - Kokoro INT8 TTS: `5,280.94 ms` (`3.729 s` synthesized audio, `175 KB` WAV)
  - **Total Cold Voice-to-First-Audio:** **`6,831.18 ms`**
- **Live PipeWire Microphone Capture (`pw-record` 1.0 s):** `ok: true`, `capture_backend: "pw-record"`, `vad_ms: 25.3`, `asr_ms: 617.06`, `tts_ms: 2,645.44`.
- Artifact: `07-benchmark-results/desktop_jarvis_e2e_v7.json`
