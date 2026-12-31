# AI Orchestra — Universal Application Integration & Workflow Automation Matrix

Grounded in **`1,326` self-hosted applications** and **`2,654` tools** cataloged in `UNIVERSAL-TOOL-REGISTRY.json` + **`6,128` MCP servers** in `MCP-SERVER-REGISTRY.json`.

## 1. Domain Integration Matrix (Categories A–M)

| Domain | Top Open-Source Tools & Integrations | Preferred Integration Boundary | Authorization Gate |
|---|---|---|---|
| **A. Software Engineering** | `git`, `ripgrep`, `fd`, `ast-grep`, `oraios/serena` (LSP), `GitHub`/`GitLab` API, `cargo`/`gradle` | Native Rust CLI (`sandbox.rs`) + `rmcp` | Write/push/PR gated by Shield approval |
| **B. Operating Systems** | Linux `systemd`/procfs/sysfs, `bwrap`, `Podman`, Android ADB/Intents, `jq`/`yq` | Read-only diagnostics default | Mutating admin actions require explicit confirmation |
| **C. Productivity** | CalDAV/CardDAV, IMAP/SMTP, `Typst`, `Docling`, local Markdown tasks | Official protocols / local files first | Sending email/invites requires confirmation |
| **D. Communication** | Matrix, Telegram Bot API, Discord, Slack, local desktop/Android notifications | Official APIs / MCP behind Vault tokens | Outbound message send requires confirmation |
| **E. Knowledge** | Obsidian (local Markdown vault), Logseq (`AGPL-3.0` external), SQLite+`sqlite-vec`, `Tantivy` | Direct local file/SQLite integration | Local-only by default |
| **F. Data** | `SQLite` + `sqlite-vec`, `DuckDB`, `Polars`, `Apache DataFusion`, PostgreSQL | Embedded Rust/C first (no unnecessary daemons) | Destructive DDL/writes require approval |
| **G. Infrastructure** | Rootless `Podman`, `Firecracker`, `OpenTelemetry`, `Syncthing`, `Trivy`/`Syft`/`Grype` | Sandboxed CLI / local socket | Deployment/destructive infra strictly gated |
| **H. Science & Engineering** | `SymPy`, `SciPy`, `OR-Tools`, `Z3`, `Lean 4`, `Optuna`, `Nevergrad` | Local `FastMCP` / `Monty` deterministic sidecar | Zero network required |
| **I. Creative** | `Blender` (CLI/Python), `FFmpeg`, `Typst`, `Remotion` (personal/external) | Deterministic CLI rendering driven by coding model | Local output workspace only |
| **J. Smart Home & IoT** | `Home Assistant` (REST/WS, Apache-2.0), `rumqtt` (pure-Rust MQTT, Apache-2.0) | Local LAN API / Rust MQTT client | Physical actuators (locks, power) require explicit confirmation |
| **K. Business** | Local Markdown/SQLite CRM & ops, `Docling` reports, approved publishing | Read-first analytics; explicit publish gate | Zero autonomous external publishing |
| **L. Financial Research** | `Polars`, `DuckDB`, `QuantConnect LEAN`, `NautilusTrader` (`LGPL-3.0`), `Alpaca MCP` | Isolated paper-trading & backtesting sidecar ONLY | **Autonomous real-money trading permanently prohibited** |
| **M. Accessibility** | `sherpa-onnx` + `Moonshine` + `Kokoro-82M`, `MuseDive` Android Accessibility, `Enigo`/`XCap` | Native Android/Rust with visible overlay + stop | Explicit consent & immediate Emergency Stop |

## 2. Workflow Automation Engines Comparison (Licensing & Reuse)

| Engine | Verified Commit | Verified License | Assessment for Orchestra Automation Studio |
|---|---|---|---|
| **`activepieces/activepieces`** | `8bc913399f` | **MIT** | **Best connector reference:** Clean modular MIT "pieces" architecture (triggers, actions, typed auth schemas). |
| **`windmill-labs/windmill`** | `94ef101f03` | **Apache-2.0** | **Best script-to-workflow reference:** Turns Rust/Python/TS scripts into typed DAG steps with built-in approval gates. |
| **`temporalio/temporal`** | `3d5633b060` | **MIT** | **Best durable-execution reference:** Study event-sourced replay, idempotency, and crash recovery for `mission.rs`. |
| **`kestra-io/kestra`** / **`node-red/node-red`** | `ff12b65e88` / Verified | **Apache-2.0** | Good declarative YAML & IoT event-flow patterns. |
| **`n8n-io/n8n`** | `c0aa606653` | **SOURCE-AVAILABLE (SUL)** | **LICENSE BLOCKER:** Study visual node-graph UX only (Orchestra already uses `@xyflow/svelte`); never vendor code. |
| **`restatedev/restate`** | Verified `HEAD` | **BSL-1.1** (Server) | **LICENSE BLOCKER:** Study durable journal concepts only; keep Orchestra's SQLite journal in `mission.rs`. |
