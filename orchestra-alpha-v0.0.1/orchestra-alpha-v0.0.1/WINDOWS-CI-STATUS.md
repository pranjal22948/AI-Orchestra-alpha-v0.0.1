<!-- SPDX-License-Identifier: Apache-2.0 -->

# Windows CI & Remote Packaging Status (AI Orchestra 2.0)

Recorded: 2026-12-23.

## Current Status

- **Workflow file:** `.github/workflows/rust-ci.yml` already defines a 3-OS matrix (`ubuntu-latest`, `windows-latest`, `macos-latest`) building `rust-core` and `desktop`, running `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, `cargo build --release`, Python regression tests, secret/personal-path scanning, and uploading release executables as artifacts.
- **Execution status:** `BLOCKED / NOT_EXECUTED_REMOTELY` because the repository `origin` points to a local WSL path (`\\wsl.localhost\Ubuntu\home\colabuser\orchestra-development\AI-Orchestra`), not an external GitHub remote, and no push to GitHub has been authorized for `orchestra-2.0-dev` or `integration/stable-improvements`.
- **Native Windows compilation:** Disabled locally (`C:` `0.35 GB` free, no native Windows `rustc`/`cargo`).

## Windows-Specific Errors to Verify on `windows-latest`

1. **`tests/test_runtime.py::test_events`** — `WinError 32` (`The process cannot access the file because it is being used by another process`) during `tempfile.TemporaryDirectory` cleanup of `state.db` (SQLite handle not explicitly closed before tempdir exit on Windows).
2. **`tests/test_lifecycle_and_faults.py::test_http_429_retry_and_recovery`** — transient `WinError 10053` loopback connection abort on Windows.

## Linux vs Windows Distinction

Passing on Google Colab CPU (Linux) does **not** establish Windows compatibility. Merge into `main` and Windows release packaging remain gated on authorized `windows-latest` CI execution.
