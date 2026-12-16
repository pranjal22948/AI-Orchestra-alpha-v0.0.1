# Installation & Troubleshooting Guide — AI Orchestra Alpha v0.0.1

## 1. Prerequisites
- **Python**: 3.10+ (standard library only).
- **Rust** (for building `rust-core` & `desktop`): pinned Rust `1.88.0` with `rustfmt` and `clippy`.
- **Storage Guard**: Ensure at least **10 GiB free** on the system drive and **15 GiB free** on the install drive before local Rust builds.
- **Linux desktop build deps** (Ubuntu/Debian): `libgl1-mesa-dev libxkbcommon-dev libwayland-dev libx11-dev libxi-dev libxcursor-dev libxrandr-dev pkg-config bubblewrap`.

## 2. Standalone Build & Verification
From the extracted `orchestra-alpha-v0.0.1/` root:
```bash
# 1. Verify archive integrity
sha256sum -c MANIFEST.sha256
# 2. Run Python regression suite (51 tests)
python3 -m unittest discover -s tests -v
# 3. Build & test Rust core and desktop (using committed lockfiles)
cargo test --locked --manifest-path rust-core/Cargo.toml
cargo test --locked --manifest-path desktop/Cargo.toml
cargo build --release --locked --manifest-path rust-core/Cargo.toml
cargo build --release --locked --manifest-path desktop/Cargo.toml
# 4. Run full model-free release validation
python3 validate_release.py --rust --output validation
```

## 3. Troubleshooting
- **Low disk space on `C:` (Windows)**: Extract and build on `D:` (or another drive with >= 15 GiB free); never bypass storage guards.
- **WSL memory mismatch**: Run `wsl --shutdown` in PowerShell if guest memory readings diverge from host RAM; WSL admission requires both host and guest memory telemetry.
- **Port 8080 conflict**: Change `base_url` in `config/settings.json` to an unused loopback port (e.g., `http://127.0.0.1:18080/v1`) and launch `llama-server --port 18080`.
- **Thinking models returning `reasoning-only` or `truncated`**: Only `completed` responses advance the DAG; incomplete responses are saved in `partial_results` so you can raise `output` in `config/settings.json` and resume with `--resume`.
- **Basalt on non-Blackwell GPU / Windows**: Basalt NVFP4 requires native Linux + NVIDIA Blackwell (`sm_120`). On Windows or non-Blackwell Linux (e.g., Tesla T4), `orchestra-core engines` routes automatically to `llama.cpp`.
