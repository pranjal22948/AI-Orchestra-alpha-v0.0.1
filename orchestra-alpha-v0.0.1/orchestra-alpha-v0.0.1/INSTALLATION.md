<!-- SPDX-License-Identifier: Apache-2.0 -->

# Installation Guide — AI Orchestra v0.1.0-alpha

## Prerequisites

- **Prebuilt Binaries:** No compiler required. Verify SHA-256 checksums against `SHA256SUMS.txt`.
- **Optional Inference Engine (for LLM tasks):** Ollama (`http://127.0.0.1:11434`) or `llama.cpp` (`llama-server` on `127.0.0.1:8080`). Stage 1 deterministic tasks run without an LLM.
- **Building from Source:** Rust `1.89.0+`, Python `3.12+`, and on Linux:
  ```bash
  sudo apt-get update
  sudo apt-get install -y libgl1-mesa-dev libxkbcommon-dev libwayland-dev libx11-dev libxi-dev libxcursor-dev libxrandr-dev pkg-config bubblewrap
  ```

## Option 1 — Prebuilt Release Archives (Recommended)

- **Windows (`x86_64`):** Extract `orchestra-v0.1.0-alpha-windows-x86_64.zip` (`orchestra-core.exe`, `ai-orchestra-desktop.exe`).
- **Linux (`x86_64`):** Extract `orchestra-v0.1.0-alpha-linux-x86_64.tar.gz` (`orchestra-core`, `ai-orchestra-desktop`).
- **macOS (`ARM64`):** Extract `orchestra-v0.1.0-alpha-macos-arm64.zip` (`orchestra-core`, `ai-orchestra-desktop`, unsigned `AI Orchestra.app`).
  - *Note:* `AI Orchestra.app` is unsigned and un-notarized.

## Option 2 — Build from Standalone Source

```bash
unzip orchestra-v0.1.0-alpha-source.zip
cd orchestra-v0.1.0-alpha

cargo build --release --locked --manifest-path rust-core/Cargo.toml
cargo build --release --locked --manifest-path desktop/Cargo.toml

# Verify
./rust-core/target/release/orchestra-core --version
cargo test --locked --manifest-path rust-core/Cargo.toml
cargo test --locked --manifest-path desktop/Cargo.toml
python3 -m unittest discover -s tests -v
```
