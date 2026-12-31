# Oracle Cloud Infrastructure (Ampere A1 ARM64) Deployment Guide

## Verified Platform Constraints
- **Architecture:** `aarch64` (`linux/arm64`) — Oracle Cloud Ampere A1 Flex (`VM.Standard.A1.Flex`).
- **Always Free Allocation (subject to OCI regional capacity & current Oracle terms):** Up to 4 OCPUs and 24 GiB RAM total across tenancy (typical single-VM allocation: 2 OCPUs / 12 GiB RAM, 47–200 GiB block volume).
- **Recommended Orchestra Profile:** `full-personal-cloud` (`8–12 GiB` RAM) or `standard-cloud` (if sharing the VM with other services).

## Deployment Steps (Owner-Authorized Only)
1. Provision an Ubuntu 24.04 LTS or Oracle Linux 9 `aarch64` instance with **SSH key-only auth** and **zero public ingress on port 7878** (only SSH 22 or owner-authorized WireGuard UDP port).
2. Transfer the verified `orchestra-core` Linux `aarch64` binary (or compile natively on the ARM64 host with `cargo build --release -j 2` using Rust 1.89.0).
3. Install `deploy/cloud/orchestra-cloud.service` into `/etc/systemd/system/`, set `ORCHESTRA_CLOUD_PROFILE=full-personal-cloud`, `MemoryMax=6G`, `MemoryHigh=5G`, and install `deploy/cloud/logrotate-orchestra.conf`.
4. Verify admission & health:
   ```bash
   sudo -u orchestra /usr/local/bin/orchestra-core omega cloud-profile full-personal-cloud
   sudo systemctl enable --now orchestra-cloud
   ```
5. Pair devices via `orchestra-core omega cloud-invite` over an encrypted tunnel. Never open port `7878` to `0.0.0.0/0`.
