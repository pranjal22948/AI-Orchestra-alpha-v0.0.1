<!-- SPDX-License-Identifier: Apache-2.0 -->

# Orchestra Automation Engine

Module: `rust-core/src/automation.rs` (zero extra crate dependencies).

## Guarantees
- **Deterministic zero-LLM scheduling:** `due_check()` never consumes AI tokens.
- **Crash-safe persistence:** `workflows.json` protected by exclusive `fs2` lock and atomic `.tmp`/`.bak` swap under `<sessions>/automation`.
- **Idempotency & duplicate prevention:** `seen_event_keys` rejects repeated triggers for the same `workflow_id:event_key` with `skipped_duplicate`.
- **Recursion guard:** `MAX_AUTOMATION_DEPTH = 3` rejects recursive automation loops.
- **Human approval gating:** Workflows with `--requires-approval` record `awaiting_approval` until explicitly triggered with `--approved`.
- **Budget & retry policy:** External AI backends enforce `max_requests` at the backend; exponential backoff helper is bounded.
- **Pause/resume & global emergency stop:** `emergency-stop on` blocks subsequent triggers immediately.

## CLI
```text
orchestra-core automation status
orchestra-core automation due
orchestra-core automation emergency-stop on|off
orchestra-core automation pause|resume <id>
orchestra-core automation add --id <id> --name <name> --trigger manual|interval|event [--interval-secs N] --backend deterministic|opencode|openclaw|noca --payload <text> [--requires-approval] [--max-requests N]
orchestra-core automation trigger <id> [--event-key K] [--approved]
```

## Current Honest Limitations
- External AI/computer-use steps reserve budget and emit `dispatched_plan_only`; live execution through Governor + Shield + OpenCode/OpenClaw adapters is orchestrated externally or via explicit CLI invocation.
- Emergency stop blocks future triggers immediately; cancelling already-running external subprocesses requires stopping the active runner/session.