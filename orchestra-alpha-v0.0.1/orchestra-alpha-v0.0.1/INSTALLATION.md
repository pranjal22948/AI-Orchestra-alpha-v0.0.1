# Installation Guide — AI Orchestra Alpha v0.0.1

## Prerequisites

- **Rust:** `1.89.0` or newer (`rustup toolchain install 1.89.0`)
- **Python:** `3.12` or newer (standard library only; no external `pip` packages required)
- **Linux Desktop Build Libraries (Ubuntu/Debian):**
  ```bash
  sudo apt-get update
  sudo apt-get install -y libgl1-mesa-dev libxkbcommon-dev libwayland-dev libx11-dev libxi-dev libxcursor-dev libxrandr-dev pkg-config bubblewrap
  ```
- **Inference Engine (Optional, for physical inference):** `llama.cpp` (`llama-server`) or Ollama running on loopback (`127.0.0.1`).

## Option 1 — Build from Source (Recommended)

```bash
git clone https://github.com/pranjal22948/AI-Orchestra-alpha-v0.0.1.git
cd AI-Orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1

# Build Rust runtime and desktop app with locked dependencies
cargo build --release --locked --manifest-path rust-core/Cargo.toml
cargo build --release --locked --manifest-path desktop/Cargo.toml
```

Binaries are produced at:
- Linux: `rust-core/target/release/orchestra-core` and `desktop/target/release/ai-orchestra-desktop`
- Windows: `rust-core\target\release\orchestra-core.exe` and `desktop\target\release\ai-orchestra-desktop.exe`

## Option 2 — Prebuilt Release Executables

Download the Linux (`orchestra-ubuntu-latest`) or Windows (`orchestra-windows-latest`) release artifacts from the GitHub Release page and verify the accompanying `.sha256` checksum before running.

## Verification

```bash
# Run Rust unit & integration tests
cargo test --locked --manifest-path rust-core/Cargo.toml
cargo test --locked --manifest-path desktop/Cargo.toml

# Run Python regression tests
python -m unittest discover -s tests -v

# Check hardware profile & hybrid offload planner
./rust-core/target/release/orchestra-core constrain-plan --profile config/hardware-profiles/l4-24g-constrained-to-rtx5080-14_5g.json --topology dense --model-gib 19.8 --layers 64 --ctx 2048 --concurrency 4
```

## Troubleshooting

- **`cargo build --locked` fails with toolchain version error:** Ensure Rust `1.89.0` is active (`rustup override set 1.89.0`).
- **Sandbox tests report `BLOCKED` on Windows or non-Bubblewrap Linux:** Expected fail-closed behavior. Install `bubblewrap` on Linux for OS-enforced untrusted code evaluation.
- **Port conflict on `8080`:** Override the monitoring/inference port via CLI flags to an unused loopback port (e.g., `18080`).
