<!-- SPDX-License-Identifier: Apache-2.0 -->

# AI Orchestra 2.0 — Security Status

Date: 2026-12-22. Branch `orchestra-2.0-dev`. This is a live status summary; the historical audit remains in `SECURITY-AUDIT.md` (with a dated 2.0 addendum).

## Summary

| Area | State | Honest description |
|---|---|---|
| Shield policy engine | Implemented, unit + CLI smoke verified | Authorization/audit *decision* layer with ordered first-match-wins rules and fail-closed default deny. **Not an OS sandbox** and nothing in the runtime is forced through it yet. |
| Shield audit log | Implemented, unit + CLI smoke verified | Append-only JSONL with SHA-256 hash chain and file lock; tamper-evident, not tamper-proof (a writer with full access can recompute the chain). |
| VEX store | Implemented, unit + CLI smoke verified | SQLite with hash chain; rejects self-claim verifiers for `verified_success`; tamper-evident, not tamper-proof; task/evidence text stored verbatim (no redaction yet — do not store secrets). |
| Governor | Implemented, unit + CLI smoke verified | Reuses existing fail-closed resource guard (memory/disk/thermal/telemetry freshness) and reports `measured: false`; does not execute anything. |
| Adapter discovery | Implemented, unit-tested with loopback stubs, EXPERIMENTAL | Loopback-only, documented interfaces only, short timeouts, bounded body reads, no redirect following, no credential extraction/logging. `verified_end_to_end` always `false`. |
| Loopback HTTP service, sanitizer, sandbox scripts | Historical, unchanged | Previously verified controls preserved; no regression introduced this iteration (Python suite 76 tests OK, Rust 93 tests pass). |
| Desktop ↔ core invocation | Implemented, unit verified | Literal argv via `Command` (no shell), bounded stderr capture; missing binary/exit codes surfaced to the user. |
| Dependency audit | Historical only | No dependency versions changed this iteration (only root crate versions), but `cargo-audit` was not re-run locally (offline). CI Linux job runs `cargo-audit`. Historical two transitive desktop advisories (`quick-xml` via `eframe 0.31`) are unchanged and documented in `SECURITY-AUDIT.md`. |

## Threat model notes for the new 2.0 surfaces

- **Shield matching is lexical.** Paths are normalized by text (separators, `..`, `~`, drive letters), but symlinks are not resolved and shell strings are matched by pattern. Obfuscated commands can bypass shell rules; the rule set is conservative (denies first, asks by default) rather than a complete parser. A gated literal-argv executor is the next task; do not market Shield as sandboxing until then.
- **Secrets in paths/commands.** Shield checks resource strings against credential patterns (`.ssh`, `.aws`, `.gnupg`, `.env*`, `*.pem`, `*.key`, `id_rsa*`). Audit entries store action/resource/actor/decision; do not pass secrets inside resource strings. VEX stores task/evidence text as given; redaction is backlog C-3.
- **Network probes.** Only `127.0.0.1` / `localhost` / `[::1]` URLs are probed (`adapters.rs` checks the host before any request); non-loopback URLs are rejected with an error string and no connection. OpenCode Basic auth is read from env and never emitted in JSON or errors. `POST` is never used by discovery.
- **No new network listeners** were added. No public tunnels. No credentials were read from disk or browser stores.
- **Desktop subprocess calls**: `core_path` honors `ORCHESTRA_CORE_BIN`; this is intentional operator control, equivalent to PATH trust. No shell interpolation anywhere.
- **Fail-closed defaults**: Shield `default_effect: deny`; Governor delegates to resource guard that blocks on low disk/high temperature/stale or synthetic telemetry (unless explicit test mode); VEX rejects unverified reuse.

## Open security work (see `DEVELOPMENT-BACKLOG.md`)

- B-1/B-4 policy lint; B-2 approval tokens; B-3 gated executor.
- C-1/C-2 retention and external anchoring for VEX chain; C-3 secret redaction.
- H-1 `cargo-audit` re-run in CI; H-2 computer-use threat model document; H-3 normalization adversarial tests; H-4 concurrent writer tests.
- E-1..E-4 adapter integrations must go through documented APIs with approval-gated tool use and no credential scraping.

## Non-claims

- No penetration test, fuzzing campaign, or third-party security review has been performed on the 2.0 modules.
- "Verified" in VEX means a caller-supplied independent verifier label and evidence text; it is an integrity workflow, not proof of correctness.
