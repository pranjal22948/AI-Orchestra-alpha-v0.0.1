# Dependency & Resource Impact Assessment — FounderOS Selective Adaptation

## 1. Strictly Rejected Heavy Dependencies (Zero Adoption)
To protect Orchestra's ~19 MiB AppImage, single-binary Rust Core, and `>= 4 GiB` available host RAM floor, the following FounderOS runtime dependencies are **strictly rejected**:
- **Electron + Chromium + bundled Node 22.24 runtime** (`+180–250 MiB` disk, `+250–450 MiB` idle RAM) -> Rejected; keep Tauri 2 + native WebKitGTK.
- **React 19 + `@base-ui/react` + Radix UI** -> Rejected; keep Svelte 5 runes.
- **Go API backend (`desktop/backend-go/`)** -> Rejected; keep `orchestra-core` (Rust 1.89.0).
- **PostgreSQL + Redis + CINTEL NestJS service** -> Rejected; keep embedded SQLite WAL + FTS5 + `sqlite-vec`.
- **Elixir/OTP (`optimal-engine/`)** -> Rejected; keep `orchestra-core` (`wiki.rs`, `memory_fabric.rs`, `ohic.rs`).
- **Proprietary FounderOS Glass CSS/components** -> Rejected (unlicensed/proprietary).

## 2. Proposed Lightweight Dependencies (If W1–W5 Are Authorized Post-V18.2)
| Wave | Proposed Package | License | Footprint Impact | Resource / Security Guard |
| :--- | :--- | :--- | :--- | :--- |
| W1–W4 | **Zero new Rust crates; zero new npm packages** | Apache-2.0 / MIT (pure TS port) | `< +45 KB` gzipped JS; `+0 MiB` binary | Preserves `index.js` lazy chunking & `<= 220 MiB` WebKitGTK PSS |
| W5 (Optional Terminal) | `@xterm/xterm` + `@xterm/addon-fit` (lazy-loaded chunk only when terminal window opens) + Rust `portable-pty` (MIT) | MIT | `~140 KB` lazy JS chunk; `~+120 KB` Rust binary | Max `4` concurrent PTY sessions; secret env stripping; Emergency Stop SIGTERM/SIGKILL |

## 3. Projected Host RAM & GPU Budget Impact
- **Idle RAM (Simple mode):** `+0 MiB` (Workspace OS chunks lazy-loaded only when entered).
- **Active Workspace OS (6 open windows, no terminal):** estimated `+15–30 MiB` WebKitGTK PSS (stays safely below `260 MiB`, leaving `> 8 GiB` free on 16 GiB Intel i5-1235U).
- **Intel Iris Xe Frame Budget:** Using Orchestra V17.5 optical liquid-glass (zero software `backdrop-filter`) and GPU `transform: translate3d(...)` window dragging maintains `~60 FPS`.
