<!-- SPDX-License-Identifier: Apache-2.0 -->

# Local Product & Ecosystem Integrations — AI Orchestra Alpha v0.0.2

AI Orchestra is **local-first** with zero mandatory cloud dependencies. Every integration uses loopback (`127.0.0.1`) HTTP endpoints and preserves the First Ideology (*agents are not models — share one loaded model*).

## 1. OpenAI-Compatible Local Endpoints (`llama-server` / Ollama)
- Point `config/runtime.json` (`base_url`) to any loopback OpenAI-compatible server:
  - `llama.cpp`: `http://127.0.0.1:18080/v1`
  - `Ollama`: `http://127.0.0.1:11434/v1`
- Orchestra enforces loopback-only SSRF validation (`endpoint()`) and bounded header/body limits.

## 2. `llama-swap` Integration
- Run `llama-swap` on loopback (e.g., `http://127.0.0.1:9292/v1`) to manage on-demand model switching behind a single OpenAI-compatible port.
- Configure `base_url: "http://127.0.0.1:9292/v1"` in Orchestra; `ResidencyManager` tracks model reuse so all active specialists share the currently loaded model without thrashing.

## 3. OpenCode Integration
- OpenCode can target the same local `llama-server` / `llama-swap` loopback endpoint while Orchestra handles background specialist DAG reviews (`orchestra-core run ... --adaptive-controller`) and hardware-aware scheduling via `GET http://127.0.0.1:8765/api/advisory`.

## 4. Headless Server API
- Run `orchestra-core monitor 8765` on headless Linux servers (Ubuntu/Debian/Fedora/Arch/CachyOS/WSL2) to expose read-only JSON telemetry, residency, scheduler traces, and advisory recommendations on `127.0.0.1:8765`.
