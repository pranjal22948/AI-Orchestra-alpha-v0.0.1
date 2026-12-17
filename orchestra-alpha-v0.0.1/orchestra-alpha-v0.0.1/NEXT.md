# Alpha v0.0.1 — Rust infrastructure update

The previous Validation edition is retained. New Rust commands (experimental, not compiled in the packaging environment):

```
cargo check --manifest-path rust-core/Cargo.toml
cargo test --manifest-path rust-core/Cargo.toml
cargo run --release --manifest-path rust-core/Cargo.toml -- hardware
cargo run --release --manifest-path rust-core/Cargo.toml -- bench
cargo run --release --manifest-path rust-core/Cargo.toml -- monitor 8766
```

Open http://127.0.0.1:8766 for the new read-only telemetry view. Existing monitor.py retains the richer graphs and agent history. The Rust supervisor is an opt-in direct-child supervisor, not a replacement for adaptive.py yet. Syntax: `orchestra-core supervise RESERVE_MIB cpu|gpu PROGRAM [ARGS...]`. CPU mode explicitly permits absent GPU sensors; GPU mode requires a readable temperature below 82 C. It does not enforce process-tree isolation, disk guards or GPU selection; use the existing guarded launcher for production experiments. Never run untrusted executables.

Explicit model download (no registry changes): `python download_model.py HTTPS_URL FILE --sha256 EXPECTED_HASH --bytes EXACT_SIZE --accept-license`. Obtain the expected hash and size independently from a trusted publisher and review license and provenance. No models are bundled or downloaded by default.

## Validation
Python regression suite: 14 tests passed. Python compilation and shell syntax checks passed. Rust compiler unavailable; new Rust commands are uncompiled. Windows, WSL, native Linux GPU, Basalt and GUI runtime tests remain required. No measured speedup.

## Still open
Native NVML, AMD/Intel inference, complete Rust parity, full hardware benchmark migration, engine lifecycle and automatic Basalt tuning, installer certification, Windows sandboxing, and GPU validation. Existing one-command installers remain experimental. Do not interpret the short Rust benchmark as a thermal or GPU test.
