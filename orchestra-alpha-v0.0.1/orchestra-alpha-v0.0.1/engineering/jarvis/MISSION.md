# Project Genesis: JARVIS Infinity — Mission

Transform AI Orchestra into a completely local, voice-first, heterogeneous personal intelligence platform running natively on the owner's **Google Pixel 10 (`frankel_beta`, Tensor G5)** with optional Desktop/Mission coordination.

## Guiding Principles
- **Strict Offline First:** Full voice/tool/LLM/memory pipeline operates with laptop off and internet disconnected. Strict Offline fails closed with zero external fallback.
- **Honest Capability Reporting:** Clearly distinguish **LIVE** (`Gemini Nano`, `Qwen2.5 0.5B llama-server`, `Reflex`, `TTS/STT`), **UNBUILT** (`Vulkan libggml-vulkan.so`), and **UNSUPPORTED** (`Direct TPU GGUF delegate`).
- **Safety Invariants:** Preserve `/mnt/btrfs-top` read-only (`corruption_errs=1817`), `>= 4 GiB` available laptop RAM, `0 B` `/swapfile`, no root/bootloader changes, no AICore modifications, zero personal data in archives.
