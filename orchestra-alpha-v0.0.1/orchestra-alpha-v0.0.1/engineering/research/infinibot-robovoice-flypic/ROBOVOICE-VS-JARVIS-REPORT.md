# RoboVoice OS & InfiniBot Local Voice vs AI Orchestra JARVIS — Deep Evaluation

- **RoboVoice Repository:** `https://github.com/MrYungCEO/robovoice-os`
- **Verified Commit / Version:** `e008d238d3c9cd7f041736cb7ac463045c44b4df` (`v0.4.0`, `Apache-2.0`)
- **Upstream Ancestry:** Originated from **CoreWorxLab / robovoice** (`MIT`, `Copyright (c) 2025 CoreWorxLab`) + **LiveKit Starter Templates** (`MIT`, `Copyright (c) 2025 LiveKit, Inc.`).
- **License Caveats Caught:** `livekit-plugins-turn-detector` downloads model weights at runtime under the **LiveKit Model License** (free ONLY with LiveKit Agents, NOT general Apache-2.0 redistribution); `psycopg[binary]` and `@img/sharp-libvips` are `LGPL-3.0`; optional Picovoice client wake-word is commercial.

## 1. Architecture & Sub-Second Latency Reality Check

| Dimension | RoboVoice OS (`e008d238`) | InfiniBot Local Voice (`a54e00b5`) | Orchestra V18.2 JARVIS (`0627e1ae`) |
| :--- | :--- | :--- | :--- |
| **Runtime Topology** | Electron + loopback `livekit-server` binary/Docker + Python `livekit-agents` + Speaches (Faster-Whisper) + Kokoro/Piper + Ollama | Node.js gateway + `stt-guard.ts` + Speaches/Whisper.cpp/browser Whisper + Kokoro TTS | Native Rust/Tauri IPC + warm-resident Python `sherpa-onnx` (Silero VAD + Moonshine Tiny INT8 + Kokoro INT8) + Ollama + PipeWire |
| **100% Offline CPU?** | `docker-compose.cpu.yaml` defaults to **Groq Cloud LLM** + Piper TTS; true local requires LiveKit server + Speaches + Ollama | Yes (with local Whisper + Kokoro) | **Yes — verified 100% offline** (`STRICT_OFFLINE` + live PipeWire) |
| **Measured Local Latency (Intel i5-1235U CPU)** | **UNVERIFIED CLAIM** ("sub-second" relies on cloud Groq or GPU; full LiveKit + Speaches stack adds WebRTC + HTTP hop) | Pure TS guard: `<1 ms` (`63/63` tests in `1.06s`) | **MEASURED (live 2027-01-01):** Silero VAD `14.1–50.2 ms`, Moonshine ASR `47.0–135.8 ms`, Ollama `1.5b` LLM `778.8–2,933.5 ms`, Kokoro TTS `2,071.6–3,873.3 ms`, Voice-to-First-Audio `3,347.7–5,158.6 ms` |
| **STT Accuracy & Noise Guard** | Relies on Faster-Whisper/Speaches | **`silence-trim.ts` + `transcript-guard.ts` + `vocabulary.ts`** — lenient dBFS trim (never empties clip), n-gram repeat collapse, hallucination strip, product-name rewrite | Moonshine Tiny INT8: `0.000` WER on 2/3 turns, `0.571` WER on numeric phrase ("twelve times twelve" → "128 to Miss 12") — **needs silence-trim + vocabulary guard!** |
| **Wake-Word Engine** | `src/robovoice/stt/wake_word_gated.py`: **OpenWakeWord ONNX** (`80 ms` / `1280` samples @ 16kHz), `LISTENING ↔ ACTIVE` state machine + `set_agent_busy()` timer pause | Gateway phrase / client VAD | Local Moonshine phrase wake-word (`2/2` pos, `0/1` neg verified) — can be upgraded with `WakeWordGatedSTT` state machine |
| **TTS Failover & Sample-Rate Safety** | `src/robovoice/tts/failover.py` (`classify_tts_error`, `VoiceHealth`, `speak_with_fallback`) + `src/robovoice/audio/output_rate.py` (`output_sample_rate`, `resample_to_output`) | Persona-toned parallel `voice-ack.ts` (`ACK_DELAY_MS = 700`) | Fixed 24kHz Kokoro INT8 -> PipeWire sink (`alsa_output`) |
| **Device Auth & SSRF Safety** | `electron/src/main/rvl1.ts` (HKDF-SHA256 + HMAC-SHA256 stage tokens, **verified PASS**) + `src/robovoice/desktop_local.py` (`_ip_class` blocks `169.254.169.254`) | Loopback gateway auth | Orchestra Shield + Cedar + SSRF guard |

## 2. Exact Voice Modules Selected for Orchestra JARVIS

1. **`REUSE_DIRECTLY` / `PORT_TO_RUST` (Apache-2.0, InfiniBot):** `src/shared/stt/silence-trim.ts` (lines 1–258), `transcript-guard.ts` (lines 1–306), `vocabulary.ts` — **63/63 isolated Vitest passed**. Eliminates Moonshine/Whisper silence hallucinations, repetition loops, and domain-term mishearings.
2. **`PORT_TO_RUST` (Apache-2.0, InfiniBot):** `src/gateway/voice-fast-path.ts` (lines 1–56) + `src/gateway/voice/voice-ack.ts` (`ACK_DELAY_MS = 700`) — skips tool-schema prefill on conversational voice turns and speaks varied non-blocking acknowledgements only when tool work exceeds 700 ms.
3. **`ADAPT` (Apache-2.0, RoboVoice):** `src/robovoice/tts/failover.py` (lines 1–379, **4/4 isolated Python checks passed**) — `classify_tts_error` + `VoiceHealth` circuit breaker for offline/fallback TTS resilience.
4. **`ADAPT` (Apache-2.0, RoboVoice):** `src/robovoice/audio/output_rate.py` (lines 1–119) — decorator-chain sample-rate inspection & dynamic resampling to prevent 1.84x pitch/speed distortion on Bluetooth/ALSA sink switches.
5. **`ADAPT` (Apache-2.0, RoboVoice):** `src/robovoice/stt/wake_word_gated.py` (lines 41–180) — `LISTENING ↔ ACTIVE` state machine with `set_agent_busy()` silence-timer pause (adapt pattern to Orchestra's ONNX pipeline without importing `livekit`).
6. **`REJECT`:** `livekit-server` daemon, `livekit-agents`, `livekit-plugins-turn-detector` (non-Apache model license), `psycopg[binary]` (LGPL-3.0), Electron shell, and cloud-only STT/TTS plugins.
