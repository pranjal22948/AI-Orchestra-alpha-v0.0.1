# AI Orchestra — Frontend Architecture Evaluation

Evaluated against the host environment (`i5-1235U`, Intel Iris Xe, `15 GiB` RAM, CachyOS LTS) and `MASTER-PROMPT.md` requirements.

## Detected Host Tooling
- `node`: `/home/rd/.local/node24/bin/node` (available)
- `npm`: `/home/rd/.local/node24/bin/npm` (available)
- `webkit2gtk-4.1`: **present** (`pkg-config --exists webkit2gtk-4.1`)
- Rust toolchain: `1.89.0` (pinned in `/tmp/rustup` + `/tmp/cargo`)

## Candidate Comparison

| Framework | Visual Ceiling (Chat / Flow / Graphs / Charts) | Idle RSS (Est.) | Binary / AppImage Size | Packaging & Security | Verdict |
|---|---|---|---|---|---|
| **`egui` 0.31 (current, reconstructed)** | Good for precision native dashboards, custom n8n-style canvas, force graphs & live ring-buffer charts | **154–158 MiB** (measured Xvfb) | **7.3 MiB AppImage** (measured) | Zero extra deps, pure Rust, no JS/webview attack surface | **Immediate ship & rollback baseline** — reconstructed in this sprint |
| **Tauri 2 + Svelte 5** (`svelteflow`, `echarts`, `sigma.js`, `shadcn-svelte`) | Highest ceiling for rich Markdown/math, CSS typography, web-ecosystem flow editors & charts | ~220–380 MiB (WebKitGTK process) | ~12–20 MiB + host `webkit2gtk-4.1` | Requires IPC allowlists, strict CSP, HTML/Markdown sanitization; needs npm + Tauri crate downloads | **Strongest optional v2.1 migration** — awaiting owner approval for npm/crate downloads |
| **Iced** | Clean native Elm-style UI, good typography | ~120–160 MiB | ~12–18 MiB | Less mature node-canvas/graph ecosystem than egui or Svelte Flow | Not selected |
| **Slint** | Crisp native UI, commercial/GPL dual licensing | ~100–140 MiB | ~10–15 MiB | License review overhead + smaller graph/chart ecosystem | Not selected |
| **Qt 6 / QML** | Mature desktop widgets | ~180–260 MiB | Large runtime bundle | Heavy C++/Qt distribution & FFI complexity | Not selected |

## Decision
1. **Immediate delivery (no extra downloads):** Radically reconstruct the existing `egui` frontend to eliminate its "engineering dashboard" layout — unified 36px top telemetry bar, precision Linear/Claude geometry (`6–10px` radii), grouped sidebar, **Claude/ChatGPT-style full-height Chat with left conversation sidebar & bottom-anchored composer**, and structured 2-column `Home`.
2. **Optional next step (requires owner approval):** Because `webkit2gtk-4.1` and Node 24 are already installed, a separate **Tauri 2 + Svelte 5** prototype can be built alongside `egui` (preserving the `7.3 MiB` `egui` AppImage as rollback) if approved to download the Tauri/Svelte packages.
