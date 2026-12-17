# Alpha v0.0.1 — validation and remaining work

Run `cargo test --manifest-path rust-core/Cargo.toml` and `cargo check --manifest-path desktop/Cargo.toml` on each platform. Native NVML is optional and dynamically loaded; `hardware` and the Rust monitor expose its readings separately from the existing CLI telemetry. Missing readings are null. This has not been compiled or tested on NVIDIA hardware in the packaging environment.

## AMD / Intel
Use a separately installed llama.cpp build with Vulkan (`-DGGML_VULKAN=ON`), or a supported AMD HIP build. Check the engine's `--help` and device listing before using it. CPU fallback uses a CPU build and `-ngl 0`. These are integration instructions, not tested acceleration support. Do not use the NVIDIA-specific thermal supervisor for unsupported devices.

## Engine trials
Copy `config/engine-matrix.example.json` and edit paths and arguments. `python3 engine_matrix.py config/engine-matrix.json` previews the plan. Live trials require `--run` and explicit `cpu_only: true` for each candidate, with CPU-only engine arguments. Only use trusted local executables and configs. The tool starts one engine at a time, checks readiness, measures one arithmetic response and stops the process. It does not yet perform production routing or GPU thermal supervision. Windows child process trees are not isolated. Basalt GPU trials remain manual.

## Acceptance matrix
- Native NVML: implementation added; compilation and physical validation pending.
- AMD/Intel: documented external backend path; implementation and device tests pending.
- Rust benchmarks and monitoring: existing partial implementation retained; NVML readings added to monitor.
- Basalt optimization and automatic routing: trial scaffold only; live GPU trials and runtime routing pending.
- Rust/Python parity: pending.
- Windows sandbox: pending; do not execute untrusted generated commands natively.
- Universal Linux installer validation: pending; use dry-run on each supported distribution before actual install.
- RTX 5080: run existing preflight, machine benchmark and short stress benchmark on physical hardware with safety sensors available. No physical certification yet.
- Rust performance: compare release builds and Python on identical workloads, same model, engine, context, power profile and repeated runs; report median and tail latency, peak RAM and correctness. No speedup claim yet.
