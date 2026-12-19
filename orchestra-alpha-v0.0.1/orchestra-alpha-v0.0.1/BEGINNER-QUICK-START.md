<!-- SPDX-License-Identifier: Apache-2.0 -->

# Beginner Quick-Start Guide — AI Orchestra v0.1.0-alpha

## 1. What AI Orchestra Does
AI Orchestra is a local-first AI runtime that coordinates specialist prompts, deterministic solvers, model residency, memory budgets, and verification over a **single shared local LLM** (via Ollama or `llama.cpp`).

## 2. Why Agents Share One Model
Loading a separate 8B or 14B model for every specialist role exhausts VRAM and causes 20+ second reload stalls. AI Orchestra keeps **one model loaded** whenever possible and switches specialist instructions, reasoning budgets, and verification rules in microseconds.

## 3. Supported Operating Systems & Hardware Requirements
| OS | Architecture | Minimum RAM | Recommended GPU | Notes |
|---|---|---|---|---|
| Linux | x86_64 | 16 GiB | NVIDIA 8–16 GiB VRAM (or CPU-only) | Supports Bubblewrap (`bwrap`) code isolation |
| Windows | x86_64 | 16 GiB | NVIDIA 8–16 GiB VRAM (or CPU-only) | Untrusted code eval fails closed (`BLOCKED`) |
| macOS | ARM64 (Apple Silicon) | 16 GiB Unified | Apple Silicon (Metal unverified) | Unsigned/un-notarized `.app` bundle |

## 4. Installation
Download the archive for your OS from the GitHub Release page and verify its SHA-256 checksum against `SHA256SUMS.txt`:
- Windows: `orchestra-v0.1.0-alpha-windows-x86_64.zip`
- Linux: `orchestra-v0.1.0-alpha-linux-x86_64.tar.gz`
- macOS ARM64: `orchestra-v0.1.0-alpha-macos-arm64.zip`

## 5. Model Selection (Ollama / `llama.cpp`)
- **8B tier (`qwen3:8b`, ~5.4–6.3 GiB VRAM):** Best energy efficiency and throughput for technical reasoning, JSON, and general tasks.
- **14B tier (`qwen3:14b`, ~9.2–10.3 GiB VRAM):** Higher accuracy on standalone coding tasks.
- **30B MoE hybrid (`qwen3:30b-a3b`, ~10.2 GiB VRAM with `num_gpu=26`):** Fits inside a 14.5 GiB VRAM / 32 GiB RAM budget by offloading excess expert layers to host RAM.

## 6. Running Your First Task
```bash
# Check version and hardware telemetry
./orchestra-core --version
./orchestra-core telemetry

# Stage 1 Zero-LLM deterministic calculation (runs locally with 0 GPU calls)
./orchestra-core unified-plan --task "Compute 16384 - 2048 - 1536" --resident-model qwen3:8b

# Execute against a local Ollama endpoint on loopback
./orchestra-core execute --endpoint http://127.0.0.1:11434/api/chat --model qwen3:8b --task "Explain why Q8_0 KV cache saves VRAM." --profile balanced
```

## 7. Desktop Usage
Launch `ai-orchestra-desktop` (or `AI Orchestra.app` on macOS) to view the Material 3 Expressive workspace: hardware telemetry, operating profiles (`gaming`, `eco`, `balanced`, `performance`, `deep`, `headless`), residency status, and task execution controls.

## 8. Headless Service Usage
```bash
./orchestra-core serve --bind 127.0.0.1:8787 --auth-token "replace-with-16-plus-char-token"
curl -H "Authorization: Bearer replace-with-16-plus-char-token" http://127.0.0.1:8787/api/resources
```

## 9. Benchmark Methodology & Current Limitations
- Every benchmark separates **dev**, **validation**, and **held_out** splits and records raw model responses, GPU energy (via `nvidia-smi`), wall time, and peak VRAM.
- On pure standalone 14B coding, direct single-agent inference (`45/48`, `93.75%`) still beats Orchestra's `42/48` (`87.50%`), so Orchestra preserves `single_agent_14b` as the pure-coding accuracy champion and uses `direct_inference` (`none_direct_code`) for 14B+ code tasks.
- See [KNOWN-LIMITATIONS.md](KNOWN-LIMITATIONS.md) before deploying.
