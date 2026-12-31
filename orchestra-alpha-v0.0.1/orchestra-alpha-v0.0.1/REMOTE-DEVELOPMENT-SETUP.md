<!-- SPDX-License-Identifier: Apache-2.0 -->

# Remote-First Development Setup

Local `C:` (<1 GiB free) and `D:` (Btrfs via WinBtrfs v1.10.0 with confirmed CRC read error on local `PROGRESS.md`) are **off-limits for active development writes and artifact downloads** until the owner independently resolves filesystem integrity.

## Source of Truth
- Repository: `https://github.com/pranjal22948/AI-Orchestra-alpha-v0.0.1`
- Active branch: `orchestra-2.0-dev` (recovery PR #4: `recovery/iter12-automation-openclaw`)
- Build/test truth: GitHub Actions 3-OS CI (`ubuntu-latest`, `windows-latest`, `macos-latest`)

## Authorized Remote Environments
1. **GitHub Actions (primary CI & release builds):** Every push/PR runs Python regression tests, secret/path scan, `rustfmt`, `clippy -D warnings`, Rust core & desktop tests, Linux CLI smoke tests, RustSec audit, and cross-platform release builds. Keep artifacts in GitHub Actions remote storage while local drives are impaired.
2. **Google Colab CPU (bounded remote editing/tests):** Temporary only (not 24/7 hosting). Always push Git checkpoints before disconnecting.
3. **GitHub Codespaces (optional):** Requires `codespace` scope on the GitHub CLI token (`gh auth refresh -h github.com -s codespace`). Do not activate paid billing without owner approval.

## Reproducible Bootstrap (Remote Linux Host)
```bash
git clone -b orchestra-2.0-dev https://github.com/pranjal22948/AI-Orchestra-alpha-v0.0.1.git
cd AI-Orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1
cargo test --locked --manifest-path rust-core/Cargo.toml
cargo test --locked --manifest-path desktop/Cargo.toml
python3 -m unittest discover -s tests
```