<!-- SPDX-License-Identifier: Apache-2.0 -->

# Overnight / Native-First Engineering Report — 2026-12-25

## Summary
- **Base commit:** `d455b73` (`orchestra-2.0-dev`)
- **Workspace:** `/tmp/orchestra-work` (`tmpfs`, RAM-backed — **zero writes to Btrfs `/dev/nvme0n1p2`**)
- **Toolchain:** Pinned Rust `1.89.0` (`rustc`, `cargo`, `rustfmt`, `clippy`) in `/tmp/rustup` + `/tmp/cargo` (`1.5 GiB / 7.7 GiB` tmpfs, `7.1 GiB` RAM available). Redundant `stable` toolchain removed.
- **GitHub Actions:** Run `51657408491` (`a9b2e79`) cancelled per owner instruction (`dont run it in github` / `do it locally`). All further verification performed locally on CachyOS.

## Commits & Changes (Verified Locally)
1. `95a801f` — Cross-platform XDG/macOS/Windows storage (`validate_storage_path`, `resolve_platform_config`), Linux DRM/swap hardware detection (`cuda_available: false` for Intel Iris Xe), `config/storage-config.linux.example.json`, `NATIVE-LINUX-INTEGRATION.md`, `LOCAL-INFERENCE-RESULTS.md`, `OWNER-ACTIONS.md`.
2. `ab0ee3d` — **Security fix (`SEC-18-01`, MEDIUM):** Replaced string-splitting `is_loopback_http()` in `openclaw.rs` with strict `reqwest::Url::parse` (blocking userinfo bypass `http://127.0.0.1@evil.example` and query/fragment injection, fixing portless IPv6 loopback) and added `.no_proxy()` + `.redirect(Policy::none())` so bearer tokens cannot leak off-loopback.
3. `1696d51` — `rustfmt` wrap in `storage.rs`.
4. `a9b2e79` — `rustfmt` wrap in `openclaw.rs` + `DEFECT-REGISTER.csv`.
5. Local commit (not pushed to avoid triggering GitHub Actions) — fixed integer-division assertion in `platform::tests::parse_swap_meminfo_mib_computes_used_swap` (`32090`).

## Local Verification Results (100% PASS)
- `cargo fmt --check` (`rust-core`): **PASS**
- `cargo clippy --all-targets --locked -- -D warnings` (`rust-core`): **PASS**
- `cargo test --locked` (`rust-core` unit tests): **`136 passed; 0 failed`** (`5.20s`)
- `cargo test --locked --test cli_2_0` (CLI integration tests): **`7 passed; 0 failed`** (`1.40s`)
- Root Python suite (`python3 -m unittest discover -s tests`): **`10 passed; 0 failed`** (`0.007s`)
- Nested Python suite (`python3 -m unittest discover -s tests`): **`76 passed; 0 failed; 1 skipped`** (`13.63s`)

## Host Storage & Runtime Notes
- `/dev/nvme0n1p2` Btrfs remains read-only for forensics at `/mnt/btrfs-top` (`corruption_errs=1817`, up from `1705` during read-only checksum scan of known corrupted files; `0` read/write/flush/generation errors).
- Ollama `0.34.2` is running on loopback `http://127.0.0.1:11434` with `qwen3.5:latest` (`9.7B Q4_K_M`, `6.14 GiB`). Unattended inference was safely deferred because `6.14 GiB` weights out of `8.32 GiB` available RAM would fall below the `4.0 GiB` safety floor. See `OWNER-ACTIONS.md`.

## Next Development Task
Verify `desktop/` locally in `/tmp` if desired, or pull an owner-approved small Ollama model (`qwen2.5:1.5b` / `llama3.2:1b`) for safe CPU local inference and genuine cloud-supervised-local hybrid testing.
