<!-- SPDX-License-Identifier: Apache-2.0 -->

# AI Orchestra 2.0 — Next Tasks

Status date: 2026-12-22 (after Iteration 2). Full backlog with acceptance criteria: `DEVELOPMENT-BACKLOG.md`.

## Immediate next task (exact)

**Iteration 4 completed** the functional Material 3 desktop workspace (`desktop/src/state.rs`, `desktop/src/main.rs` — 8 tabs, Dark/Light themes, async runner, `11/11` desktop tests, clippy + release build clean), `NOCA-OPENSHELL-COMPATIBILITY.md`, and `WINDOWS-PACKAGING-2.0.md`.

**Next:**
1. **Live local inference verification** — start an authorized local server (`opencode serve` on loopback or Ollama) and run one bounded live task via `governor-run --opencode-url` / AI Chat tab; save sanitized evidence.
2. **Native Windows 2.0 build & package** — follow `WINDOWS-PACKAGING-2.0.md` on `D:` once native Windows `rustc`/`cargo` (MSVC) is installed, keeping `D:\AI-Orchestra-Windows-Test` untouched.

## Then, in order

1. **Shield follow-ups** — route MCP server spawn (`mcp.rs`) and desktop/core child launches through the Shield approval/audit model; add approval for `--cwd` confinement and a policy option to deny interpreters entirely; document literal-argv runner limits in user-facing docs.
2. **B-1/B-3 hardening** — fuzz/adversarial tests for policy parser and normalize_path (unicode lookalikes, mixed separators, overlong paths); audit-chain external anchoring design note (chain rewrite by a writer with DB/log access is undetectable without an external anchor).
3. **E-1/E-2 OpenCode adapter follow-ups** — poll session status/messages with bounded wait for a prompt turn; optional `--wait-ms` that returns timeout without claiming completion; never run paid prompts in tests; use `ORCHESTRA_OPENCODE_AUTH`/`OPENCODE_SERVER_PASSWORD` only.
4. **D-2 MCP live prerequisite** — when `uvx` is installed by the user with explicit authorization, run `mcp probe --command <abs uvx> --arg git+https://github.com/googlecolab/colab-mcp` and record live handshake evidence; keep live Colab tasks out of automated tests.
5. **D-3 Governor runtime** — design an explicit, opt-in local-endpoint model execution path behind Shield approval + resource guard, with VEX recording only after independent verification; keep `governor-run` fail-closed until then.
6. **F-2/F-3 desktop** — add 2.0 panel entries for `governor-run` (deterministic only), `shield exec` approval flow, and `adapters opencode` status; move advisory commands off the UI thread onto the existing channel pattern; replace key-scanning telemetry parsing.
7. **G-1/H-1** — installer/version checks for `2.0.0-alpha.1`; re-run `cargo-audit` in CI; Windows packaging script/CI job.
8. **Priority 2 investigation (not started)** — read NVIDIA NOCA / OpenShell docs/source via primary URLs and write a threat-model note; installation only in an authorized disposable environment.

## Explicitly not next (blocked on prerequisites)

- NVIDIA NOCA / OpenShell end-to-end installation and tasks (`BLOCKERS.md` B-3).
- Real LLM inference verification and multi-model comparison (`BLOCKERS.md` B-5).
- Physical RTX 5080 / Apple Silicon validation (`BLOCKERS.md` B-11).
- GitHub Actions execution of the workflow (`BLOCKERS.md` B-10 — origin is a local WSL repo).
- Azure for Students / Microsoft Copilot Studio (access unconfirmed — out of scope).
- Interactive GUI click-through automation and native Windows rebuild (`BLOCKERS.md` B-1, B-8).
