# Security Policy — AI Orchestra Alpha v0.0.1

## Supported Versions

| Version | Supported |
|---|---|
| `0.0.1-alpha` | Yes (active experimental alpha) |

## Security Architecture Highlights

- **Loopback-Only Control Plane:** Monitoring and inference HTTP clients validate loopback destinations and enforce strict header/body size limits and bounded timeouts.
- **Host-Outside-Sandbox Evaluation:** Untrusted model-generated code evaluation runs inside OS-enforced Bubblewrap isolation on Linux with the trusted evaluator outside the sandbox, and fails closed (`BLOCKED`) when OS isolation is unavailable.
- **Independent Physical Resource Guards:** Hardware RAM, VRAM, storage, and thermal safety checks cannot be disabled by synthetic profiles or optimizer proposals.
- **Dependency Auditing:** CI runs `cargo-audit` against both Rust lockfiles (`rust-core/Cargo.lock`, `desktop/Cargo.lock`) and publishes a 436-component CycloneDX SBOM (`SBOM.cyclonedx.json`).
  - `rust-core`: **0** known RustSec vulnerabilities (Rust `1.89.0`, `rusqlite 0.44`).
  - `desktop`: 2 documented transitive `quick-xml 0.30.0` advisories (`RUSTSEC-2026-0195`, `RUSTSEC-2026-0194`) via `eframe 0.31` / `zbus_xml`; the desktop client parses no untrusted XML.

## Reporting a Vulnerability

Please do **not** open public GitHub issues for undisclosed security vulnerabilities. Report them privately via GitHub Security Advisories on `https://github.com/pranjal22948/AI-Orchestra-alpha-v0.0.1/security/advisories/new`. Include reproduction steps, affected files, and impact assessment.
