# AI Orchestra — MCP Ecosystem Research & Native Rust Nexus Gateway

> **Catalog Harvested:** **`6,128` unique deduplicated MCP servers** stored in [MCP-SERVER-REGISTRY.json](file:///home/rd/.gemini/antigravity/scratch/orchestra-work/orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/engineering/research/MCP-SERVER-REGISTRY.json) (from the official `registry.modelcontextprotocol.io/v0/servers` API: `1,500` entries, `punkpeye/awesome-mcp-servers`: `5,085`, `wong2/awesome-mcp-servers`: `504`, `appcypher/awesome-mcp-servers`: `181`, and `modelcontextprotocol/servers`: `24`).

## 1. Audited MCP Infrastructure & Gateways

| Project | Verified Commit | License | Language | Role in Orchestra Nexus |
|---|---|---|---|---|
| **`modelcontextprotocol/rust-sdk` (`rmcp`)** | `24a79350ee` | **Apache-2.0** | Rust | **P0 Primary Foundation:** Official Rust MCP SDK (streamable HTTP, stdio, stateless discovery, typed tool/resource/prompt schemas). Keeps Nexus native inside `rust-core` with zero Node/Python gateway daemon. |
| **`IBM/mcp-context-forge`** | `336b7f350a` | **Apache-2.0** | Python | **P1 Reference:** Enterprise gateway patterns for federating MCP + A2A + REST/gRPC behind unified OAuth, rate limits, and health probes. |
| **`docker/mcp-gateway`** & **`docker/mcp-registry`** | `4b5180c5ba` | **MIT** | Go/YAML | **P1 Reference / Feed:** Containerized MCP isolation model + curated catalog feed for Orchestra Technology Scout. |
| **`jlowin/fastmcp`** | `dc4be555c7` | **Apache-2.0** | Python | **P1 Sidecar SDK:** Fastest way to expose local Python scientific/ML libraries (`SymPy`, `Docling`, `Polars`) as local stdio MCP tools. |
| **`cloudflare/agents` (`@cloudflare/codemode`)** | `1e22659ab1` | **MIT** | TypeScript | **P1 Algorithm Reference:** Replaces dumping 1,000+ tool schemas into LLM context with a single sandboxed `codemode` execution interface that discovers & composes tools programmatically. |
| **`modelcontextprotocol/inspector`** | Verified `HEAD` | **MIT** | TypeScript | **P1 Dev Tool:** Interactive schema and transport debugger during Nexus development. |
| **`ComposioHQ/composio`** / **`ArcadeAI/arcade-mcp`** | Verified `HEAD` | Apache-2.0/MIT | Python/TS | **P2 Reference:** OAuth token-broker patterns (prefer local Vault credential isolation over cloud relays). |

## 2. Native Rust Nexus MCP Gateway Architecture (Zero Second Runtime)
Rather than embedding a heavyweight Python/Node gateway, extend `rust-core/src/mcp.rs` using **`rmcp`**:
1. **Dynamic On-Demand Server Lifecycle:** Never keep dozens of idle MCP servers running; spawn on demand with idle TTL eviction and strict `Governor` RAM admission.
2. **Pre-Activation Security Pipeline (Skill Shield):**
   - **Unicode-Tag Sanitization (Already Live in `fcc5811`):** Strip `U+E0000..=U+E007F` from descriptions/schemas; reject tag-injected tool/parameter names.
   - **Static + YARA + OSV Scan (`ACQ-03`):** Scan every server manifest and source/package with `YARA-X` + `NVIDIA/SkillSpector` rules + `OSV-Scanner`.
   - **Tool-Description Integrity Pinning:** Hash tool schemas (`SHA-256`) at approval time; block execution and alert the user if a remote/updated MCP server silently mutates a tool description (rug-pull / indirect prompt-injection defense).
3. **Isolation & Credential Boundary:**
   - Run local stdio MCP servers inside `Bubblewrap` (`sandbox.rs`) or rootless `Podman` with zero access to `~/.ssh`, `~/.aws`, or Vault master keys.
   - Inject scoped OAuth/API tokens from `vault.rs` at the transport boundary only for explicitly approved tool domains; never expose raw credentials to LLM context.
4. **Protocol Hardening:** Strict JSON-Schema validation, bounded response size (`large_response_handler` truncation + file spill), per-tool rate limits, cooperative cancellation, and progress reporting to Observatory.
