# Project Omega — Physical Pixel 10 Return Acceptance Checklist

Run these tests immediately when the Pixel 10 (`58051FDCR00A4Z`) reconnects:

- [ ] **1. Install `v2.0.0-omega.3`** (`AI-Orchestra-Mobile-2.0.0-omega.3-release-r8.apk`, bundles all 7 stripped `arm64-v8a` JNI + Vulkan `.so` libs).
- [ ] **2. Verify `LlamaNativeEngine.librariesLoaded == true`** in `Compute` tab (both `llama.cpp CPU (JNI ARM64)` and `llama.cpp Vulkan GPU` show **`LIVE`**; `GPU Layer Offload` slider `0..28` enabled!).
- [ ] **3. Self-Contained USB-Disconnected Qwen Test:** Unplug USB, open `Chat` → `Qwen` (`gpuLayers=0`, `threads=6`), send prompt, confirm ChatML streaming works **without ADB or `llama-server`**.
- [ ] **4. Vulkan GPU Benchmark on PowerVR DXT-48-1536:** Compare `gpuLayers=0` (CPU only), `gpuLayers=8`, `gpuLayers=16`, and `gpuLayers=28` (max offload) — record `ttft`, `pp tok/s`, `tg tok/s`, peak PSS, battery temp, and thermal headroom. (Keep CPU fallback if Vulkan is slower or unstable.)
- [ ] **5. `Web → Gemini Nano` Cited Synthesis:** Verify live answer with `https://open-meteo.com/` / Wikipedia URLs + retrieval timestamp in `Phone First` mode.
- [ ] **6. `Strict Offline` Block Regression:** Confirm `Web` chip fails closed (`privacy_gate · 0ms · 0 tok`).
- [ ] **7. Memory Manager Persistence:** Save note → FTS5 search → `am force-stop` → relaunch → confirm note survived → delete → export JSON.
- [ ] **8. Airplane-Mode Human Voice E2E:** Tap orb → speak English + Hindi/Hinglish → confirm `SpeechRecognizer` transcript → local `JarvisTools`/`GeminiNano` → spoken `TextToSpeech` reply → test **Interrupt**.
- [ ] **9. `VoiceInteractionService` Opt-In:** Open `More` → `Default Assistant Settings` → verify AI Orchestra appears in system Digital Assistant picker.
