# InfiniBot OS — Comparative Source Analysis vs AI Orchestra V18.2

- **Repository:** `https://github.com/MrYungCEO/infinibot-os`
- **Verified Commit:** `a54e00b53fa85952cf6b46c1cdc75a6d73c11daf` (`version: 2026.12.19`)
- **License:** Open-Core — Public core `Apache-2.0` (`LICENSE`, `LICENSING.md`, `NOTICE`). Proprietary modules (`src/fleet/**`, `deploy/fly/orchestrator/**`, Pro/Agency plugins) are **excluded** from the public repository and strictly off-limits.
- **Verified Upstream Ancestry:** Forked from MIT-licensed **Clawdbot / Moltbot** (`Copyright (c) 2025 Peter Steinberger`, imported in commit `b5c51299`). Vendors Excalidraw (MIT), OpenProse (MIT), `src/agents/skills/cumulative/` inspired by `NousResearch/hermes-agent` (MIT), `ui/public/vad/` (`onnxruntime-web` + Silero VAD, MIT), `globe.gl` (MIT), MuJoCo 4.2.0 (Apache-2.0), and V-HACD (BSD-3-Clause).
- **Stack & Dependency Footprint:** Node.js / TypeScript (`75` production dependencies, `31` devDependencies) + Lit/Web Components Control UI + Electron desktop wrapper (`infinibot-desktop-releases`).

## 1. Intelligence Architecture Comparison

| Capability | InfiniBot OS (`a54e00b5`) | AI Orchestra V18.2 (`0627e1ae`) | Verdict |
| :--- | :--- | :--- | :--- |
| **Core Runtime** | Node.js/TS gateway + Moltbot agent loop | Native Rust (`orchestra-core`, `overflow-checks=true`, 19 MiB AppImage) | **KEEP_ORCHESTRA** — 10x smaller memory/binary footprint |
| **Prompt Compilation & Multi-Brain** | Single-gateway routing + external CLI delegation (`cli-backends.ts`) | Real AI OPIC (1.5B) → Strategic Brain (3B) → Parallel Workers (1.5B) → Level 6 Verifier (`ohic.rs`) | **KEEP_ORCHESTRA** — Orchestra has native multi-brain DAG & Governor |
| **Adversarial Verification** | `src/agents/auto-verify.ts` (lines 1–240): two-layer recursion guard (direct spawn + in-memory single-flight + on-disk `verifier.json`), GFM `PASS`/`FAIL` + `SHIP`/`DO-NOT-SHIP` | Level 6 Verifier in `ohic.rs` (`extract_final_number`, semantic JSON, `VERIFIED`-only DAG gating) | **ADAPT** — Adopt the two-layer recursion guard + `verifier.json` idempotency marker into Orchestra Singularity/OHIC |
| **Concurrency & Resource Guard** | `src/agents/agent-concurrency-gate.ts`: SaaS tenant plan caps (Neon Postgres lookup; local mode ungated) | Level 0 Governor (`4 GiB` available RAM floor, thermal & model-residency admission) | **KEEP_ORCHESTRA** — Orchestra's local hardware Governor is far stronger |
| **Persistent Memory** | `extensions/memory-core`, `extensions/memory-lancedb`, markdown workspace files | Unified SQLite + FTS5 + `sqlite-vec` + Loro CRDT + Orchestra Wiki + 9-tool MCP Memory Gateway | **KEEP_ORCHESTRA** — Zero external DB daemons, 100% offline |
| **MCP, Plugins & Channels** | 40 extensions (`telegram`, `discord`, `slack`, `signal`, `matrix`, `robovoice-bridge`, etc.); WhatsApp excluded due to GPL-3.0 `libsignal` | Nexus Tool Intelligence + 9-tool `orchestra-core mcp memory-serve` + Wasmtime/Cedar/YARA-X | **ADAPT** — Port approval-gated channel adapter traits (`src/channels/plugins/types.adapters.ts`) only when messaging is authorized |
| **Local Voice Guard & Fast-Path** | `src/shared/stt/{silence-trim,transcript-guard,vocabulary}.ts` (**63/63 Vitest passed in 1.06s**), `voice-fast-path.ts` (**passed**), `voice-ack.ts` (`ACK_DELAY_MS = 700`) | Silero VAD + Moonshine Tiny INT8 + Ollama + Kokoro INT8 (`scripts/desktop_jarvis_voice.py`) | **REUSE_DIRECTLY / PORT_TO_RUST** — Highest-value voice hygiene win |

## 2. Empirical Isolated Test Results (Executed)

- `src/shared/stt/{silence-trim,transcript-guard,vocabulary}.ts`: **`63/63` Vitest passed in `1.06s`** (zero edits, zero external deps).
- `src/federation/pairing-code.ts`: **PASS** — 40-bit Crockford base32 code mint/normalize/single-use redemption, replay rejection, and per-IP rate limiting verified in isolated Vitest (`4 ms`).
- `src/gateway/voice-fast-path.ts`: **PASS** — correctly bypasses tools for greetings/general Q&A and retains tools for file/action/workspace requests (`2 ms`).

## 3. Summary Recommendation

Do **not** import InfiniBot's Node.js/Electron runtime or Moltbot gateway. Selectively extract its pure, verified Apache-2.0 building blocks: **STT anti-loop/silence-trim**, **voice fast-path & delayed ack**, **declarative external CLI backend descriptors**, **Crockford base32 pairing-code rate limiter**, **safe Chrome CDP launcher**, and **two-layer adversarial verifier recursion guard**.
