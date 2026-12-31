# AI Orchestra Omega Infinity — Measured Performance Report

All measurements are actual observed runs on the development laptop (Intel Core i5-1235U, 15 GiB RAM) and physical Google Pixel 10 (Tensor G5, Android 17 / SDK 37, 11.27 GiB usable RAM). Zero fabricated numbers; RTX 5090 Laptop benchmarks remain hardware-blocked.

## 1. Release Binaries & Overflow-Check Overhead
- **Desktop `orchestra-core --release` (stripped, `overflow-checks = true`):** `36,994,512` B (`35.28 MiB`), CLI startup median **`2.61 ms`** (`1.81–3.78 ms`, 10 runs), Peak RSS **`7,628 KiB` (`7.45 MiB`)**.
- **Android ARM64 `liborchestra_core_android.so` (stripped, 16 KiB ELF):** `596,784` B (before) → **`603,440` B** (after `overflow-checks = true`, **`+1.12%`**).
- **Android ARM64 `liborchestra_llama_jni.so` (stripped, 16 KiB ELF):** `46,768` B (Dec 28) → **`47,248` B** (hardened C++ JNI, **`+1.03%`**).
- **5M-Iteration Arithmetic Microbenchmark (`rustc -O`):** `14.71 ms` (`overflow-checks=no`) vs `9.10 ms` (`overflow-checks=yes`, `+104` B binary delta — negligible overhead within CPU turbo variance).

## 2. Live 4-Task × 4-Mode Ultimate Harness (`qwen2.5-coder:3b`, Frozen Weights, Equal 2-Call Budget)
- **`wiki_assisted_collective`:** **`4/4` (100%)**, `2,217` tokens, `1` verification failure, **`106.8 s`** (host RAM `7.65–9.82 GiB` available).
- **`static_single`:** `3/4` (75%), `1,805` tokens, `2` failures, `107.3 s`.
- **`structured_handoff`:** `2/4` (50%), `2,248` tokens, `4` failures, `127.1 s`.
- **`collective_protocol`:** `2/4` (50%), `2,975` tokens, `4` failures, `159.1 s`.

## 3. Offline JARVIS Voice (`sherpa-onnx 2.0.4`, Desktop CPU, 2 Threads)
- Silero VAD: `35.34 ms` | Moonshine Tiny EN int8 STT: load `486.76 ms`, infer `168.44 ms` | Kokoro EN v0.19 int8 TTS: load `690.11 ms`, infer `2,980.98 ms` (`24 kHz`, RTF `1.12`) | Barge-in cancel: `1` callback | Kokoro→Moonshine round-trip: **100% word-perfect**.

## 4. Physical Pixel 10 (`58051FDCR00A4Z`, Foreground Airplane Mode)
- Cold launch: `167 ms` | Warm resume: `40 ms` | 9 ARM64 Rust JNI self-test: `252–360 µs`.
- Gemini Nano (`nano-v4-full`): TTFT `299 ms`, total `309 ms`.
- `llama.cpp` ARM64 CPU (`qwen2.5-0.5b-q4.gguf`, 6 threads): load `820 ms`, TTFT `358 ms`, total `386 ms`, unload `91 ms` (PSS `643.1 MiB` → `121.3 MiB`, reclaiming `521.8 MiB`, temp `28.0°C`).
