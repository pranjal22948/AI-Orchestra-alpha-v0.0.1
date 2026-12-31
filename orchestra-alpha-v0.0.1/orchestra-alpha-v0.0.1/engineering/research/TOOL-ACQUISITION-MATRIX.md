# AI Orchestra — Universal Tool Compiler & Programmatic Code Mode Matrix

> **Catalog Harvested:** **`2,654` unique tools** + **`1,326` self-hosted applications** (`3,980` total entries) in [UNIVERSAL-TOOL-REGISTRY.json](file:///home/rd/.gemini/antigravity/scratch/orchestra-work/orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/engineering/research/UNIVERSAL-TOOL-REGISTRY.json).

## 1. Universal Tool Compiler Architecture (Inside Nexus)
Converts existing deterministic software into typed, capability-declared Nexus tools **without ever granting permissions automatically**:

| Source Interface | Discovery / Parsing Mechanism | Generated Artifact | Isolation & Permission Gate |
|---|---|---|---|
| **OpenAPI / Swagger (REST)** | Parse OpenAPI 3.x JSON/YAML → typed Rust/JSON-Schema tool definitions | Typed HTTP adapter + response validator | Shield egress domain allowlist + Vault scoped token + explicit user approval for `POST`/`PUT`/`DELETE` |
| **GraphQL / gRPC** | Introspection schema / `.proto` descriptor parsing | Typed query/mutation wrapper | Read-only default; mutations require Shield approval |
| **CLI Applications** (`ripgrep`, `fd`, `jq`, `yq`, `ffmpeg`, `git`) | Curated declarative manifest (`--help` parser + strict `--` separator rules, `SEC-01`) | Typed argv builder (no shell interpolation!) | `Bubblewrap` (`sandbox.rs`) workspace-scoped bind + timeout + bounded stdout |
| **Python Libraries** (`SymPy`, `SciPy`, `Polars`, `Docling`) | AST/inspect signature extraction → `FastMCP` or `Monty` typed binding | Local stdio MCP or `Monty` module | `Pydantic Monty` (`LimitedAllocator`) + `bwrap` OS boundary |
| **Rust / C / C++ Libraries** | Native Rust trait or `Wasmtime` WASI component (`WIT`) | Zero-copy native or WASI tool | WASI capability grants (explicit dir/socket handles only) |
| **Android Intents & Accessibility** | Declared Intent filter + `MuseDive`-adapted Accessibility actions | Kotlin `ToolContract` | `PHONE_ONLY` / `STRICT_OFFLINE` respected + visible stop overlay + biometric/user confirmation |

## 2. Programmatic Tool Execution ("Code Mode")
Inspired by **`cloudflare/agents` (`@cloudflare/codemode`, `1e22659ab1`, MIT)** and powered locally by **`pydantic/monty` (`14ddf4b87f`, MIT)** + **`Wasmtime` (`Apache-2.0`)**:

- **Why:** Dumping 500 tool schemas into an LLM context wastes tens of thousands of tokens and degrades tool selection. Worse, making 15 sequential LLM round-trips to filter JSON, sort rows, and join 3 API outputs is slow and error-prone.
- **How Orchestra Code Mode Works:**
  1. The agent queries Nexus's local tool index (`sqlite-vec` + `Tantivy`) for relevant tool signatures.
  2. The agent emits a short, typed Python script targeting only the approved tool stubs.
  3. **`Pydantic Monty`** executes the script in-process with `LimitedAllocator::set_hard_limit` (memory cap), step/time cap, and zero ambient OS/filesystem/network access — calling back into Rust Nexus only for explicitly authorized tool invocations.
  4. **Defense-in-Depth Rule:** In-process interpreters (`Monty` / `Wasmtime`) are **never** treated as a complete replacement for OS-level isolation; untrusted binaries, builds, and network-capable tools still run inside `Bubblewrap` (`sandbox.rs`).
