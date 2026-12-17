# AI Orchestra Alpha v0.0.1 — Known Limitations & Unresolved Hardware Tests

**Status:** Experimental Alpha Release Candidate (Phase 4 Freeze — Batch 6)  
**Branch:** `ci-validation`  
**First Ideology:** *Agents are not models.* Multiple specialist agents share one loaded inference model whenever appropriate.

---

## 1. Unresolved Physical Hardware Tests (`BLOCKED`)

The following capabilities require physical hardware, interactive desktop rendering, or licensed/approved local inference models and remain explicitly `BLOCKED` until physically executed:

| Test ID | Status | Why Blocked |
|---|---|---|
| `rtx5080-32gb-tuning` | `BLOCKED` | Requires target physical RTX 5080 Laptop GPU (16 GB VRAM) + 32 GB RAM laptop. Colab Tesla T4 results are strictly isolated by `hardware_key` and are never transferred to RTX 5080 claims. |
| `basalt-real-inference` | `BLOCKED` | Requires verified Basalt runtime on physical Blackwell GPU hardware (`basalt_capabilities_verified: false`). |
| `llama-real-inference` (target laptop) | `BLOCKED` | Validated on Google Colab Tesla T4 High-RAM (`Qwen3.5-35B-A3B-Q4_K_M`, 43.47 tok/s safe sweet spot, 52.78 tok/s peak), but not yet physically measured on the target RTX 5080 / 32 GB laptop. |
| `native-gui-rendering` | `BLOCKED` | Headless CI verifies desktop compilation, `clippy --all-targets`, and unit tests (`4/4`), but interactive native window rendering requires a physical desktop session. |
| `native-windows-vm-isolation` | `BLOCKED` | Untrusted code execution in `benchmark_quality.py` fails closed (`BLOCKED`) on Windows and any Linux environment lacking functional Bubblewrap (`bwrap`). Native Windows Sandbox / VM isolation requires an enabled Windows Sandbox host and approved disposable fixture. |
| `nvml-physical-accuracy` (CI) | `BLOCKED` (in CI) | GitHub Actions runners lack NVIDIA GPUs (`nvml` graceful fallback is verified in CI; physical `nvml.rs` accuracy was verified against `nvidia-smi` on Google Colab Tesla T4). |

---

## 2. Explicit Runtime & Protocol Limitations

- **Server-side inference cancellation (`server_side_cancellation_verified: false`):**
  - During an in-flight emergency condition, `orchestra-core` immediately closes the active client TCP socket (`TcpStream::shutdown(Shutdown::Both)` + drop in the same worker thread, zero abandoned background workers) and stops new task admission.
  - Closing the client HTTP/TCP socket is verified to be observed by the mock server (`server_saw_client_disconnect: true`), but **whether a real external inference server (`llama-server` or `basalt`) immediately aborts GPU token generation on client disconnect is unverified** until tested against a real inference server.
- **In-flight thermal protection scope:**
  - Synthetic emergency injection tests (`ORCHESTRA_TEST_MODE=1` + `--allow-synthetic-telemetry` + `ORCHESTRA_EMERGENCY_INJECT_MS`) verify bounded client cancellation and checkpoint preservation, **not** physical GPU thermal throttling under real sustained GPU load.
  - Independent physical telemetry (`mem()`) always remains active in `WaveMonitor` and cannot be disabled by synthetic scheduler traces.
- **Code evaluation sandbox on Windows:**
  - `benchmark_quality.py` refuses to execute untrusted model-generated Python without OS-level isolation. On Linux with `bwrap` and `scripts/sandbox.sh`, code runs in an unshared network/PID/mount namespace with `RLIMIT_AS`, `RLIMIT_CPU`, `RLIMIT_FSIZE`, and process-group kill on timeout. On Windows, `code_generation` reports `BLOCKED` (`correctness: null`) rather than falling back to direct host subprocess execution.
- **Dependency vulnerability audit:**
  - Automated `cargo-audit` runs in Linux CI against both locked `rust-core/Cargo.lock` and `desktop/Cargo.lock` and publishes the machine-readable RustSec report (`rustsec-audit.json`) with advisory database revision and retrieval timestamp. Uncontrolled dependency upgrades are intentionally avoided during the Phase 4 RC freeze; any reported advisories are documented in `SECURITY-AUDIT.md`.
- **Advisory-only optimizer:**
  - `orchestra-core optimize` remains strictly advisory-only and hardware-scoped (`hardware_key`). It never mutates live runtime settings automatically.
