# Alpha v0.0.1 extended revision
- Preserved all original files and hardware benchmarking tools.
- Added local candidate model smoke tournament and registry template.
- Added hardware/tool diagnostics and optional model SHA-256 verification.
- Grouped scheduler batches by model and restricted inference endpoint to loopback.
- Added offline tests and documentation. No GPU validation performed.

- Added read-only local browser dashboard with hardware history and completed agent telemetry.

- Added experimental Rust/egui native frontend and desktop entry installer; existing backend retained. Rust build untested.

## Runtime refinement
- Local transport hardening, state locking, atomic state summaries, scheduler activity telemetry and regression checks. Model registry unchanged.

## Alpha v0.0.1 cross-platform source update
Added Windows/WSL host adapter, portable memory and lock handling, desktop Python telemetry adapter, Windows and distribution-aware Linux setup scripts. Existing model registry unchanged. Windows execution and native GUI compilation remain untested.

## Alpha v0.0.1 expanded setup
Added explicit noninteractive approval switches, Void/Gentoo package paths, WSL physical storage check, platform planner, Windows engine launcher and support matrix. Models unchanged. Full engine setup and platform certification remain pending.
