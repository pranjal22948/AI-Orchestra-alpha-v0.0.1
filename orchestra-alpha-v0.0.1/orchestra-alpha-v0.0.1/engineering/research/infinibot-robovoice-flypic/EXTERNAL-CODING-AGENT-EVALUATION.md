# External Coding Agent Integration Evaluation

- **Primary Source Inspected:** `infinibot-os/src/agents/cli-backends.ts` (lines 1–296), `src/agents/claude-cli-runner.ts`, `src/agents/claude-code/{launcher.ts,mcp-bridge.ts,subagent-broadcast.ts}`, `src/agents/cli-brains/{codex-launch.ts,codex-account.ts}`, `src/agents/auto-verify.ts` (`Apache-2.0`).

## 1. Supported Official Coding CLIs & Security Patterns

| Coding CLI | Official Invocation (`cli-backends.ts`) | Session Persistence | Env & Sandbox Protection |
| :--- | :--- | :--- | :--- |
| **Claude Code** | `claude -p --output-format stream-json --verbose --include-partial-messages --tools ""` (stdin) | `--session-id` / `--resume {sessionId}` | `clearEnv: ["ANTHROPIC_API_KEY", "ANTHROPIC_API_KEY_OLD", "ANTHROPIC_AUTH_TOKEN"]` (prevents accidental API billing when using official subscription auth); tools routed through MCP server |
| **Codex CLI** | `codex exec --json --color never -c default_permissions="infinibot-chat" ...` (stdin) | `codex exec resume --json ... {sessionId}` (`thread_id`) | Read-only filesystem permission profile (`filesystem={":root"="read"}`) for chat turns; `clearEnv: ["OPENAI_API_KEY", "CODEX_API_KEY"]` |
| **Gemini CLI** | `gemini --output-format stream-json` (stdin) | `--resume {sessionId}` | `clearEnv: ["GEMINI_API_KEY", "GOOGLE_API_KEY"]`; `GEMINI_CLI_TRUST_WORKSPACE: "true"` |
| **Grok Build** | `grok --output-format streaming-json -p` (`--prompt-file` >100k chars) | `--resume {sessionId}` | `clearEnv` + bounded arg length |
| **OpenCode** | Declarative backend in `cli-backends.ts` | JSONL stream + session ID | Runs via official CLI binary |

## 2. Adaptation Plan for Orchestra's Rust Sandbox

- **Decision:** **`PORT_TO_RUST`** (declarative backend descriptor table + JSONL stream parser + `clearEnv` + stdin prompt piping into `rust-core/src/sandbox.rs` and `desktop-next/src-tauri/src/core_process.rs`).
- **Mandatory Orchestra Hardening:**
  1. Combine `clearEnv` with Paradev's strict environment allowlist (`desktop/src/main/terminals/env.ts`) so **zero** host credentials leak into child CLIs.
  2. Never auto-approve destructive shell/file mutations without Orchestra's independent operator approval gate (`approval_control.rs`) and Cedar policy check.
  3. Enforce `STRICT_OFFLINE` (refuse cloud-backed coding CLIs when `STRICT_OFFLINE=true`).
  4. Never bypass provider subscription rules or Terms of Service — invoke only officially installed CLI binaries using the user's own authorized login.
