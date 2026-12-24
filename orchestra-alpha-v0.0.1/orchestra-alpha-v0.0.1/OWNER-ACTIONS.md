<!-- SPDX-License-Identifier: Apache-2.0 -->

# Owner Action Queue

Items deferred during unattended overnight execution on 2026-12-25 (`orchestra-2.0-dev`).

| Priority | Action | Why Needed | Risk / Resource | Required for Core Alpha? |
|---|---|---|---|---|
| **P0** | Back up healthy data from `/mnt/btrfs-top` (all 9 verified handoff zips, `AI-Orchestra-Data/Audit`, `Config`, `Memory-Fabric`) to external storage, then investigate/recreate `/dev/nvme0n1p2` | `corruption_errs=1817`, 6 unreadable `.git/objects`, unreadable `PROGRESS.md`, 2 unreadable `.exe`s, duplicate `scripts` dir entry | Do **not** run `btrfs check --repair` before backup | Yes (for local dev safety) |
| **P1** | Approve downloading one small local Ollama model (e.g. `qwen2.5:1.5b` or `llama3.2:1b`, ~1–2 GiB) | Existing `qwen3.5:latest` (9.7B, `6.14 GiB`) leaves `< 2.2 GiB` available RAM out of `8.32 GiB` free | ~1–2 GiB disk on healthy volume; low RAM | Recommended (for live local + hybrid proof) |
| **P2** | Approve installing `rustup` / `rustc` / `cargo` on native Linux (after healthy storage is confirmed) | Currently missing from `PATH`; Rust builds & tests run remotely on GitHub Actions | ~1–2 GiB disk | No (CI already covers 3-OS Rust builds) |
| **P2** | Approve installing `uv` / `uvx` and completing interactive browser auth for Colab MCP | Required for live Colab notebook execution | Lightweight CLI + browser consent | No (optional) |
| **P3** | Approve OpenClaw disposable container test (using existing `podman` / `docker`) | `openclaw.rs` is implemented & unit-tested, not yet live-verified | Container image pull + loopback gateway | No (optional, disabled by default) |
| **P3** | Approve NVIDIA OpenShell / NOCA compatibility check in a disposable environment | Host has Intel Iris Xe (no CUDA GPU); OS sandbox not yet verified | Container image pull | No (optional) |
| **P4** | Review `orchestra-2.0-dev` CI artifacts and decide on promoting Core Alpha (`v2.0.0-alpha.1`) | Never auto-merged into `main` | Owner review | Yes (release decision) |
