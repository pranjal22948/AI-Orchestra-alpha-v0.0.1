# Project Genesis — Blockers & Honest Offline Disclosures

## Offline Dependency Absences (Not Downloaded Without Approval)
- **`androidx.biometric`:** Absent from local `~/.gradle/caches/modules-2/files-2.1/`. BiometricPrompt approval gate deferred until approved network dependency fetch.
- **`androidx.glance`:** Absent from local `~/.gradle/caches/modules-2/files-2.1/`. Jetpack Glance home-screen widget deferred until approved dependency fetch.
- **Android NDK / `llama.cpp` Android / LiteRT / ExecuTorch:** Absent locally; zero unapproved model weights transferred to Pixel 10 (`qwen2.5:0.5b` stays on laptop RAM-backed `/tmp/ollama-models`). On-device intelligence currently uses `ReflexEngine.kt` (deterministic zero-LLM); **real LLM token streaming** runs from laptop `qwen2.5:0.5b` to Pixel 10 over authenticated `adb reverse tcp:8787 tcp:8787`.

## Preserved Platform Constraints
- **Damaged Btrfs (`/mnt/btrfs-top/...`):** `corruption_errs=1817` — strictly read-only evidence.
- **Remote Wireless (Tailscale / WireGuard):** Design documented; public remote exposure remains **disabled** by default. Development uses `adb reverse` loopback only.
- **Host safety:** `>= 4 GiB` available RAM, `0 B` `/swapfile`, zero unapproved downloads/installs/repairs.
