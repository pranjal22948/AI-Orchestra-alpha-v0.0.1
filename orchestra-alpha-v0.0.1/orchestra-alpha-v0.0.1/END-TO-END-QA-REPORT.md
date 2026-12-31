<!-- SPDX-License-Identifier: Apache-2.0 -->

# End-to-End QA, Security & Performance Report

Date: 2026-12-25. Branch: `orchestra-2.0-dev`. Base commit: `44bd748`.

## 1. Automated Regression Matrix (Native CachyOS, `/tmp` tmpfs)

| Suite | Result |
|---|---|
| `rust-core` (`cargo fmt --check`, `clippy -D warnings`) | **PASS** |
| `rust-core` unit tests | **159 passed, 0 failed** |
| `rust-core` CLI integration tests (`cli_2_0.rs`) | **10 passed, 0 failed** |
| `desktop` (`cargo fmt --check`, `clippy -D warnings`) | **PASS** |
| `desktop` unit + headless `egui::Context::run()` tests | **22 passed, 0 failed** |
| Python root suite (`tests/`) | **10 passed, 0 failed** |
| Python nested suite (`tests/`) | **76 passed, 0 failed, 1 skipped** |
| **Total automated tests** | **277 passed, 0 failed, 1 skipped** |

## 2. Live Adversarial & Security Probes (Actual Built `orchestra-core`)

| Probe | Result |
|---|---|
| `bad-schema` (`{"schema":"evil/9",...}`) | **PASS** (rejected `rc=1`) |
| `secret-in-node` (`api_key=leak123` in payload) | **PASS** (rejected `rc=2`) |
| `cycle-reject` (`a -> b -> a`) | **PASS** (rejected `rc=2`) |
| `approval-bypass-attempt` (`permissions_granted: true` + `requires_approval: true`) | **PASS** (blocked `rc=2`) |
| `bad-gguf-magic` (`NOPE`) | **PASS** (rejected `rc=1`) |
| `gguf-u64-max-bomb` (`tensor_count = u64::MAX`) | **PASS** (rejected `rc=1`) |
| Rootless Bubblewrap (`bwrap`) canary isolation test | **PASS** (`FS_ISOLATION_OK`, `NET_ISOLATED`) |

## 3. Measured Wall-Clock CLI Latencies (Debug Binary, i5-1235U)

| Command | Exit Code | Wall Time (ms) | Stdout Bytes |
|---|---:|---:|---:|
| `aie-backends` | 0 | **1.89 ms** | 1,415 |
| `aie-plan --target rtx-5080-laptop-64g --params-b 14` | 0 | **1.85 ms** | 968 |
| `aie-plan --target intel-iris-xe-16g --params-b 70` | 0 | **1.72 ms** | 821 |
| `workflow-run-demo --payload "QA Bench"` | 0 | **1.89 ms** | 724 |
| `ollama-models` (live loopback HTTP to `ollama 0.34.2`) | 0 | **3.93 ms** | 680 |

## 4. Graphical Screenshot Verification (Blocked Honestly)
- `Xvfb`, `xvfb-run`, `xdotool`, `weston`, `cage`, `dogtail`: **not installed** on host.
- `grim` and `import` exist but were **not** run to avoid capturing the owner's active Hyprland desktop.
- **Minimal owner-approved install if isolated X11 screenshots are desired later:** `sudo pacman -S xorg-server-xvfb xdotool` (plus software GL if needed).
- Headless `egui::Context::run()` tests verify layout/tessellation/non-panic only — **not** visual aesthetics.

## 5. Host Safety & Storage Health
- Workspace: `/tmp/orchestra-work` (`tmpfs`, `2.9G / 7.7G`, `38%`).
- RAM / Swap: `7.5 GiB` available RAM; `zram0`: `2.5 GiB`; disk-backed `/swapfile`: **`0B`**.
- `btrfs device stats /`: unchanged at **`corruption_errs=1817`** (`0` read/write/flush/generation errors).
- Live `qwen3.5:latest` (`6.14 GiB` weights) was **not** loaded to preserve the `4 GiB` RAM safety floor.
