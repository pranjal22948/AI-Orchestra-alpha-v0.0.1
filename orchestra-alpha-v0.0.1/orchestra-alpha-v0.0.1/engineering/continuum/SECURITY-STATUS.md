# Security Status

- **Tauri IPC surface:** Narrow typed commands only; NO `execute_shell`, NO arbitrary filesystem read/write.
- **CSP:** `default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self'; connect-src 'self' http://127.0.0.1:* http://localhost:*;`
- **Markdown sanitization:** DOMPurify + Marked; untrusted HTML/scripts stripped.
- **Workflow imports:** Size/node/edge/DAG bounded; `permissions_granted` unconditionally forced `false` in both frontend and backend.
- **Shield OS Sandbox Strict Mode:** Explicitly disabled and disclosed as disabled until full execution-path isolation is verified.
- **Vault:** Disabled until approved OS keychain / KeePassXC integration.
