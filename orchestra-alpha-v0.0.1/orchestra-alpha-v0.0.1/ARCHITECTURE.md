<!-- SPDX-License-Identifier: Apache-2.0 -->

# AI Orchestra v0.1.0-alpha — System Architecture Specification

## 1. First Ideology — Agents Are Not Models
AI Orchestra is a local-first, resource-aware multi-agent intelligence system built on a single foundational principle: **agents are not models**. Rather than loading 16 separate models for 16 specialist roles, Orchestra routes tasks through a single authoritative controller sharing one loaded inference model (`Ollama`, `llama.cpp`, or `Basalt`), enforcing independent OS-level sandboxing, honest hybrid VRAM+RAM accounting, and fail-closed thermal/memory guards.

```mermaid
flowchart TD
    User["User Task & Repo"] --> Ctrl["Unified Intelligence Controller (controller.rs)"]
    Ctrl --> Det["Stage 1 Zero-LLM Deterministic Solver (cascade.rs)"]
    Ctrl --> Policy["Model-Specific & OutputType Policies (controller.rs)"]
    Policy --> Router["Hierarchical Specialist Router (routing.rs)"]
    Ctrl --> Res["Predictive Dependency/Deadline Residency (residency.rs + controller.rs)"]
    Ctrl --> Conc["Dynamic Concurrency & Operating Profiles (scheduler.rs + controller.rs)"]
    Conc --> Resource["Joint RAM+VRAM & Thermal Guard (resource.rs + nvml.rs + apple_silicon.rs)"]
    Policy --> Engine["Shared Local Inference Engine (Ollama / llama.cpp / Basalt)"]
    Engine --> SC["OutputType-Aware Verification & Self-Correction (self_correct.rs)"]
    SC --> Learn["Evidence-Derived Policy Learning (controller.rs + kernel.rs)"]
    Service["Headless Loopback HTTP Service (server.rs)"] --> Ctrl
    Desktop["Material 3 Desktop Control Center (desktop/src/main.rs)"] --> Resource
```

## 2. Core Rust Subsystems (`rust-core/src/`)
| Module | Responsibility |
|---|---|
| `controller.rs` | Authoritative Unified Intelligence Controller (`decide_unified`), 8 execution modes, `OutputType` verification guard, model-specific policy lookup, dynamic concurrency (`compute_dynamic_concurrency`), predictive dependency/deadline residency (`plan_predictive_residency`), and evidence-derived policy learning (`derive_and_shadow_evaluate_policy`) with `held_out` isolation and noisy-evidence rejection. |
| `main.rs` | CLI entrypoint (`--version`, `unified-plan`, `plan-residency`, `dynamic-concurrency`, `learn-policy`, `profile-policy`, `execute`, `serve`, `run`), WAL SQLite checkpoints, hardened loopback HTTP/1.1 client, interruptible `WaveMonitor`. |
| `cascade.rs` | Stage 1 Zero-LLM deterministic solver (arithmetic, unit conversions, JSON validation, SHA-256, stats, topological sort, memory budgeting) and cascade stage planner. |
| `routing.rs` | Hierarchical specialist routing and adaptive token budgets over the 16 baseline profiles. |
| `residency.rs` | Loaded model tracking, cooldown enforcement, idle unloading, and shared-model reuse. |
| `scheduler.rs` & `resource.rs` | Persistent `AdaptiveScheduler`, hysteresis, thermal/memory pressure states (`normal`/`warning`/`throttle`/`pause`/`emergency-stop`). |
| `engine.rs` & `kv_budget.rs` | Hybrid CPU/GPU MoE offload planner (`plan_moe_offload_detailed`) and overflow-checked KV-cache estimator. |
| `self_correct.rs` | Objective validators, bounded correction, and rollback of harmful revisions. |
| `server.rs` | Loopback-only (`127.0.0.1`) headless HTTP/1.1 JSON API with Bearer auth (fail-closed on non-loopback), rate limiting, and active-job cancellation. |
| `apple_silicon.rs`, `nvml.rs`, `platform.rs` | macOS unified memory (`macos_mem()`), optional NVML GPU telemetry, and advisory telemetry server. |
| `desktop/src/main.rs` | Material 3 Expressive Rust desktop control center (`eframe`/`egui`). |
