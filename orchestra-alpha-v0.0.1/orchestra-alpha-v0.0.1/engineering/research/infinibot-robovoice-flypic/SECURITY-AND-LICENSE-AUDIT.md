# Security & File-Level Licensing Audit — InfiniBot OS, RoboVoice OS & FlyPic OS

## 1. Repository License & Ancestry Verification

| Repository | Commit | License | Upstream Ancestry (Verified in `NOTICE`) | Excluded / Restricted Components |
| :--- | :--- | :--- | :--- | :--- |
| **`MrYungCEO/infinibot-os`** | `a54e00b53fa85952cf6b46c1cdc75a6d73c11daf` | `Apache-2.0` (Open-Core) | Forked from **Clawdbot / Moltbot** (`MIT`, Copyright (c) 2025 Peter Steinberger); vendors Excalidraw (`MIT`), OpenProse (`MIT`), Silero VAD (`MIT`), `onnxruntime-web` (`MIT`), `globe.gl` (`MIT`), MuJoCo (`Apache-2.0`), V-HACD (`BSD-3-Clause`) | **Proprietary (excluded from repo):** `src/fleet/**`, `deploy/fly/orchestrator/**`, Pro/Agency plugins (InfiniTrade, Solatrix, OmniClinic, FlyPic Pro, InfiCode, Droid Swarm, Products, RoboVoice Pro). **GPL-3.0 excluded:** `@whiskeysockets/baileys` (`libsignal`). **Conditional runtime:** `@img/sharp-libvips` (`LGPL-3.0`), `lightningcss` (`MPL-2.0`). **Trademarks:** "InfiniBot" not granted. |
| **`MrYungCEO/robovoice-os`** | `e008d238d3c9cd7f041736cb7ac463045c44b4df` | `Apache-2.0` (Open-Core) | Originated from **CoreWorxLab / robovoice** (`MIT`, Copyright (c) 2025 CoreWorxLab) + **LiveKit Starter Templates** (`MIT`, Copyright (c) 2025 LiveKit, Inc.) | **Non-Apache Model License:** `livekit-plugins-turn-detector` runtime weights (free ONLY with LiveKit Agents — **REJECT**). **LGPL-3.0:** `psycopg[binary]`, `@img/sharp-libvips`. **Commercial:** optional Picovoice wake-word, RoboVoice Pro/Cloud. |
| **`MrYungCEO/flypic-os`** | `fdb8f81833622a03eae5444b054a8a3bfc397e89` | `Apache-2.0` (Open-Core) | First-party Kingly Intelligence Systems, LLC (`jszip` MIT) | **LGPL-3.0:** `@img/sharp-libvips`. **Commercial:** `src/lib/suite-license.ts` Pro gating, FlyPic Pro workflows. |

## 2. Security Audit of Selected Components

1. **SSRF & Loopback Enforcement:**
   - `robovoice-os/src/robovoice/desktop_local.py` (`_ip_class`) explicitly blocks `169.254.169.254` (cloud metadata), link-local, multicast, and private IPs unless operator sets `ROBOVOICE_DESKTOP_LOCAL_ALLOW_PRIVATE=1`.
   - `flypic-os/src/lib/handoffs/suite-handoff.ts` defaults strictly to loopback (`127.0.0.1`, `localhost`, `::1`).
2. **Cryptographic Hygiene:**
   - `robovoice-os/electron/src/main/rvl1.ts` uses HKDF-SHA256 key derivation + HMAC-SHA256 + `timingSafeEqual` + 600s max TTL + explicit device/stage binding.
   - `infinibot-os/src/federation/pairing-code.ts` uses CSPRNG `randomBytes`, 40-bit Crockford base32, 10-min TTL, single-use redemption, and per-IP (5/min) + global (30/min) brute-force lockouts.
3. **Subprocess & Credential Isolation:**
   - `infinibot-os/src/agents/cli-backends.ts` strips provider API keys (`clearEnv`) before launching subscription-authenticated CLIs; when ported to Orchestra, MUST be combined with Paradev's strict env allowlist (`sandbox.rs`), Cedar policy, and `STRICT_OFFLINE` enforcement.
4. **Compliance Checklist:** Retain `Apache-2.0` `LICENSE`, `NOTICE` (including Peter Steinberger / Moltbot MIT and CoreWorxLab MIT attributions where applicable), mark modified files, and use **zero** InfiniBot/RoboVoice/FlyPic trademarks or brand assets.
