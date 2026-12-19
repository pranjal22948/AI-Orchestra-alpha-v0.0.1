<!-- SPDX-License-Identifier: Apache-2.0 -->

# Security Policy — AI Orchestra v0.1.0-alpha

## Supported Versions

| Version | Supported |
|---|---|
| `0.1.0-alpha` | Yes (current pre-release) |
| `0.0.1-alpha` | Historical baseline (upgrade to `0.1.0-alpha`) |

## Security Architecture Highlights

- **Loopback-Only Control Plane:** Headless service (`orchestra-core serve`) and monitoring endpoints bind to `127.0.0.1` by default and fail closed on non-loopback binds without a Bearer token.
- **Host-Outside-Sandbox Evaluation:** Untrusted model-generated code evaluation runs inside OS-enforced Bubblewrap (`bwrap --unshare-all`) on Linux and fails closed (`BLOCKED`) on Windows and macOS.
- **Independent Physical Resource Guards:** Hardware RAM, VRAM, storage, and thermal safety checks cannot be disabled by synthetic profiles or learned policies.
- **Dependency Auditing (`cargo-audit 0.23.0`):**
  - `rust-core` (131 dependencies): **0** vulnerabilities, **0** warnings.
  - `desktop` (318 dependencies): **0** vulnerabilities; 2 unmaintained transitive crate warnings (`paste` `RUSTSEC-2024-0436`, `ttf-parser` `RUSTSEC-2026-0192`).

## Reporting a Vulnerability

Do **not** open public GitHub issues for undisclosed vulnerabilities. Report privately via GitHub Security Advisories on `https://github.com/pranjal22948/AI-Orchestra-alpha-v0.0.1/security/advisories/new`.
