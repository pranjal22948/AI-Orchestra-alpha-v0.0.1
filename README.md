# AI Orchestra — Alpha v0.0.1 | Windows, Linux and WSL2

Native Windows is the preferred platform for GUI and hardware testing. Linux and WSL2 are also supported by experimental source installers. This is a review-first alpha, not a certified cross-platform release. No models are downloaded automatically. Existing model choices are unchanged.

## Windows 10/11 — one-command installation (no WSL required)

Extract the ZIP, open PowerShell in the folder containing `install.ps1`, and run:

```powershell
powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File .\install.ps1 -Profile Benchmark -InstallDir D:\AI-Orchestra -Yes
```

The installer checks storage, attempts to install missing Python, Git, Rust and MSVC Build Tools via Winget, builds the Rust GUI, runs Python tests and creates a Start menu shortcut. It requires Windows App Installer (Winget), internet access, and approval for any Windows elevation prompts. The `-Yes` flag skips the script's own confirmation. Restart PowerShell and retry if PATH changes are not visible. The installer requires at least 10 GiB free on the system drive and 15 GiB on the destination; MSVC may need more. Do not bypass these checks. Use a fresh destination outside the extracted source folder.

Preview without installing:

```powershell
powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File .\install.ps1 -DryRun -InstallDir D:\AI-Orchestra
```

After a successful installation, launch AI Orchestra from the Start menu, or run:

```powershell
Set-Location D:\AI-Orchestra
.\rust-target\release\ai-orchestra-desktop.exe D:\AI-Orchestra
```

### Windows monitoring and benchmarks (no models required)

From the installed directory:

```powershell
python monitor.py
```

Open http://127.0.0.1:8765 in your browser. In another PowerShell window in the same directory:

```powershell
python preflight.py --report machine-report.json
python diagnostics.py
python machine_bench.py --run
python -m unittest discover -s tests -v
```

For extra CPU temperature, power and fan sensors, optionally install and run LibreHardwareMonitor from https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/releases . The adapter reads its WMI namespace where available. NVIDIA readings use nvidia-smi. Missing sensors are not fabricated. Advanced stress tests require compatible PyTorch and working thermal/AC telemetry; inspect `python stress_bench.py --help` before running them. Do not bypass safety guards. Windows native sandboxing is unfinished; do not execute untrusted agent code.

## Linux and WSL2 — one-command installation

```bash
bash install.sh --profile benchmark --yes
```

Preview: `bash install.sh --dry-run`. Debian/Ubuntu, Arch/CachyOS, Fedora/RHEL and openSUSE families have automatic package-manager paths; Void and Gentoo are experimental. Alpine, NixOS and immutable distributions require manual setup. See [PLATFORM-SUPPORT.md](PLATFORM-SUPPORT.md). WSL uses Windows host telemetry where available; do not install Linux NVIDIA kernel drivers in WSL. Native Linux is preferred for physical stress validation.

## Installation scope and validation

GUI, Benchmark, Standard, Full, Developer and Portable labels currently share baseline dependencies. External inference engines and model weights require manual setup. No precompiled Windows executable or MSI is bundled. Windows installer execution, Windows GUI rendering, WSL sensor integration and full distro compatibility remain unverified. Python tests and Debian dry-run were previously reported passing; this documentation revision does not rerun those tests. Full Rust migration remains unfinished.

## Detailed Linux and existing feature reference

The following sections retain the original Linux-oriented engine, benchmark and orchestration documentation. Linux shell commands are not Windows commands. For Windows inference, use `scripts/start-engine.ps1` after installing llama-server and obtaining a compatible model. See PLATFORM-SUPPORT.md for details.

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

Immutable systems (Silverblue, Bazzite, SteamOS): use a supported development container or distro-specific package layering; GPU passthrough and nested user namespaces must be configured separately. Other Linux distributions: install equivalent prerequisites via their package manager. Universal Linux compatibility cannot be guaranteed. The automatic installer described above installs dependencies with approval.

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

The scheduler now groups ready tasks by model to avoid simultaneous requests for different models. This is not a global router lock. Local endpoints only are accepted by the orchestration request function. Model selection remains manual after reviewing results. No automatic model downloads, speculative decoding, semantic index or new backend integration are implemented in this revision. Existing sandbox and hardware tests still require physical validation.

## Local graphical monitoring dashboard

Run `python3 monitor.py` from the project directory, then open `http://127.0.0.1:8765` in a browser. No extra Python packages or Node.js are required. Use `--state /path/to/data` if orchestra.py uses a custom state directory, `--port 8766` to avoid a port conflict, and `--interval 2` for sampling frequency. Stop with Ctrl+C. The dashboard is read-only, binds to loopback, and retains 300 samples in memory. It shows CPU utilization, RAM, disk, NVIDIA GPU utilization, VRAM, temperature, power and clocks, exposed Linux thermal and power-source sensors, and completed agent requests from SQLite. It does not expose prompts or agent outputs. It does not measure live agent queues, token streaming, CPU package power or total wall power; existing benchmark tools remain separate. Missing GPU sensors are normal on unsupported hardware. Do not expose the server through a public proxy; there is no authentication. No hardware controls are provided.

## Native desktop edition
See [DESKTOP.md](DESKTOP.md) for the experimental Rust native application, build instructions and limitations. All earlier CLI tools remain available.

### Runtime refinement (Alpha v0.0.1)
Run `./validate.sh` for local regression checks and Cargo checking when installed. Scheduler state now records waiting, running, failed and completed tasks in SQLite; the browser monitor displays them. Interrupted running states can remain stale until resume. A per-state-directory lock prevents concurrent orchestra runs from overwriting each other; separate state directories do not share admission control. Inference transport disables proxies and redirects. STATE.md is replaced atomically. The desktop can open the separately started browser monitor. Model registry and model selection are unchanged. Rust compilation, GUI rendering, hardware validation and full backend migration remain outstanding.


## Additional platform details
### Sensors and benchmarks

Windows and WSL use PowerShell CIM for physical RAM speed, CPU inventory, drive space and battery/AC state. For CPU temperature and additional hardware readings, optionally run LibreHardwareMonitor from its official releases (https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/releases), with appropriate privileges if required. The adapter reads its root/LibreHardwareMonitor WMI namespace when available; no remote server is needed. NVIDIA telemetry uses nvidia-smi; WSL prefers Windows nvidia-smi.exe if available, otherwise the WSL executable. Missing values remain unavailable. WSL disk guard conservatively uses the smallest reported fixed-drive free space, not an exact VHD location. Host RAM and WSL guest RAM are distinct. Total wall power, rated TDP/TGP and unsupported sensors are not inferred. Host sensor data is included in dashboard API and preflight JSON; the existing browser charts do not visualize every new field.

Run from the installed folder (use python3 on Linux):

```powershell
python monitor.py
# Open http://127.0.0.1:8765 in browser; separate terminal:
python preflight.py --report machine-report.json
python machine_bench.py --run
python stress_bench.py --help
```

Advanced CUDA benchmarks require compatible PyTorch installed separately. Stress tests remain opt-in and may block if AC or thermal telemetry is missing. Do not bypass safety guards. Windows review-only orchestration uses a Windows file lock; Linux bubblewrap scripts do not provide native Windows isolation. Do not execute untrusted agent code on Windows. Engine installation, model downloads, full Rust migration, MSI packaging, automatic rollback/uninstall and Windows native sandboxing remain manual or unfinished. Existing Linux engine and model routing configurations are preserved, not automatically converted. Windows GUI compilation, PowerShell installer execution and physical sensors have not been tested in this build environment.

## Expanded one-command setup

See [PLATFORM-SUPPORT.md](PLATFORM-SUPPORT.md) for exact commands, platform limitations and storage requirements. Windows: `powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File .\install.ps1 -Profile Benchmark -InstallDir D:\AI-Orchestra -Yes`. Linux: `bash install.sh --profile benchmark --yes`. Preview with `-DryRun` or `--dry-run`. These are source installers, not precompiled binaries. Run `python3 setup_plan.py` (Windows: `python setup_plan.py`) for a platform and storage report. Models are unchanged. Native Windows inference launcher: `scripts/start-engine.ps1 -Model D:\models\model.gguf` after installing llama-server. Full platform certification is pending.
