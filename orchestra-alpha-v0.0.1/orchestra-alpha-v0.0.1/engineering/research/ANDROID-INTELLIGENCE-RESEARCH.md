# AI Orchestra — Android & Offline Mobile Intelligence Research

Target device: **Google Pixel 10 (`Tensor G5`, `11.27 GiB RAM`, Android DEV `DP21.261204.009`, Kotlin + Jetpack Compose M3)**.

## 1. Source-Level Audit: `notef-neighbor/musedive-android` (`7aceac2de2`, Apache-2.0)
- **Repository Metrics:** `221` total files, `165` Kotlin source/test files, Gradle (`build.gradle.kts`), **Apache-2.0** (100% compatible with Orchestra Mobile).
- **Inspected Key Components:**
  - `AccessibilityCommandsTest.kt` — structured AccessibilityService command execution (screen tree reading, click/tap by node/bounds, text input, scroll, app launch).
  - `CursorTest.kt` — visual cursor/indicator feedback showing the user exactly where an automated tap occurs.
  - `LinkRoundTripTest.kt` & `MacRelayTest.kt` — relay/bridge protocol tests (Muse-specific relay — **discard**).
- **Orchestra Adaptation Plan (Zero Muse/Meta Dependencies):**
  1. Port only the clean Kotlin `AccessibilityService` node-tree serializer and gesture executor into `mobile-android/app/src/main/java/dev/aiorchestra/mobile/automation/`.
  2. **Strip all Meta/Muse account, wearable, and cloud relay code.**
  3. Enforce Orchestra's mandatory mobile safety controls:
     - Explicit user opt-in and per-action confirmation for sensitive actions (banking, messaging send, settings, payments).
     - Persistent visible on-screen indicator + one-tap **Immediate Cancel / Emergency Stop** overlay.
     - Full local audit trail in SQLite (`LocalMemoryDb`).

## 2. Solving the Pixel 10 GPU Acceleration Blocker (`OMEGA-BLK-VK`)
- **Current Verified State:** `llama.cpp` `b13712` ARM64 CPU runs reliably (`65.94 tok/s` `6t`, `621 ms` load, `272 ms` TTFT, `771 MiB` PSS), while PowerVR DXT-48-1536 Vulkan fails at `vk::Device::createComputePipeline: ErrorUnknown` and is quarantined via `GGML_VK_VISIBLE_DEVICES=-1`.
- **Recommended Resolution (`P0`):** Evaluate **`google-ai-edge/LiteRT-LM`** (`fc17a81321`, **Apache-2.0**) as a second on-device backend inside `NanoFusionEngine` alongside `llama.cpp` and `Gemini Nano`:
  - Official Google AI Edge runtime specifically validated on Pixel/Tensor hardware.
  - Supports GPU/NPU delegates, multimodal input (text + vision + audio), and constrained function-calling grammar decoding.
  - Preserves `llama.cpp` CPU JNI untouched as the guaranteed GGUF fallback.

## 3. Unblocking True Offline Spoken JARVIS (Stage E)
- **Root Problem:** Android's built-in `SpeechRecognizer` can silently fall back to cloud endpoints depending on locale/language pack state, and Linux desktop currently has no offline STT/TTS binaries installed.
- **Unified Permissive Offline Voice Stack (`P0`, zero GPL/AGPL):**
  1. **Runtime:** **`k2-fsa/sherpa-onnx`** (`0cb2a37b8e`, **Apache-2.0**) — single C++/ONNX runtime with official Android ARM64 AAR/JNI and Linux C/Rust bindings.
  2. **VAD (Barge-In):** **`snakers4/silero-vad`** (`MIT`, `~2 MB` ONNX) — `< 30 ms` speech start/end detection for instant voice interruption.
  3. **STT:** **`moonshine-ai/moonshine`** (`d8d8fa29d0`, **MIT**) — built for low-latency live voice commands (`5x` faster than Whisper Tiny for short utterances); also benchmark **`TelegramMessenger/TinyASR`**.
  4. **TTS:** **`hexgrad/kokoro`** (`dfb907a02b`, **Apache-2.0**, `Kokoro-82M` ONNX) — natural offline speech synthesis **without** `Piper`'s `GPL-3.0` linking restriction; also benchmark **`neuphonic/neutts-mini-1`** (`37M`).
  5. **Wake-Word:** `sherpa-onnx` keyword spotter (KWS) running on low-power E-cores.

## 4. Battery, Thermal, Local RAG & P2P Sync
- **Intelligence-Per-Watt (`open-jarvis/OpenJarvis`, `5e15339ef6`, Apache-2.0):** Adopt Stanford OpenJarvis's local trace loop and energy-per-task telemetry (`mAh` / `tok/s/W` + `PowerManager` thermal status) in `NanoFusionEngine` to auto-evict models on `THERMAL_STATUS_MODERATE` or low battery.
- **On-Device Vector RAG (`asg017/sqlite-vec`, `04d28bd217`, Apache-2.0/MIT):** Link `sqlite-vec` into Orchestra Mobile's existing SQLite FTS5 `LocalMemoryDb` for instant offline semantic + lexical memory search.
- **Tailscale-Free P2P Offload (`n0-computer/iroh`, `8c8b4be4f9`, Apache-2.0/MIT):** Replace ADB/Tailscale bridge dependency with mutually authenticated Ed25519 QUIC P2P (`allowLaptop` privacy gate preserved).
