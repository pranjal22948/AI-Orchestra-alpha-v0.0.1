# FounderOS vs InfiniBot OS vs AI Orchestra — Workspace OS & GUI Comparison

## 1. Component-by-Component Winner Matrix

| Workspace Component | FounderOS (`f44c33bc`) | InfiniBot OS (`a54e00b5`) | AI Orchestra V18.2 (`0627e1ae`) | Best Code Selection |
| :--- | :--- | :--- | :--- | :--- |
| **Desktop Shell & Perf** | Electron + React 19 (heavy) | Electron + Lit Web Components | **Tauri 2 + Svelte 5** (19 MiB AppImage, 60 FPS GPU-accelerated) | **KEEP_ORCHESTRA** |
| **Optical Glass & Brand Art** | **PROPRIETARY / UNLICENSED** (`glass-base.css`) — **REJECT** | Dark dashboard CSS (Apache-2.0) | **Orchestra V17.5 Optical Liquid Glass + V17.6 136 Brand Assets** | **KEEP_ORCHESTRA** |
| **Split-Pane Terminal Tree** | **Paradev MIT (`layout.ts`, `utils.ts`, `types.ts`) — 62/62 Vitest PASS** | Basic terminal view | None yet | **REUSE_DIRECTLY (FounderOS/Paradev MIT)** |
| **Spatial Canvas & Windows** | **Apache-2.0 JSON contracts (`<=8KiB` props, window caps) + `space-model.ts` + `ConductorDock`** | Multi-tab Control UI | Fixed Svelte 5 workspaces | **PORT_TO_SVELTE (FounderOS Apache-2.0)** |
| **3D Knowledge / Mission Graph** | Canvas links | `agent-ops/` 2D/3D sprite village + `globe.gl` | **Orchestra V17.8 3D Neural Knowledge Graph (Three.js + d3-force-3d)** | **KEEP_ORCHESTRA** + add *"One Graph, Four Views"* |
| **Holographic Voice UI** | None | `orb-main.ts` + RoboVoice `CharacterStage` + `useAudioAnalyser` | **Orchestra V17.5 10-Preset Interactive JARVIS** | **KEEP_ORCHESTRA** (adapt `useAudioAnalyser` FFT reactivity pattern) |
| **Token Burn Telemetry** | `burn/model.ts` pure math (strip Glass import) | Basic usage counters | `ModelCallTrace` per-stage telemetry | **ADAPT (FounderOS pure math -> Orchestra traces)** |
| **Agent Activity & Kanban** | Basic cards | `agency-autonomy-board.ts` + `agent-activity-dashboard.ts` | Mission Control + Observatory | **ADAPT** (Kanban & live activity card concepts to Svelte 5) |
| **Mobile App** | None | Flutter (`robovoice-os/mobile`) | **Native Kotlin + Jetpack Compose + ARM64 Rust JNI + 16-KiB aligned APK (`14.15 MiB`)** | **KEEP_ORCHESTRA** |

## 2. Strategic Synthesis

- **Workspace OS Foundation:** Take **FounderOS's MIT Paradev split-pane engine** (`REUSE_DIRECTLY`) + **FounderOS's Apache-2.0 spatial canvas contracts & `ConductorDock` state model** (`PORT_TO_SVELTE`), rendered 100% with **Orchestra's V17.5 optical liquid glass** in **Svelte 5 + Tauri 2**.
- **Voice & Ops Polish:** Take **InfiniBot's Apache-2.0 `silence-trim` + `transcript-guard` + `voice-fast-path` + `voice-ack`** and **RoboVoice's `VoiceHealth` + `output_rate` + `rvl1`**.
- **Zero Electron, zero React, zero Lit, zero proprietary Glass, zero ELv2 code.**
