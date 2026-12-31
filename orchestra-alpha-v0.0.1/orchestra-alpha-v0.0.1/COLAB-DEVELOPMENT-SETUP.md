<!-- SPDX-License-Identifier: Apache-2.0 -->

# Google Colab CPU Development Setup (AI Orchestra 2.0)

Recorded: 2026-12-23.

## Purpose

Moves computationally intensive Rust compilation, clippy, unit tests, integration tests, and Python regression checks off the Windows laptop (`C:` `0.35 GB` free, recent Ubuntu WSL read-only error) onto a **Google Colab CPU runtime** (no GPU allocated for ordinary development).

## Local Prerequisites (Read-Only / Lightweight)

- Compact Git bundle created on `D:` (never `C:`):
  `D:\AI-Orchestra-Dev\transfer\orchestra-2.0.bundle` (`0.93 MB`, SHA-256 `797C8088FA6EF5D08936A6B1598CECE257F08315B45655B1C0B4717A1A52616B`).
- Existing Colab CLI in WSL (`~/colab-cli-venv/bin/colab`) or native Windows Colab MCP (`%USERPROFILE%\AppData\Roaming\Python\Python312\Scripts\uvx.exe`, revision `b9ab3899e0f1fa493390b1fd6d54aa2e464ecdf1`).
- **No GPU allocated**: `colab new -s orchestra-cpu-dev` (omitting `--gpu` and `--tpu` allocates CPU).

## Remote Workspace Layout

- Workspace: `/content/orchestra-development/AI-Orchestra`
- Cargo target dir: `/content/orch-cargo-target`
- Rust toolchain: `1.89.0` (`minimal` profile + `rustfmt`, `clippy`) matching `.github/workflows/rust-ci.yml`.
- Linux desktop headers installed via `apt-get`: `libgl1-mesa-dev`, `libxkbcommon-dev`, `libwayland-dev`, `libx11-dev`, `libxi-dev`, `libxcursor-dev`, `libxrandr-dev`, `pkg-config`, `bubblewrap`.
- Reports saved remotely: `/content/orchestra-env-report.json`, `/content/remote-build-report.json`.

## Preserved Refs in Bundle

- `orchestra-2.0-dev` (`5997ee1`)
- `integration/stable-improvements` (`b43125e`)
- `main` / `origin/main` (`0d6f423`)
- `refs/backups/main-before-stable-integration` (`0d6f423`)
- Tags `v0.1.0-alpha`, `v0.0.1-alpha`

## Security Rules

- Never place authentication tokens, API keys, or private credentials in notebook cells, logs, or committed files.
- Never allocate a GPU unless performing actual model inference or GPU benchmarks.
- Never create unauthenticated public tunnels.
