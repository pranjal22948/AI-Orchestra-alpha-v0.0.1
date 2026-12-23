<!-- SPDX-License-Identifier: Apache-2.0 -->

# NVIDIA NOCA & OpenShell Compatibility Investigation (AI Orchestra 2.0)

Recorded: 2026-12-23 (Iteration 4). No large dependencies were installed locally due to critical `C:` free storage (`0.43 GB` free).

## 1. NVIDIA OpenShell (`ai-openshell/openshell`)

- **License:** Apache License 2.0.
- **Primary language:** Rust (CNCF Sandbox project).
- **Platform support:**
  - Linux (primary, full kernel-level enforcement including Landlock).
  - macOS on Apple Silicon.
  - Windows with WSL 2 (experimental; native Windows paths via MXC under active development).
- **Security model:**
  - Kernel-level enforcement on file access, syscalls, and network connections.
  - Formal policy checks before applying changes.
  - Credential-safe providers: agents do not see raw credentials directly; OpenShell injects credentials only into approved traffic.
- **Orchestra 2.0 status:** `ADVISORY_ONLY / DISCOVERY_ONLY`.
  - Current `adapters::probe_openshell` checks binary presence only (`verified_end_to_end: false`).
  - **Do not** claim Orchestra's `Shield` module equals OpenShell's kernel-level sandbox.
  - Future adapter interface: route `shield exec` strict sandbox mode through OpenShell when a verified OpenShell runtime is detected and explicitly enabled by the user.

## 2. NVIDIA NOCA (`NVIDIA/NOCA` — NVIDIA Open Computer Agent)

- **License:** Apache License 2.0 (with `NOTICE` and `THIRD_PARTY_NOTICES.md`; automated license checks via `scripts/check-licenses.py`). Third-party bundled wheels/assets retain their own licenses (e.g., BSD, MPL-2.0).
- **Security disclosure:** Private vulnerability disclosure only via `psirt@nvidia.com` (PGP encouraged) or NVIDIA's Product Security Vulnerability Submission Form.
- **Orchestra 2.0 status:** `ADVISORY_ONLY / DISCOVERY_ONLY`.
  - Not installed locally due to disk constraints and because experimental computer-use agents must not receive unrestricted host access.
  - Future adapter interface: bounded, session-scoped computer-use adapter behind an explicit disposable sandbox + Shield `ask` approval per action.

## 3. Google Colab MCP Note

- Native Windows `uvx.exe` **is installed** at:
  `%USERPROFILE%\AppData\Roaming\Python\Python312\Scripts\uvx.exe`
- Absence of `uvx` inside WSL does **not** mean it is globally missing on the host.
- Persistent MCP session management and automatic cell-ID extraction remain deferred until authorized browser authentication is performed in a live session (no public tunnels).
