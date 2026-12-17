# AI Orchestra Alpha v0.0.1 — System Architecture Specification

## 1. First Ideology — Agents Are Not Models
AI Orchestra is a local-first, resource-aware multi-agent intelligence system built on a single foundational principle: **agents are not models**. Rather than loading 16 separate models for 16 specialist roles, Orchestra dynamically routes tasks to the smallest sufficient specialist team sharing one loaded inference model (`llama.cpp` or `Basalt`), enforcing independent OS-level sandboxing, honest hybrid VRAM+RAM accounting, and fail-closed thermal/memory guards.

```mermaid
flowchart TD
    User["User Task & Repo"] --> Router["Dynamic Specialist Router (routing.rs)"]
    Router --> DAG["Adaptive DAG Executor (main.rs)"]
    DAG --> Residency["Model Residency Manager (residency.rs)"]
    DAG --> Sched["Adaptive Scheduler (scheduler.rs)"]
    Sched --> Resource["Resource Budget & Fail-Closed Telemetry (resource.rs + nvml.rs)"]
    Sched --> Monitor["Interruptible WaveMonitor (150ms physical safety loop)"]
    DAG --> Transport["Hardened Cancelable Loopback HTTP/1.1 (TcpStream)"]
    Transport --> Engine["Shared Local Inference Engine (llama.cpp / Basalt)"]
    DAG --> SQLite["WAL SQLite Checkpoints (results + partial_results)"]
    Optimizer["Multi-Objective Advisory Optimizer (optimizer.rs)"] --> SQLite
    Desktop["Native Rust Desktop Control Center (desktop/src/main.rs)"] --> Resource
    Desktop --> Optimizer
```

## 2. Core Rust Subsystems (`rust-core/src/`)
| Module | Responsibility |
|---|---|
| `main.rs` | CLI entrypoint, DAG executor, WAL SQLite checkpoints, hardened loopback `TcpStream` HTTP/1.1 client with strict framing & active socket shutdown, interruptible `WaveMonitor`, thinking-model response classification. |
| `resource.rs` | Fail-closed RAM/VRAM/storage/thermal/PSI budget evaluation and clearly labeled simulation profiles. |
| `scheduler.rs` | Persistent `AdaptiveScheduler` with explicit `ExecutionMode` (`cpu-only`, `gpu`, `hybrid-cpu-gpu`, `unknown`, `unavailable`), hysteresis, elapsed-time cooldowns, starvation prevention, and `normal`/`warning`/`throttle`/`pause`/`emergency-stop` pressure states. |
| `engine.rs` | OS/GPU-aware engine routing (`Basalt` on native Linux Blackwell `sm_120`, `llama.cpp` fallback) and unified hybrid RAM+VRAM MoE offload planner (`plan_moe_offload_detailed`). |
| `kv_budget.rs` | Architecture-aware and conservative-fallback KV-cache memory estimator with `checked_add` overflow guards. |
| `routing.rs` | Task classifier (`Trivial`/`Moderate`/`Complex`/`HighRisk`), minimal sufficient specialist team selection, dynamic DAG builder, and adaptive output/reasoning token budgets. |
| `residency.rs` | Loaded model state tracker, zero-reload shared-model reuse, switch cooldowns, idle unloading, and memory admission checks. |
| `optimizer.rs` | Hardware-scoped SQLite WAL benchmark evidence store, strict provenance validation, user-selectable `ObjectiveWeights` profiles (`quality-first`, `balanced`, `throughput-first`, `eco-thermal`), `tok_per_watt` energy scoring, and dry-run promotion/rollback guard. |
| `nvml.rs` | Optional dynamic-loaded native NVML telemetry (`libnvidia-ml.so.1` / `nvml.dll`) with graceful null fallback on CPU-only machines. |
| `platform.rs` | Read-only loopback HTTP telemetry/advisory server (`/api/telemetry`, `/api/advisory`, strict `Host` header + CSP), process supervisor with restart-loop guard and health checks. |

## 3. Competitive Positioning (Objective Comparison)
| Capability | AI Orchestra Alpha v0.0.1 | Typical Local Multi-Agent Frameworks | Standalone Inference Servers (`llama.cpp` / Ollama) |
|---|---|---|---|
| Shared-model specialist teams (First Ideology) | Native (`routing.rs` + `residency.rs` + shared model) | Often spawn separate model/API calls without local memory coordination | Single-request server; no specialist DAG or role routing |
| Hybrid VRAM+RAM MoE admission accounting | Unified host RAM + OS reserve + WSL host RAM + GPU fixed + expert layers | Rare or VRAM-only | Manual CLI flags (`-ngl`, `-ot`) |
| Fail-closed thermal/memory/PSI scheduler | Live `AdaptiveScheduler` + interruptible `WaveMonitor` | Usually absent | Absent |
| OS-isolated code evaluation | Linux Bubblewrap + nonce-authenticated hidden evaluator (fail-closed `BLOCKED` without OS sandbox) | Often host `subprocess` or Docker-dependent | N/A |
| Orchestration overhead (Linux 10-role DAG) | `26.32 ms` median, `7.54 MiB` peak RSS (Rust) | Typically 100–500+ ms, 50–300+ MiB RSS (Python/Node) | N/A |
