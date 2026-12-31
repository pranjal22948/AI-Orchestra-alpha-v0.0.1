# AI Orchestra Omega Infinity — Distributed Compute Guide (V7)

## 1. Topology & Honest Current Status

AI Orchestra coordinates heterogeneous personal devices without exposing public ports or relying on third-party clouds:

| Node Role | Hardware | Current Verification Status | Primary Workloads |
| :--- | :--- | :--- | :--- |
| **Primary Dev Laptop** | Intel Core i5-1235U, 15 GiB RAM, no local NVIDIA GPU | **VERIFIED** (Linux x86_64, Rust Core, Tauri Desktop, Ollama CPU) | Orchestration, Rust Core, Wasmtime Code Mode, Cedar policy, SQLite Wiki, local `qwen2.5-coder:3b` |
| **Mobile Companion** | Google Pixel 10 (Tensor G5, 11.27 GiB RAM, Android 17 DEV) | **PARTIALLY VERIFIED** (ARM64 JNI, Gemini Nano, llama.cpp CPU verified; currently USB-disconnected) | Offline JARVIS, Gemini Nano, on-device Qwen2.5 0.5B, Loro CRDT sync |
| **RTX 5050 Blackwell Node** | Dedicated NVIDIA RTX 5050 host (separate machine) | **PREPARED / UNVERIFIED** (machine not yet reachable over Tailscale) | Conservative 1-request Blackwell GPU inference (Ollama/llama.cpp default, optional Basalt) |
| **Future RTX 5090 Workstation** | Future Intel Core Ultra 9 290HX Plus + NVIDIA RTX 5090 (32 GiB VRAM) | **UNVERIFIED (0% hardware acceptance)** | High-concurrency Basalt CUDA inference, 70B+ quantized models, Intel NPU + iGPU + dGPU quad-backend |

> **Important Distinction:** RTX 5050 Blackwell and RTX 5090 Blackwell are modeled and admitted **separately** in `rust-core/src/basalt.rs`. Orchestra never assumes RTX 5090 VRAM budgets (32 GiB) or high concurrency on an RTX 5050 host.

## 2. Trust & Synchronization Boundaries

- **Transport:** `iroh` 0.98.2 minimal QUIC (P2P NAT traversal) or authenticated private Tailscale tailnet. Zero public ports exposed.
- **Pairing:** `sha256-challenge-response-v1` single-use time-bounded invites (`omega cloud-invite` → `omega cloud-complete-pair`).
- **Session Revocation:** `omega cloud-revoke <device_id>` immediately terminates all active sessions (`SESSION_TERMINATED_BY_REVOCATION`).
- **Allowed Sync Namespaces (Loro CRDT, Ed25519-signed):** `user_notes`, `conversation_metadata`, `mission_summaries`, `episodic_memory`, `nonprivileged_knowledge`.
- **Forbidden Sync Namespaces (Never Synchronized):** `vault_secrets`, `shield_policies`, `execution_authority`, `unapproved_instructions`, `trusted_harness`, `active_mission_leases`.

## 3. Admission Flow

Before dispatching remote inference to a Blackwell node:
1. Run `scripts/rtx5050_preflight.sh` on the GPU host to measure actual `nvidia-smi` VRAM and host RAM.
2. Evaluate admission via `orchestra-core omega blackwell-admit "<gpu_name>" <vram_mib> <ram_mib> <model_mib> <kv_cache_mib>`.
3. If VRAM headroom is insufficient or unprobed (`0`), Orchestra automatically falls back to Ollama / `llama.cpp` or local CPU execution rather than crashing with CUDA OOM.
