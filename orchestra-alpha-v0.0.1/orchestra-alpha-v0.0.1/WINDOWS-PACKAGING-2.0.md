<!-- SPDX-License-Identifier: Apache-2.0 -->

# AI Orchestra 2.0 — Native Windows Packaging Procedure

Status: **Procedure documented; native Windows build NOT executed in Iteration 4** because `cargo`/`rustc` are not installed on native Windows PATH and `C:` has only `0.43 GB` free.

> Do **not** overwrite the existing working Generation XIX Windows test package (`D:\AI-Orchestra-Windows-Test`). Always stage 2.0 packages into a new versioned directory on `D:` (e.g., `D:\AI-Orchestra-2.0-Package\`).

## 1. Prerequisites (Single-Commit Reproducible Build)

- Native Windows Rust toolchain (`rustc` / `cargo` >= 1.88, MSVC ABI) with `CARGO_HOME` and `CARGO_TARGET_DIR` set on `D:` (to protect `C:`).
- Clean checkout at the exact target commit (e.g., `orchestra-2.0-dev`).
- Verify `git status --short` is empty before building.

## 2. Build Commands (PowerShell)

```powershell
$env:CARGO_TARGET_DIR = "D:\orch20-win-target"
$root = "D:\AI-Orchestra-Dev\workspace\AI-Orchestra\orchestra-alpha-v0.0.1\orchestra-alpha-v0.0.1"

cargo build --release --locked --manifest-path "$root\rust-core\Cargo.toml"
cargo build --release --locked --manifest-path "$root\desktop\Cargo.toml"
```

## 3. Package Layout

Stage into `D:\AI-Orchestra-2.0-Package\ai-orchestra-2.0.0-alpha.1-windows-x86_64\`:

- `ai-orchestra-desktop.exe` (from `D:\orch20-win-target\release\`)
- `orchestra-core.exe` (from `D:\orch20-win-target\release\`)
- `config\shield-policy.example.json`
- `LICENSE`, `NOTICE`, `THIRD-PARTY-NOTICES.md`
- `VERSION.txt` (exact Git commit hash, build timestamp, `rustc --version`)
- `SHA256SUMS.txt` (SHA-256 of every packaged file)
- `Launch-Orchestra.ps1` (sets `ORCHESTRA_CORE_BIN` to sibling `orchestra-core.exe` and launches `ai-orchestra-desktop.exe` with the workspace root argument)

## 4. Dependency Checks & Troubleshooting

- **Missing MSVC linker:** Install Visual Studio Build Tools (C++ workload) on a drive with sufficient space.
- **OpenCode connectivity on Windows:** Native Windows OpenCode is installed as `opencode.cmd` (`opencode v2.6.6`). Prefer same-platform loopback (`http://127.0.0.1:4099`) rather than crossing WSL NAT.
- **`uvx` on Windows:** Present at `%USERPROFILE%\AppData\Roaming\Python\Python312\Scripts\uvx.exe`.
- **SmartScreen / unsigned binary:** Alpha packages are unsigned; verify `SHA256SUMS.txt` before execution.
- **Low `C:` free space:** Never leave `CARGO_TARGET_DIR` or `%TEMP%` build artifacts on `C:`.
