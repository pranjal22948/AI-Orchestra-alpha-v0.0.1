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

## Adaptive edition
Added Linux RAM policy, PSI/swap dashboard, guarded engine launcher and headless installer/service.

- Added experimental Rust scheduling, telemetry, retrieval and SQLite core; Python fallback retained.

- Merged Windows host adapters and installers into Adaptive/Rust branch; desktop calls Rust core; separate Rust state; Windows Basalt remains unsupported.

Validation edition: workload readiness, native Windows memory API, WSL GPU lookup, mock server, test wrappers, setup diagnostics and documentation.

## Reliability and validation edition (Alpha v0.0.1)
Pinned Rust baseline, guarded lock bootstrap, cross-platform CI, end-to-end mock integration, report runner, Windows Sandbox fixture preparation, native Windows Rust memory and NVML telemetry, monitoring, default eco configuration, short benchmark, tuning planner. Physical validation and compilation remain blocked in authoring environment.

## Model advisor (Alpha v0.0.1)
Separate source-linked abliterated catalog, live hardware and storage filters, simulated target profiles, local benchmark evidence import, browser shortlist and native desktop button. No registry changes or weights bundled.

## Model Advisor test isolation (Alpha v0.0.1)
Isolated synthetic model-advisor tests from live user settings and added a regression test for a higher RAM reserve. Production recommendation, benchmark ranking, safety thresholds, settings, and model registry unchanged. See MODEL-ADVISOR-RETEST.md.
