# AI Orchestra — Security, Isolation & Defensive Intelligence Research

> **Non-Negotiable Policy:** Orchestra is strictly **defensive, local-first, and least-privilege**. Autonomous intrusion, credential theft, lateral movement, persistence, C2, and security-control bypass workflows are **permanently prohibited**. Model choice (including abliterated/uncensored local models) **never** grants additional execution privileges.

## 1. High-Value Defensive & Isolation Acquisitions

| Technology | Commit | License | Integration Target | Security Value |
|---|---|---|---|---|
| **`pydantic/monty`** | `14ddf4b87f` | **MIT** | `rust-core/src/sandbox.rs` | **NEW P0 DISCOVERY:** Pure-Rust, memory-bounded Python sandbox purpose-built for AI-generated code (`1,717` code files, `crates/monty-alloc`, fuzz-tested). Complements Linux `bwrap` with sub-ms in-process isolation across Linux/Win/macOS. |
| **`VirusTotal/yara-x`** | `4d30e6e62e` | **BSD-3-Clause** | `rust-core/src/shield.rs` | **P0:** Pure-Rust rewrite of YARA (`299` Rust/C API files). Enables high-speed native scanning of agent skills, MCP payloads, downloads, and artifacts without Python/C-YARA fragility. |
| **`NVIDIA/SkillSpector`** | `01e8c1d51f` | **Apache-2.0** | `rust-core/src/shield.rs` (Skill Shield) | **P0:** Pre-install auditor for AI agent skills, plugins, and MCP servers combining static analysis, YARA signatures, and OSV.dev lookups to catch prompt injection, exfiltration, and supply-chain attacks. |
| **`containers/bubblewrap`** | `0.13.1` (live) | LGPL-2.0+ | `rust-core/src/sandbox.rs` | **P0 (Already Live):** Verified unprivileged `--unshare-all`, `--clearenv`, workspace-only bind. Next step: wire directly into `shield exec --sandbox` & `enforce.rs`. |
| **`cedar-policy/cedar`** | `48982583c0` | **Apache-2.0** | `rust-core/src/shield.rs` | **P1:** Formally verified Rust capability-based policy engine for declarative `permit`/`forbid` authorization over tools, paths, network egress, and approvals. |
| **`bytecodealliance/wasmtime`** | Verified `HEAD` | **Apache-2.0** | Future plugin runtime | **P1:** Cross-platform WASI capability sandbox for untrusted plugins on Linux, Windows, and macOS (where `bwrap` is unavailable). |
| **`rustsec/rustsec`** + **`google/osv-scanner`** | Verified `HEAD` | Apache-2.0/MIT | CI / local audit | **P0/P1:** Automated CVE and supply-chain verification over `Cargo.lock`, `package-lock.json`, and Gradle lockfiles. |
| **`gitleaks/gitleaks`** | Verified `HEAD` | **MIT** | `sentinel.rs` + Git hooks | **P1:** Prevents accidental secret/key exposure in commits, tool outputs, and Singularity patches. |
| **`promptfoo/promptfoo`** + **`NVIDIA/garak`** | Verified `HEAD` | MIT / Apache-2.0 | Offline eval suite | **P1/P2:** Automated prompt-injection, jailbreak, and exfiltration regression testing against Shield & MCP sanitizer. |
| **`sigstore/cosign`** | Verified `HEAD` | **Apache-2.0** | Release pipeline (Stage K) | **P2:** Cryptographic signing & provenance verification for AppImage and Android APK releases. |
| **`firecracker-microvm/firecracker`** | Verified `HEAD` | **Apache-2.0** | Future RTX 5090 Linux host | **P2:** Hardware-virtualized KVM microVM tier for high-risk untrusted code execution when `/dev/kvm` is present. |

## 2. Defensive-Only Boundary & Explicit Rejections

| Technology | Decision | Rationale |
|---|---|---|
| **`usestrix/strix`** (`1435efc26a`, Apache-2.0) | **P2 — Methodology Reference ONLY** | Adopt its **PoC-backed finding validation** workflow (requiring reproducible verification before reporting a bug so static-analysis false positives are eliminated). Do not import autonomous external-target pentesting. |
| **`BitterSecurity/Decepticon`** | **REJECTED** | Autonomous Red Team / C2 / lateral-movement / exploitation orchestration platform (Sliver/BloodHound). Violates Orchestra's defensive-only policy. |
| **`0x4m4/hexstrike-ai`** | **REJECTED (Bulk Import)** | MCP server exposing 150+ unrestricted offensive pentest tools violates Shield's least-privilege and explicit-approval architecture. Only individually reviewed defensive scanners (e.g., `semgrep`, `trivy`, `gitleaks`, `osv-scanner`) may be wrapped behind Shield. |

## 3. Immediate Hardening Priorities for Existing Orchestra Modules
1. **Wire `sandbox.rs` into `shield exec` & `enforce.rs`** so every approved Linux subprocess runs inside `bwrap --unshare-all --clearenv` by default.
2. **Integrate `proptest` + `cargo-mutants` + `Kani`** on `cli_args.rs`, `forge_fs.rs`, `mcp.rs`, `approval_control.rs`, and `sandbox.rs` to prove security guards cannot be silently weakened.
3. **Preserve strict non-auto-activation:** Imported skills, MCP servers, or discovered repos must pass Skill Shield (`YARA-X` + `SkillSpector` rules + `OSV`) and explicit user approval before activation.
