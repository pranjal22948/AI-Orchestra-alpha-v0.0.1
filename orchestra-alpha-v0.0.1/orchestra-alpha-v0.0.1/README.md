## Phase 4 Batch 3 — Unified hybrid admission, live adaptive scheduling, thinking-model handling, and hardened optimizer (Alpha v0.0.1)

- **First Ideology preserved**: *Agents are not models.* Multiple specialist roles share one loaded inference model with explicit KV-cache, RAM, and VRAM accounting.
- **Unified Hybrid RAM+VRAM Admission (`rust-core/src/engine.rs`)**: `plan_moe_offload_detailed()` and `orchestra-core plan-offload` jointly account for available host RAM, OS reserve, WSL host RAM, existing RAM/VRAM allocations, heterogeneous per-layer expert sizes, KV cache, compute buffers, runtime overhead, load peak memory, mmap vs resident weights, and host/GPU safety margins using checked arithmetic. Plans are explicitly labeled `estimated` (distinct from `observed` and `validated_sustained`) and fail closed on unknown telemetry, insufficient RAM/VRAM, or overflow.
- **Engine Capability Verification (`orchestra-core engines`)**: Probes engine version and GPU compute capability where available, marks unverified Basalt capabilities explicitly (`basalt_capabilities_verified: false`), preserves `llama.cpp` fallback without auto-launching incompatible models, and documents preallocated KV-pool behavior.
- **Live Adaptive Scheduler (`rust-core/src/scheduler.rs`, `main.rs`)**: `orchestra-core run` now maintains a persistent `AdaptiveScheduler` across the entire DAG, honoring slot limits, context/KV pool, RAM/VRAM headroom, CPU/GPU temperature, telemetry freshness, WSL host memory, and operating profiles; writes structured traces to `data/rust/scheduler-trace.json` and exposes paused states cleanly while preserving checkpoints.
- **Hardened Optimizer Evidence (`rust-core/src/optimizer.rs`, `orchestra-core optimize`)**: Requires explicit `evidence_class` (`synthetic`, `mock`, `physical-measured`, `operator-attested`), rejects missing temperature/memory/status or inconsistent peak vs end-of-test memory, records full hardware/workload provenance, and ranks advisory proposals via multi-factor scoring (`completed_answer_rate >= 0.80`, accuracy, stability, peak VRAM headroom, throughput, latency). Strictly hardware-scoped (Colab T4 evidence is never transferred to RTX 5080).
- **Thinking-Model Support (`rust-core/src/main.rs` & `orchestra.py`)**: Separates `answer` and `reasoning`, classifies responses into `completed`, `reasoning-only`, `truncated`, `empty`, `failed`, or `cancelled`, performs 1 bounded retry on `reasoning-only`, gates optional `reasoning_budget` behind explicit `supports_reasoning_budget`, and refuses to let incomplete `reasoning-only` or whitespace responses masquerade as completed outputs.
- **Desktop & Dashboard Integration (`desktop/src/main.rs`, `monitor.py`, `platform.rs`)**: Exposes read-only loopback `/api/advisory` and desktop advisory buttons (Engine advisor, Optimizer advice, Scheduler trace) clearly distinguishing physical vs simulated hardware.

## Phase 4 Batch 1 — Rust-native adaptive core (Alpha v0.0.1)

- **New Rust modules in `rust-core/src/`** (Python reference implementations retained; `Cargo.lock` dependencies unchanged):
  - `resource.rs`: Unified RAM/VRAM/OS-reserve/thermal/storage/telemetry-freshness accounting (`None` never treated as unlimited; RAM and VRAM tracked separately) plus clearly labeled simulation profiles (`cpu-16`, `legion-32`, `i5-1235u-16gb`, `cpu-8gb`, `cpu-32gb`, `legion-rtx5080-32gb`, `workstation-64gb`).
  - `kv_budget.rs`: Architecture-aware KV-cache and context memory estimator (`orchestra-core kv-budget WEIGHT CTX SLOTS`) with conservative fallbacks when model metadata is absent.
  - `scheduler.rs`: Adaptive concurrency scheduler (`orchestra-core simulate-scheduler`) with immediate thermal/memory scale-down, hysteresis + cooldown on scale-up, model-grouped batching, and starvation prevention.
  - `advisor.rs`: Rust-native model advisor (`orchestra-core recommend ROOT [--scenario NAME] [--headless]`) verified for deterministic parity with `model_recommend.py` without modifying `config/model-recommendations.json` or `config/models.example.json`.
- **Phase 3 follow-ups resolved**: `validate_release.py` now validates Linux Bubblewrap network isolation with both a reachable host TCP listener (positive control outside sandbox) and a blocked connection inside `sandbox.sh` (negative control); `rust-core run --resume` batches initial SQLite `activity` updates in a single transaction and skips HTTP client initialization when all roles are already completed; `benchmark_compare.py` reports both in-process and CLI subprocess `--resume` timings.

## Phase 3 reliability, security, and benchmark additions (Alpha v0.0.1)

- **Cross-platform runtime consistency**: `runtime.run_lock()` accepts `pathlib.Path` or `str`; `local_open()` and `orchestra.request()` enforce local HTTP endpoints without credentials, redirects, queries, or fragments; `snapshot()` uses explicit UTF-8 reads and canonicalizes repository paths. Both Python and `rust-core` configure SQLite `busy_timeout=5000` and tolerate corrupted checkpoint rows during `--resume`.
- **Process lifecycle & fault tolerance**: `adaptive.supervise()` and `rust-core supervise` support graceful termination, local health checks (`--health-url`), and bounded restart policies (`--max-restarts`, `--restart-window`) with restart-loop protection. Both Python and Rust backends perform bounded retries on HTTP `429` (respecting capped `Retry-After`) while preserving immediate checkpointed failure on `503`. The Rust desktop GUI cancels and cleans up child processes on stop or exit (`Drop`).
- **Monitoring & security validation**: `monitor.py` and `rust-core monitor` expose `sampled_at` and `telemetry_age_seconds` without inventing missing GPU sensors, tolerate malformed SQLite rows, and keep `/api/*` restricted to loopback `Host` headers. `validate_release.py` tests Bubblewrap workspace, environment, outbound network, PID namespace isolation, and fail-closed behavior when `bwrap` is absent.
- **Comparative benchmark**: Run `python3 benchmark_compare.py --trials 5` (Windows: `python benchmark_compare.py --trials 5`) for CPU-only and loopback-mock Rust vs Python comparisons (startup latency, scheduler overhead, JSON/SQLite/SHA-256/memory copy, 10-role mock DAG, `--resume` recovery, peak RSS, and idle monitor RSS). Never implies GPU inference speedups.

## Model recommendations (new)

Run `python3 model_recommend.py` (Windows: `python model_recommend.py`) for a read-only hardware shortlist. Use `--scenario legion-32` for an explicitly simulated 32 GiB / RTX 5080 scenario and `--benchmark` for operator-attested comparable local evidence. See [MODEL-RECOMMENDATIONS.md](MODEL-RECOMMENDATIONS.md). The original registry is unchanged.

# AI Orchestra Alpha v0.0.1 - reliability and validation edition

**Start with [RELEASE-STATUS.md](RELEASE-STATUS.md).** It supersedes historical instructions below, including Rust version, lockfile workflow, storage guards, monitor state and validation claims. Run `python3 validate_release.py --output validation` (Windows `python`) for model-free tests. No models or drivers needed. Preserve model registry.

# Rust infrastructure update — Alpha v0.0.1

See [NEXT.md](NEXT.md) for new Rust commands, model download and validation limits. Existing Windows, Linux and headless setup instructions follow.

# AI Orchestra Alpha v0.0.1 — Validation Edition

Native Windows, Linux desktop, headless Linux and WSL2 source release. No models are bundled or changed. Rust core is experimental; Python remains the fallback.

## Quick start (no model needed)
Windows PowerShell: `python readiness.py`, then `powershell -File run-tests.ps1`, then `python monitor.py`. For installation use `powershell -NoProfile -ExecutionPolicy RemoteSigned -File install.ps1 -Profile Benchmark -InstallDir D:\AI-Orchestra -Yes` after freeing system storage. Linux: `bash install.sh --profile desktop --yes` or `bash install.sh --profile headless --yes`. Preview with `--dry-run` (Windows `-DryRun`). Run `bash run-tests.sh` from any directory using its absolute path. Add `--rust` to test Rust. Dashboard: http://127.0.0.1:8765.

## WSL and storage
Run `wsl --shutdown` in Windows PowerShell before retesting if memory readings appear inconsistent; this stops all distributions. WSL memory is guest memory, not guaranteed host headroom. Set `.wslconfig` memory only after considering host RAM; on a 16 GiB host start around 8 GiB for GUI testing. Keep Windows system drive free; virtual disk capacity is not physical capacity. Do not bypass storage guards. `bash check-ram.sh` reports readiness separately from inference suitability. `bash scripts/setup-gpu.sh` checks NVIDIA and PCI visibility. WSL uses the Windows NVIDIA driver, not a Linux kernel display driver. No NVIDIA GPU is required for GUI or mock tests.

## Model-free testing
Run `python3 mock_inference.py` (Windows `python mock_inference.py`) in one terminal, then run the normal orchestra CLI against a disposable Git repository in another terminal with `--profile eco --state /path/to/private-test-state`. Default endpoint is port 8080; stop any real engine first. Mock output is explicitly labelled and cannot validate intelligence or GPU speed. `--fail` simulates HTTP 503; `--delay` simulates latency. Resource admission still applies. Rust: `cargo check --manifest-path rust-core/Cargo.toml` and `cargo test --manifest-path rust-core/Cargo.toml`.

## Profiles and CPU fallback
16 GiB or CPU-only: eco, one stream. 32 GiB GPU: start with one or two streams, 64 GiB: up to four after measured fit. Keep the configured RAM reserve; do not lower it merely to pass preflight. `python3 preflight.py --allow-cpu --model /path/model.gguf --engine /path/llama-server --launch` explicitly permits CPU fallback if estimated fit passes. CPU-only llama.cpp build: `cmake -S . -B build -DGGML_CUDA=OFF`; `cmake --build build --config Release -j2`. Linux manual launcher accepts `GPU_LAYERS=0`. Basalt requires a verified configuration and remains experimental. Model weights must be acquired separately; review license and verify published SHA256 using diagnostics.py. No automatic downloads or bundled compiler binaries.

## Tools and validation
`bash scripts/setup-tools.sh` previews package installation; `--yes` executes with root or sudo. Debian/Ubuntu, Arch/CachyOS and Fedora paths provided. `readiness.py` is a heuristic, not a performance benchmark. `preflight.py` retains legacy score and adds workload readiness. Missing sensors remain unknown. Native Windows, Rust compilation, GUI rendering, live inference and physical GPU tests remain unverified in this release. See existing documentation below for other commands.

---
# AI Orchestra Alpha v0.0.1 — Rust cross-platform development edition

Native Windows and Linux source release. WSL is optional. No models are downloaded by setup; the model registry is unchanged. Windows and Rust core compilation are not yet verified.

## Windows quick start

Extract to a folder on D: if possible. In PowerShell inside that folder:

```powershell
powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File .\install.ps1 -Profile Benchmark -InstallDir D:\AI-Orchestra -Yes
```

Requires at least 10 GiB free on the system drive and 15 GiB on the destination; MSVC may require more. Setup installs missing development dependencies, builds and tests the Rust core and desktop, applies the detected RAM profile and creates a shortcut. If PATH or MSVC setup requires a restart, rerun the installer. Preview with `./install.ps1 -DryRun`. Profiles currently share baseline dependencies. External inference engines and models are separate.

From the installed directory:

```powershell
.\launch-desktop.ps1
.\launch-rust-core.ps1 telemetry
python monitor.py
python machine_bench.py --run
```

Dashboard: http://127.0.0.1:8765. For additional physical sensors, install LibreHardwareMonitor from its official release and enable its WMI provider where available. Native Windows Basalt is not supported by this release; use llama.cpp. Linux sandbox scripts are not Windows security boundaries. Do not run untrusted generated code.

## Linux desktop or headless

```bash
bash install.sh --profile desktop --yes
# Or, on Ubuntu Server / CachyOS:
bash install.sh --profile headless --yes
```

Automatic dependency paths: apt, pacman and dnf. Headless skips desktop compilation but builds the Rust core. Other distributions require manual dependencies. Use `bash launch-desktop.sh` or `bash launch-rust-core.sh telemetry`. Basalt remains experimental and requires a verified local configuration. See ADAPTIVE.md for engine launch examples. WSL sensor access is partial; do not bypass thermal guards.

## Rust migration and troubleshooting

Desktop telemetry and review submission now invoke the Rust core. The Rust core uses a separate `data/rust` database to avoid mixing incompatible checkpoints with Python. The browser dashboard defaults to Python state; use `python monitor.py --help` to select the Rust state directory if supported. Hardware benchmarking, engine supervision, web dashboard and legacy backend remain Python. Windows Rust telemetry uses PowerShell CIM and NVIDIA CLI, not native NVML. Linux PSI is unavailable on Windows. Windows STATE.md replacement is not atomic; SQLite remains the checkpoint source. No performance gain or complete feature parity has been demonstrated.

To report a build error, run `cargo test --manifest-path rust-core/Cargo.toml` and `cargo build --release --manifest-path desktop/Cargo.toml` and send the complete first error plus `rustc --version`, `cargo --version` and OS. On Windows use `2>&1 | Tee-Object build.log` to capture output. Do not include credentials or private project contents.

Validation in authoring environment: nine Python tests passed; Linux shell syntax checked. Rust compiler, Windows, GPU and GUI runtime were unavailable. This is an experimental source release, not a certified installer.

## Earlier documentation (Linux-focused; superseded where conflicting)
# AI Orchestra — Alpha v0.0.1

Experimental, review-first local AI orchestration for Linux. Target: RTX 5080 laptop, 16 GB VRAM, 32 or 64 GB RAM. No GPU or distribution integration tests have been performed. Do not use with sensitive repositories or production workloads. No claim of OOM-proof operation.

## Adaptive edition quick start

See [ADAPTIVE.md](ADAPTIVE.md) for headless setup, 32 GB policy, supervised Basalt and llama.cpp launch, and limitations. `bash install.sh --profile headless --yes` installs baseline Linux dependencies without a desktop.

## 1. Distribution prerequisites

Use a supported x86-64 Linux release with Python 3.10+, Git, CMake, a C++ compiler, NVIDIA proprietary driver and a CUDA toolkit compatible with your driver and GPU. Install the driver using your distribution's documented NVIDIA procedure (Secure Boot may require signing). Verify `nvidia-smi` and `nvcc --version`. CUDA is not needed for CPU-only builds.

Choose your distribution family (package names may vary by release):

| Family | Base packages |
|---|---|
| Ubuntu, Debian, Mint, Pop!_OS, Kali, Zorin | `sudo apt install python3 git cmake build-essential bubblewrap curl` |
| Fedora, RHEL, Rocky, Alma | `sudo dnf install python3 git cmake gcc-c++ make bubblewrap curl` |
| Arch, CachyOS, EndeavourOS, Manjaro | `sudo pacman -Syu python git cmake base-devel bubblewrap curl` |
| openSUSE | `sudo zypper install python3 git cmake gcc-c++ make bubblewrap curl` |
| Alpine | `sudo apk add python3 git cmake build-base bubblewrap curl bash` (musl: CUDA/vendor binaries may not work; use a supported glibc distro for GPU inference) |
| Void | `sudo xbps-install -S python3 git cmake base-devel bubblewrap curl` |
| Gentoo | `sudo emerge --ask dev-lang/python dev-vcs/git dev-build/cmake sys-apps/bubblewrap net-misc/curl` plus compiler toolchain |
| NixOS | `nix shell nixpkgs#python3 nixpkgs#git nixpkgs#cmake nixpkgs#gcc nixpkgs#gnumake nixpkgs#bubblewrap` (configure NVIDIA/CUDA declaratively; sandbox mount script needs adaptation for /nix/store) |

Immutable systems (Silverblue, Bazzite, SteamOS): use a supported development container or distro-specific package layering; GPU passthrough and nested user namespaces must be configured separately. Other Linux distributions: install equivalent prerequisites via their package manager. Universal Linux compatibility cannot be guaranteed. The new optional installer installs packages after approval.

## 2. Build the baseline engine

```
git clone https://github.com/ggml-org/llama.cpp.git
cd llama.cpp
cmake -S . -B build -DGGML_CUDA=ON
cmake --build build --config Release -j4
```

For CPU-only use `-DGGML_CUDA=OFF` and set `GPU_LAYERS=0`. Obtain a compatible GGUF model from a trusted source, verify its license and checksum. Start with a modest 7B–14B quantized coding model; larger models and modified checkpoints require separate fit and quality testing. No model weights or third-party binaries are bundled.

## 3. Run

Extract ZIP, enter this directory, then:

```
export LLAMA_SERVER=/absolute/path/llama.cpp/build/bin/llama-server
export MODEL=/absolute/path/model.gguf
./scripts/start-engine.sh
```

In another terminal:

```
python3 orchestra.py /absolute/path/to/git/repo 'Review architecture and suggest improvements' --profile balanced
```

Use `--resume` with the same task, repository and configuration to reuse completed checkpoints. Use `--state /private/path` for separate project state. State includes source-derived findings; protect it with filesystem permissions. The default workflow reads selected tracked files and produces proposals, not edits. Review output before applying changes. Secret filtering is heuristic, not a guarantee; use a sanitized checkout. Do not expose inference port publicly.

## 4. Profiles and context

Eco/deep/cyber-lab: one request; balanced: two; performance: up to four; gaming: refuses inference (stop engine manually to release memory). Scheduler checks available RAM, GPU free memory and temperature between batches. It pauses on low RAM or high temperature, and reduces concurrency on low/unknown VRAM. It does not reserve GPU memory or predict exact KV allocations. Default server pool is 16,384 tokens across four slots, not 131K. Prompt byte cap is a conservative heuristic, not tokenizer accounting. Change engine and config together. Begin small and monitor logs for truncation/OOM. Restart server with lower context or smaller model after OOM.

## 5. Optional model routing

Install llama-swap from its official release repository. Copy `config/llama-swap.example.yaml`, replace all /ABS paths, verify schema and ${PORT} support against your installed version. Stop standalone server, launch `llama-swap --config /path/to/config.yaml --listen 127.0.0.1:8080`. Set `deep` in settings.json to `local-deep`. Scheduler runs main tasks before the deep audit; docs then return to main. TTL is engine/proxy-dependent. Basalt is NOT integrated: its current CLI, model packs and context semantics have not been verified. Use llama.cpp baseline first.

## 6. OpenCode optional integration

Install OpenCode using its official installation instructions. Back up existing project config, copy `config/opencode.example.json` to project `opencode.json` and copy `agents/*.md` into the agent directory supported by your installed OpenCode version (commonly `.opencode/agents/`). Validate config against that version. Profiles are read-only and deny shell/edit; OpenCode is a separate client, not controlled by the Python scheduler. Do not run both concurrently during baseline testing.

## 7. Verification and isolation

Install ruff, mypy, pytest and optionally semgrep as system-visible executables (distribution packages or an explicitly mounted dedicated environment; home-local pipx binaries are intentionally not visible). Run `./scripts/verify_gate.sh /path/to/sanitized/checkout`. Python gate is manual and fails on missing tools; Semgrep requires local `.semgrep.yml`. Other languages need project-specific checks. Sandbox is read-only, no network, no home mount; it may fail on distributions that disable unprivileged user namespaces or use nonstandard library layouts. Do not bypass isolation to make untrusted code run. Project files themselves are visible, including secrets if present: sanitize first. No resource/cgroup limits are implemented. Git worktree helper: `./scripts/worktree.sh /repo /absolute/new-worktree agent/example`. Worktrees are not security boundaries. No automatic patch application or merging.

## 8. Benchmark and validation

```
python3 -m unittest discover -s tests
python3 benchmark.py --streams 1 2 4 > benchmark.jsonl
nvidia-smi dmon
```

Benchmark measures end-to-end aggregate completion throughput including queue/prefill, not decode-only speed or TTFT. Missing API usage counters produce zero token counts. Six streams can be tested explicitly but measure queueing with a four-slot server. Compare identical tasks and manually record correctness, test pass rate, peak memory and thermal behavior. No performance figures are promised.

## 9. Implementation status

Implemented: 16 role definitions, 10-role fixed dependency workflow, batch admission checks, SQLite checkpoints, generated STATE.md, keyword-ranked tracked-file retrieval, optional phase-based routing configuration, profiles, manual sandbox/gate/worktree helpers, HTTP benchmark and sample OpenCode configuration. Not implemented: automatic code edits, dynamic DAG planning, automatic verification gate integration, exact tokenizer/KV accounting, Tree-sitter/LSP/vector index, native Basalt benchmark, streaming TTFT, continuous telemetry, automatic engine restart or gaming unload, enforced OpenCode scheduler integration. Only two local unit tests and shell syntax checks were run; no live engine or sandbox test. Alpha status is intentional.

## Machine preflight (run before setup)

`python3 preflight.py --report machine-report.json` performs a read-only assessment without installing packages. Score is a heuristic out of 100 (GPU 40, RAM 25, CPU 15, disk 10, tools 10), not a measured speed benchmark. Missing prerequisites or resource pressure override the score. After installing approved prerequisites, run `python3 preflight.py --model /path/model.gguf --engine /path/llama-server --report machine-report.json`. To explicitly launch, add `--launch`; CPU fallback requires `--allow-cpu`. The recommended profile caps client concurrency; the existing server retains four slots for compatibility. Use the printed profile with orchestra.py. Model file size plus 3 GiB is only a rough fit estimate; actual KV cache and runtime allocations vary. No automatic downloads or system modifications. GPU 0 only; disk score refers to project filesystem. Run real benchmarks after launch. Exit 2 means blocked. No GPU testing has been performed.

### RAM speed and power preflight
The report now includes configured and rated DIMM speed (MT/s, when SMBIOS exposes it), GPU draw and reported power limits (W), CPU package power constraints (when Linux powercap exposes them), and power supply status. Run `python3 preflight.py --report machine-report.json`. Missing readings are null or empty, not zero. Optional manual `sudo dmidecode --type 17` can reveal RAM speed; the script never elevates privileges. GPU power limits are not necessarily advertised TGP; CPU package constraints are not rated TDP. Verify rated TGP, TDP and adapter wattage from OEM specifications. Whole-system AC wattage requires a wall meter; battery power is not wall power. Battery operation or an enforced GPU limit below 75 W caps the recommended profile at Eco (heuristic); the capacity score is unchanged. No power settings are modified. Actual loaded power and speed require a separate workload benchmark.

## Whole-machine benchmark (experimental)
Before installation run `python3 machine_bench.py` for inventory, then on AC power run `python3 machine_bench.py --run --directory /path/to/test/filesystem`. This performs short SHA-256 CPU tests (one thread and up to 16), a Python memory-copy test, and a temporary 128 MiB file write/fsync and cached read. These are workload proxies, not peak CPU, DRAM or NVMe ratings. No root needed. After starting the local engine, run `python3 machine_bench.py --run --gpu` for streaming inference TTFT and throughput at permitted concurrency levels. Token throughput is null if the server does not return usage; chunks are not tokens. NVIDIA telemetry is sampled every two seconds. Temperature is checked between GPU batches, not a hard thermal cutoff. No sustained stress test, graphics FPS, wall power or network test is included. Stop with Ctrl-C if needed. The report `machine-benchmark.json` retains the preflight score and a suggested profile based on measured aggregate throughput where available; it does not automatically change configuration. Compare latency and correctness before adopting it. No physical hardware validation yet.

## Extended hardware validation (experimental)

`stress_bench.py` adds bounded FP16 CUDA GEMM, device-to-device copy bandwidth,
GPU thermal soak, and combined CPU/GPU load. Install a CUDA-enabled PyTorch
build supporting your GPU (follow pytorch.org installation instructions in a
virtual environment; verify `torch.cuda.is_available()`), and stress-ng from
your distribution. Debian/Ubuntu: `sudo apt install stress-ng`; Fedora:
`sudo dnf install stress-ng`; Arch: `sudo pacman -S stress-ng`; openSUSE:
`sudo zypper install stress-ng`. Other distributions: use their package manager
or upstream stress-ng build instructions. No automatic privileged installation.

Connect AC, close games/VMs, ensure cooling vents are clear. Do not leave tests
unattended. First run `python3 stress_bench.py` (inventory only). Then:

```bash
python3 stress_bench.py --run --seconds 120 --combined
```

Tests stop on missing AC/GPU temperature, GPU >=82 C, CPU >=90 C, or missing
CPU temperature during combined load. Ctrl-C stops child processes. Sensor
polling is not a hardware safety guarantee. GPU 0 is the target; other GPU
layouts are not validated. Start with 10 seconds, then 120, then up to 900 per
phase if stable. CPU/GPU summed power is not wall power or a certified maximum;
RAPL may be inaccessible and results then remain null. Copy bandwidth counts
both read and write traffic. GEMM is FP16, not a general GPU score.

For tuning, run the existing inference benchmark on the same machine/model,
stop the inference engine to free VRAM, then run:

```bash
python3 stress_bench.py --run --combined --seconds 120 --inference-report machine-benchmark.json --apply
```

Only successful stress phases and qualifying measured inference results permit
configuration changes. Select the lowest concurrency within 5% of peak measured
throughput with TTFT <=5 seconds, capped by preflight. This is a heuristic.
The script backs up config/settings.json to settings.json.pre-tune and changes
client/server slot caps; restart via scripts/start-engine.sh. Restore the backup
manually to roll back. The report is not cryptographically tied to the model or
machine; the operator must verify provenance. No BIOS, TGP or TDP changes.
Physical RTX 5080 validation requires running on the actual laptop; the report
only flags a candidate pass, not certification. Existing preflight launch and
OpenCode paths are not automatically tuned by this script.

## Extended alpha revision

The original hardware, stress and orchestration tools are retained. New optional commands:

- `python3 diagnostics.py` inventories CPU, PCI devices, GPU and tools without installing anything.
- `python3 diagnostics.py --model /path/model.gguf --sha256 EXPECTED_HASH` checks the local file against a trusted independently obtained digest. GGUF magic is not full format validation.
- Copy `config/models.example.json` to `config/models.json`. Verify each checkpoint and license independently, set its actual served model alias and local endpoint, then enable it and mark provenance verified. Candidate names are hypotheses, not verified downloads. Run `python3 tournament.py config/models.json` to compare basic correctness and end-to-end latency. Run only after preflight and thermal checks; this is not a sustained stress test. The small suite is not a full coding benchmark. No generated code is executed.
- `python3 -m unittest discover -s tests` runs offline tests.

The scheduler now groups ready tasks by model to avoid simultaneous requests for different models. This is not a global router lock. Local endpoints only are accepted by the orchestration request function. Model selection remains manual after reviewing results. No automatic downloads, speculative decoding, semantic index, dashboard or new backend integration are implemented in this revision. Existing sandbox and hardware tests still require physical validation.

## Local graphical monitoring dashboard

Run `python3 monitor.py` from the project directory, then open `http://127.0.0.1:8765` in a browser. No extra Python packages or Node.js are required. Use `--state /path/to/data` if orchestra.py uses a custom state directory, `--port 8766` to avoid a port conflict, and `--interval 2` for sampling frequency. Stop with Ctrl+C. The dashboard is read-only, binds to loopback, and retains 300 samples in memory. It shows CPU utilization, RAM, disk, NVIDIA GPU utilization, VRAM, temperature, power and clocks, exposed Linux thermal and power-source sensors, and completed agent requests from SQLite. It does not expose prompts or agent outputs. It does not measure live agent queues, token streaming, CPU package power or total wall power; existing benchmark tools remain separate. Missing GPU sensors are normal on unsupported hardware. Do not expose the server through a public proxy; there is no authentication. No hardware controls are provided.

## Native desktop edition
See [DESKTOP.md](DESKTOP.md) for the experimental Rust native application, build instructions and limitations. All earlier CLI tools remain available.

### Runtime refinement (Alpha v0.0.1)
Run `./validate.sh` for local regression checks and Cargo checking when installed. Scheduler state now records waiting, running, failed and completed tasks in SQLite; the browser monitor displays them. Interrupted running states can remain stale until resume. A per-state-directory lock prevents concurrent orchestra runs from overwriting each other; separate state directories do not share admission control. Inference transport disables proxies and redirects. STATE.md is replaced atomically. The desktop can open the separately started browser monitor. Model registry and model selection are unchanged. Rust compilation, GUI rendering, hardware validation and full backend migration remain outstanding.

## Experimental Rust core migration
The Adaptive Edition now includes a separate Rust core for Linux: resource admission, RAM/PSI/GPU telemetry, dependency scheduling, concurrent local HTTP requests, tracked-file retrieval and SQLite checkpoints. The existing Python implementation remains the default and is preserved. The Rust core uses separate run IDs; resume a run with the same backend. No model registry changes.

```bash
bash launch-rust-core.sh telemetry
bash launch-rust-core.sh run "$PWD" /path/to/git/repo "Review project" balanced
# append --resume to resume a Rust run
cargo test --manifest-path rust-core/Cargo.toml
```

Requires Cargo, a C compiler (bundled SQLite), Git, and Linux coreutils. Start a compatible local inference server separately using adaptive.py. The Rust core does not manage engine processes, implement automatic fallback, or execute generated code. The existing Python monitor can read its SQLite activity. The desktop GUI, installer, benchmarks and engine supervisor retain their previous implementation. Rust compilation and live integration are unverified in the packaging environment; no performance gain has been measured. Do not use this experimental core as a replacement until tests pass.

## Latest validation additions
See [VALIDATE-ALL.md](VALIDATE-ALL.md) for native NVML, engine trial instructions and outstanding acceptance checks. Models unchanged.
