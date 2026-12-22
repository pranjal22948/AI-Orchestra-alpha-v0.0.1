<!-- SPDX-License-Identifier: Apache-2.0 -->

# AI Orchestra 2.0 — Next Tasks

Status date: 2026-12-22. Full backlog with acceptance criteria: `DEVELOPMENT-BACKLOG.md`.

## Immediate next task (exact)

**Phase B-2/B-3 — gated execution for Shield.**
1. Add `shield evaluate --require-approval` (or `shield approve`) so an `ask` decision can produce a single-use, time-bounded approval token recorded in the audit chain, and `shield authorize` to validate it. Unit tests: reuse rejected, expiry rejected, tampered token rejected.
2. Add `shield exec ACTION RESOURCE -- argv...`: evaluate the decision, refuse unless `allow` or a valid approval token, spawn the literal argv (never through a shell), bound stdout/stderr, and append the outcome to the audit chain. Tests: deny path spawns nothing; allow path runs a harmless command; audit entries verify.
3. Keep the existing `shield evaluate` behaviour unchanged.

Rationale: Shield currently decides and audits, but nothing enforces the decision. Until a gated runner exists, Shield must not be presented as a sandbox or enforcement mechanism.

## Then, in order

1. **B-1/B-4** — `config/shield-policy.example.json` matching the built-in policy plus `shield lint` for shadowed allow rules and ordering hazards.
2. **B-5** — Rust integration tests spawning the built `orchestra-core` binary for the 2.0 CLI commands (so CI catches CLI/desktop contract drift like the original `constrain-plan` bug).
3. **H-3** — normalization adversarial cases: Windows device paths (`\\?\`), UNC paths, mixed separators, unicode lookalikes, trailing dots/spaces.
4. **C-3** — VEX redaction/max-size guard so task/evidence text cannot store obvious secrets.
5. **F-2/F-3** — move desktop advisory commands off the UI thread onto the existing channel pattern; replace key-scanning telemetry parsing.
6. **G-1** — installer/version checks for `2.0.0-alpha.1`.
7. **E-1** — OpenCode HTTP client behind Shield approval, tested against a loopback mock server only (no real credentials in tests).

## Explicitly not next (blocked on prerequisites)

- NVIDIA NOCA / OpenShell end-to-end installation and tasks (`BLOCKERS.md` B-3).
- Real LLM inference verification and multi-model comparison.
- Physical RTX 5080 / Apple Silicon validation.
- Azure for Students / Microsoft Copilot Studio (access unconfirmed — out of scope).
- Interactive GUI click-through automation and native Windows rebuild.
