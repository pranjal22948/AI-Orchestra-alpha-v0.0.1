# Rejected Upstream Implementations Registry

| Rejected Component | Source Repository | Reason for Rejection |
| :--- | :--- | :--- |
| **FounderOS Glass Kit (27 files) & Brand Art** | `Bennettxai/FounderOS` | **LEGAL:** Marked `© 2026 Brody Glanville. All rights reserved. Proprietary and confidential / UNLICENSED`. Orchestra already has Apache-2.0 V17.5 optical glass (`60 FPS`) and V17.6 branding. |
| **CompanyOS (entire codebase)** | `kortix-ai/CompanyOS` | **LEGAL + STACK:** Licensed under **Elastic License 2.0 (ELv2)**, incompatible with Apache-2.0; heavy Electron + cloud SaaS + Stripe stack. |
| **Electron + React 19 + Node 22 PTY Daemon** | `FounderOS`, `CompanyOS` | **RESOURCE + FREEZE:** Adds `+200 MiB` disk and `+300 MiB` idle RAM; violates Tauri 2 + Svelte 5 freeze. |
| **Go Backend + PostgreSQL + Redis + Elixir OptimalEngine + CINTEL** | `FounderOS` | **RESOURCE + FREEZE:** 4+ background daemons violate Orchestra's single-binary Rust + SQLite architecture. |
| **PGLite / Postgres / Bun Runtime** | `garrytan/gbrain` | **REDUNDANT:** Orchestra already has embedded SQLite WAL + FTS5 + `sqlite-vec` + Loro + 9-tool MCP Gateway. |
| **Unrestricted Python IPython REPL Execution** | `PrimeIntellect-ai/prime-agent` | **SECURITY:** Bypasses Orchestra's Cedar + Wasmtime + Bubblewrap sandbox. |
| **Unverified Self-Promoting Agent Instincts** | `affaan-m/ECC` | **SECURITY:** Risks memory poisoning; Orchestra enforces Level 6 Verification Council separation. |
| **Embedding PyTorch/CUDA/Soup into Orchestra Binary** | `MakazhanAlpamys/Soup` | **RESOURCE:** Would bloat Orchestra's `19 MiB` AppImage by gigabytes; keep Soup strictly as an optional external CLI. |
