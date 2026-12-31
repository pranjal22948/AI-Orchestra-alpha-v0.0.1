# GratisVPS-Class (1–2 GiB RAM) Micro Relay Deployment Guide

## Verified Platform Constraints
- **Typical Footprint:** `1–2 vCPU` (`x86_64` or `aarch64`), `1–2 GiB RAM`, `10–20 GiB` disk, strict CPU/IO fair-use limits.
- **Recommended Orchestra Profile:** **`micro-relay`** (`max_rss_mib: 256`, `llm_enabled: false`, `gui_enabled: false`).
- **Important:** Do **not** run local LLMs, WebKit, or heavy browser scraping on a 2 GiB VPS. Use it strictly as an authenticated coordination relay, mission queue, and encrypted Loro/Wiki sync peer.

## Deployment Steps (Owner-Authorized Only)
1. Confirm available memory (`free -m`) and configure a small swapfile (1 GiB) for spike safety if permitted by host kernel.
2. Copy the stripped `orchestra-core` `x86_64` headless server release (`ai-orchestra-headless-2.0.0-v16-linux-x86_64.tar.gz`) to `/usr/local/bin/orchestra-core`.
3. Install `deploy/cloud/orchestra-cloud.service` with default `ORCHESTRA_CLOUD_PROFILE=micro-relay`, `MemoryMax=512M`, `MemoryHigh=384M`, and `deploy/cloud/logrotate-orchestra.conf`.
4. Verify measured admission (`orchestra-core omega cloud-profile micro-relay`) and start `orchestra-cloud.service`.
5. Connect desktop/Android clients strictly via SSH tunnel or owner-authorized VPN. Treat the VPS as untrusted storage: keep private secrets local.
