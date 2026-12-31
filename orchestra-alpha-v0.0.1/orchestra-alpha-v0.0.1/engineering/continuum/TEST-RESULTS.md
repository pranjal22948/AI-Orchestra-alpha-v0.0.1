# Verified Test Results Ledger (Phase III — `v2.0.0-alpha.2` RC @ `963fde6`)

| Suite | Scope | Result | Classification |
|---|---|---|---|
| `rust-core` (`cargo test --release --offline --locked`) | `188` unit + `10` `cli_2_0.rs` + `5` `challenger_security.rs` + `6` `challenger_concurrency_gguf.rs` = `209` tests (`4.178s`) | `209/209 PASS` | Unit + CLI Integration |
| `desktop-next/src-tauri` (`cargo test --release --offline --locked`) | `15` unit tests (incl. Forge `.aws`/`.gnupg`/read-block, `/proc/<pid>/cmdline`, `ActiveRequests`, `Memory-Fabric`) (`2.514s`) | `15/15 PASS` | Tauri IPC Unit |
| `desktop-next` (`tsc --noEmit`) | All TypeScript & Svelte wrapper interfaces (`0.775s`) | `PASS (0 errors)` | Static Check |
| `desktop-next` (`vitest run`) | `10` test files (`challenger_security.test.ts` 4, `core` 4, `m2_aie` 6, `m3_memory_workflow` 6, `m4_ui` 10, `m5_security` 6, `motion` 3, `security` 3, `vault` 2, `workflow` 6) = `50` tests (`0.868s`) | `50/50 PASS` | Frontend Unit |
| `desktop-next` (`vite build`) | Production Svelte 5 + Vite 6.4.6 bundle (`4160` modules, `0` warnings, `4.41s`) | `PASS` | Build |
| Python `unittest` (`python3 -m unittest discover -s tests`) | `76` tests (`13.665s`; skipped test is Windows/sandbox host check) | `75 passed / 1 skipped` | Python Runtime & Sandbox |
| `soak_phase2.sh 20` | 20 iterations across VEX FTS5, Memory Fabric, live GGUF, Sentinel+`bwrap`, Vault, 5-node DAG, Forge Git, `/proc` telemetry | `20/20 PASS` (`20.028s`, `+288 KiB` RSS, `+288 KiB` PSS, `0` stray procs) | Stability Soak |
| `qa_gui.sh` (Isolated Xvfb) | Multi-resolution (`1280x720`, `1366x768` dark/light, `1920x1080`, `2560x1600`) across all workspaces | `48/48 PASS` (`0` failed, light-theme visual inspection verified) | Native GUI Visual E2E |
| `qa_gui_functional.sh` (Isolated Xvfb) | `Compute 42 * 13 -> 546` (`0 tok`), restart persistence, Automation DAG (`0 tok`), `0` leftover procs | `4/4 PASS` | Functional E2E |
| Live `qwen2.5:0.5b` Streaming + Mid-Stream `Stop` (FUSE AppImage, Ollama `127.0.0.1:11435`) | Deterministic `42 * 13 = 546` (`3 ms`, `0 tok`), `Paris` (`1035 ms`, `2 tok`), live `ollama-stream` -> `chat-token` -> `Stop` (`status="cancelled"`, `tokens_used=null`, `1525 ms`, partial text preserved, `0` orphans), Observatory RSS `467.5 MiB` / PSS `298.1 MiB` | `PASS` | Live Inference + Streaming Cancel E2E |
| Isolated Xvfb Fluidity MP4 | `fluidity-p3-1366x768.mp4` (`24 fps` H.264 across workspaces) | `PASS` (`1.8 MiB <= 5 MiB`) | Motion Evidence |
| `AI-Orchestra-Next-2.0.0-alpha.2-x86_64.AppImage` (`test_appimage.sh`) | `7.1 MiB` (`7,494,136` B, SHA-256 `ce6c25299c9daec4872d0dfaae4c35151a8b5f3b5c9b4b15ca26c795a1342da5`, commit `963fde6`), FUSE + `--appimage-extract-and-run`, `4/4` functional + `48/48` multi-res, bundled `orchestra-core` CLI (`hardware` + `workflow-run-demo`), `BUILD-MANIFEST-2.0.0-alpha.2.txt` (`rustc 1.89.0`, `v24.8.0`), archived in `/home/rd/Downloads/ORCHESTRA-CONTINUUM-PHASE3-VERIFICATION.zip` | `PASS` | Release AppImage E2E |
