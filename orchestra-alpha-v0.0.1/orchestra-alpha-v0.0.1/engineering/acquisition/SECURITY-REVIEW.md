# AI Orchestra — Acquired Source Security Review (`04-security-reviews/`)

> **Honest Scope:** This review covers license verification, repository provenance, obvious unsafe patterns, and architectural trust boundaries for all `20` acquired repositories. Full line-by-line cryptographic/memory-safety audits are required per component before enabling production code paths.

## 1. Security Clearance Summary
| Component | Commit | License | Security Assessment & Mandatory Guardrails |
|---|---|---|---|
| **`asg017/sqlite-vec`** | `04d28bd217` | Apache-2.0/MIT | **LOW RISK (C extension):** Zero network, zero filesystem outside SQLite handle. Fuzz vector deserialization inputs via `proptest`/`LibAFL`. |
| **`pydantic/monty`** | `14ddf4b87f` | MIT | **HIGH VALUE / DEFENSE-IN-DEPTH:** Verified `LimitedAllocator` (`set_hard_limit`, `charge`, `refund`). Treat as secondary sandbox inside `bwrap`, never sole OS boundary. |
| **`NVIDIA/SkillSpector`** | `94770978f4` | Apache-2.0 | **DEFENSIVE ASSET:** Staged `4` YARA rule files (`agent_skills.yar`, `cryptominers.yar`, `hacktools.yar`, `webshells.yar`). Do not run unreviewed third-party Python scanners directly; execute rules natively in Rust via `yara-x`. |
| **`VirusTotal/yara-x`** | `4d30e6e62e` | BSD-3-Clause | **HIGH VALUE:** Memory-safe Rust rewrite of YARA; enforce scan timeouts & max file size bounds. |
| **`cedar-policy/cedar`** | `48982583c0` | Apache-2.0 | **HIGH VALUE:** Formally verified Rust policy evaluator; default-deny semantics match Shield. |
| **`modelcontextprotocol/rust-sdk` (`rmcp`)** | `7dde3fffee` | Apache-2.0 | **REQUIRED GUARD:** Must wrap with Orchestra's Unicode-tag sanitizer (`fcc5811`), SHA-256 tool-description pinning, response size cap, and `bwrap` stdio isolation. |
| **`notef-neighbor/musedive-android`** | `7aceac2de2` | Apache-2.0 | **HIGH SENSITIVITY (AccessibilityService):** Stripped all Meta/Muse cloud & Mac relay files (`39` local Kotlin files staged). Preserved built-in **`PaymentStop.kt`** & **`MuseCursor.kt`**. Must block password/OTP/banking screens, enforce visible stop button, and honor `STRICT_OFFLINE`/`PHONE_ONLY`. |
| **`n0-computer/iroh`** | `8c8b4be4f9` | Apache-2.0/MIT | **STRONG CRYPTO:** Ed25519 node identity + TLS/QUIC. Require explicit QR/code peer pinning in Keystore/Vault and instant revocation. |
| **`google-research/harness2` & `gepa`** | `68688175` / `787d1519` | Apache-2.0 / MIT | **BOUNDARY RULE:** Keep model weights frozen; forbid self-improvement loops from modifying `shield.rs`, `sandbox.rs`, `enforce.rs`, `vault.rs`, or `approval_control.rs`. |

## 2. Rejected / License-Blocked Components (`08-rejected-components/`)
- **`BitterSecurity/Decepticon`:** **REJECTED** — autonomous offensive Red Team / C2 / lateral-movement platform.
- **`0x4m4/hexstrike-ai`:** **REJECTED (bulk import)** — unrestricted 150+ offensive pentest MCP server.
- **`lightpanda-io/browser` (`AGPL-3.0`), `searxng` (`AGPL-3.0`), `firecrawl` (`AGPL-3.0`), `piper1-gpl` (`GPL-3.0`), `n8n` (`SUL`), `restate` (`BSL-1.1`):** **LICENSE_BLOCKED** for source acquisition/linking into Apache-2.0 Orchestra.
