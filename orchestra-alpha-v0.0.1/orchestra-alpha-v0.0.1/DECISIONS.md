<!-- SPDX-License-Identifier: Apache-2.0 -->

# AI Orchestra 2.0 — Decisions

Newest first. Each decision records context, choice and consequences. Historical decisions remain in Git history and prior docs.

## D-2.0-015 — Shield approval tokens are hashed, single-use and bound to the exact argv + policy
- Date: 2026-12-22. Status: accepted.
- Context: `ask` decisions need a human-approved way to run a specific command without turning into a blanket allow, and without storing bearer secrets in audit logs.
- Decision: `shield approve` stores only `SHA-256(token)` in SQLite alongside action, canonical resource, `argv_hash`, `policy_hash`, approver and expiry. `shield exec` validates policy first (deny never resolves/spawns), then atomically consumes the token inside an `IMMEDIATE` transaction only when every binding matches. Interpreters/shebang scripts/script wrappers are escalated to `ask` even if policy allows them; relative program paths, relative/empty PATH entries and Windows non-`.exe` targets are refused. The raw token is returned once to the approver and never logged.
- Consequence: Editing any argument, the policy, or replaying after use/expiry fails closed (`approval_invalid`) without consuming a valid token for the wrong argv. Tokens are bearer secrets for the TTL window (default 300 s) — treat them like one-time passwords.

## D-2.0-014 — Shield literal-argv runner is explicitly not a sandbox
- Date: 2026-12-22. Status: accepted.
- Context: The requirement forbids presenting a command runner as isolation or as stronger than it is.
- Decision: `run_literal_argv` spawns without a shell and strips known injection env vars, bounds output and kills on timeout, but allowed programs can still spawn arbitrary children and access anything the user account can. Approved interpreters run unrestricted. Child-process escape, TOCTOU between resolution and exec, and same-user filesystem access are not prevented. Audit chain is tamper-evident only: a writer with access to the log can recompute the whole chain; external anchoring is not implemented.
- Consequence: Docs, `SECURITY-STATUS.md` and CLI output keep "not a sandbox" language. Future work: route all child spawns (MCP, desktop) through Shield and consider OS-level sandboxing separately.

## D-2.0-013 — VEX lifecycle is metadata outside the hash chain; delete re-chains
- Date: 2026-12-22. Status: accepted.
- Context: Old experiences may become wrong (code changed, advice quarantined) and must stop being recommended without destroying evidence or invalidating historical content hashes.
- Decision: `status` (`active`/`expired`/`quarantined`) and `status_reason` are columns excluded from `entry_hash`; schema migration adds defaults for existing DBs. `quarantine` flips status; `expire` flips old rows; `delete` removes the row and rebuilds hashes/links over remaining rows (any previously exported chain head no longer matches — reported in output). `recommend` first verifies the chain and returns no matches if invalid. Secrets in task/evidence are redacted with `shield::redact_sensitive` before insert. Recommend output is advisory-only with `policy_authority: "shield"`.
- Consequence: Tampering with lifecycle fields is not detected by the hash chain (documented); content tampering is. Deletion is destructive to chain continuity by design and is visibly reported.

## D-2.0-012 — Desktop crate tested and built in WSL by fetching GUI crates online
- Date: 2026-12-22. Status: accepted for this iteration.
- Context: The offline WSL cache lacked `eframe`/`egui` and system libs for a desktop build; network access to `crates.io` was available.
- Decision: Run `cargo test --locked`, `cargo clippy`, and `cargo build --release --locked` for `desktop/` in WSL with online fetch for the missing crates (no new dependencies added; lockfile root version only changed). Builds targeted WSL home dirs, not the checkout.
- Consequence: Desktop code is now compile/lint/test verified in this environment; still no interactive GUI rendering evidence. Lockfiles stay committed and `--locked` succeeds.

## D-2.0-011 — Named-flag `constrain-plan` form added alongside positional form; desktop switched to it
- Date: 2026-12-22. Status: accepted.
- Context: The desktop button passed `--profile <path> --model-gib ... --ctx ... --concurrency ...` which the positional CLI could never parse; the path was a file, not a profile name.
- Decision: CLI accepts `--profile NAME --topology ... --layers ... --per-layer ... --base ... --kv ... [--actual-vram ...]`; legacy positional form kept. Desktop button now passes the flag form with `rtx5080-constrained`.
- Consequence: Both forms must remain covered by tests (CLI integration tests are backlog B-5).

## D-2.0-010 — Version identity `2.0.0-alpha.1`; historical docs preserved verbatim
- Date: 2026-12-22. Status: accepted.
- Context: Crates were `0.1.0-alpha` (tagged `v0.1.0-alpha`) with "Generation II" labels; 2.0 work is a dev prerelease on `orchestra-2.0-dev`.
- Decision: Bump `rust-core` and `desktop` manifests and lockfile root package entries to `2.0.0-alpha.1`; desktop renders `env!("CARGO_PKG_VERSION")` instead of hardcoded text. Older docs keep their historical statements; `CHANGELOG.md`/`SECURITY-AUDIT.md` get clearly dated 2.0 sections at the top.
- Consequence: No dependency graph change, so `--locked` stays valid. A release-time pass should refresh README/installer/SBOM/manifest.

## D-2.0-009 — VEX reuses only independently verified successes
- Date: 2026-12-22. Status: accepted.
- Context: Reusing model self-claims as "experience" would amplify wrong answers and make evaluation circular.
- Decision: `verified_success` requires a non-empty verifier and evidence; verifier names `self`, `model`, `llm`, `none`, `unverified` (case-insensitive, trimmed) are rejected. `recommend` uses exact task hash or token Jaccard ≥ 0.5 and returns only verified successes. Hash chain is tamper-evident, not tamper-proof; documented as such.
- Consequence: Users must run independent verification (tests, validators, human review) before recording experience. No automatic verifier integration yet (backlog D-4/C-5).

## D-2.0-008 — Shield uses ordered first-match-wins rules with fail-closed default deny
- Date: 2026-12-22. Status: accepted.
- Context: Policy needs to be predictable, auditable and conservative for computer-use actions; a last-match or priority-free model is harder to reason about.
- Decision: Rules evaluated in JSON order; first match wins. Built-in policy places deny rules first (credential paths `.ssh/.aws/.gnupg/.env/.pem/.key/id_rsa`, `.git` writes, `rm -rf`, `format`, `shutdown`, raw `dd`, curl-pipe-shell, cloud metadata endpoints), then narrow allows (workspace/temp fs, loopback HTTP, `git status/diff`, `cargo test/check`), then catch-all `ask`, with `default_effect: deny` when nothing matches. Paths normalized lexically (separators, `..`, `~`, drive letters) before matching.
- Consequence: Policy authors must order rules carefully; a `shield lint` is planned (B-1/B-4). Shield is a decision/audit layer, explicitly not an OS sandbox; text matching on shell commands is bypassable by obfuscation, so a gated literal-argv executor is the next task.

## D-2.0-007 — Governor never launches inference and never claims measured results
- Date: 2026-12-22. Status: accepted.
- Context: Planning mixed with execution would let unverified hardware assumptions drive real work.
- Decision: `governor.rs` composes existing `resource::evaluate_budget`, `cascade::predict_and_cascade`, `routing::classify_and_plan` into one JSON plan; outputs `measured: false`, explicit admission status/block reasons, mode, concurrency, budgets and `require_independent_verification: true`. Simulated profiles (`--scenario`) are labelled simulated in existing resource code; hardware without real telemetry blocks through the existing guard.
- Consequence: Wiring Governor into `run`/service is a separate explicit-flag task (D-3) and must preserve current default behavior.

## D-2.0-006 — Adapter discovery is loopback-only, documented-interface-only and never escalates to verified
- Date: 2026-12-22. Status: accepted.
- Context: External tools (OpenCode, NOCA, OpenShell, Colab MCP, local inference) must be inspected without screen scraping, credential extraction, or public tunnels.
- Decision: Probes only loopback URLs (HTTP allowed; redirects not followed), short timeouts, 256 KiB body cap, optional OpenCode Basic auth read from environment (`ORCHESTRA_OPENCODE_AUTH` or `OPENCODE_SERVER_PASSWORD`) and base64-encoded in memory only, never printed. `verified_end_to_end` is hard-coded `false`; tool detection is version/presence/config only.
- Consequence: Adapter entries stay `EXPERIMENTAL`; real integration requires separate implementation + end-to-end evidence (backlog E-1..E-6).

## D-2.0-005 — Canonical working tree and resource constraints
- Date: 2026-12-22. Status: accepted.
- Context: Two copies exist: the Git checkout on `D:\AI-Orchestra-Dev\workspace\AI-Orchestra` and the unversioned copy `D:\AI-Orchestra-Windows-Test` with logs and prebuilt binaries.
- Decision: Work only in the Git checkout on branch `orchestra-2.0-dev`; leave the Windows-Test copy untouched as evidence. Do not purchase services, bypass quotas, or create public tunnels. Azure for Students and Copilot Studio remain out of scope until access is confirmed.
- Consequence: All edits are versioned and reviewable via `git diff`; evidence binaries/logs remain preserved where they were.
