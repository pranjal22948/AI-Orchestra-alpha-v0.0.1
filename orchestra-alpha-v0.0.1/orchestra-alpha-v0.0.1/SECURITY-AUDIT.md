# Dependency & Release Security Audit — AI Orchestra Alpha v0.0.1

## AI Orchestra 2.0 Addendum — 2026-12-22 (branch `orchestra-2.0-dev`, dev prerelease `2.0.0-alpha.1`)

Everything above and below this addendum is the preserved historical v0.1.0-alpha audit and has not been rewritten. This addendum records only what changed on the 2.0 development branch; a live summary is kept in `SECURITY-STATUS.md`.

### New controls and how far they are verified

- **Shield policy engine (`rust-core/src/shield.rs`) — implemented, 5 unit tests, CLI smoke-tested.** Ordered first-match-wins rules (`allow`/`ask`/`deny`) with fail-closed default deny, lexical path/URL/shell normalization, built-in denials for credential paths (`.ssh`, `.aws`, `.gnupg`, `.env*`, `*.pem`, `*.key`, `id_rsa*`), `.git` metadata writes, destructive shell patterns (`rm -rf/-fr`, `format`, `shutdown`, raw `dd`), curl-pipe-shell and cloud metadata endpoints. **Limits:** pattern matching on shell text is bypassable by obfuscation; symlinks are not resolved; it is an authorization/audit decision layer, not an OS sandbox, and no runtime path is forced through it yet (gated executor is backlog B-3).
- **Shield audit log — implemented and tested.** Append-only JSONL with SHA-256 hash chain, file lock, and `audit-verify`. **Limit:** tamper-evident, not tamper-proof (a writer with full access can recompute the chain).
- **VEX (`rust-core/src/vex.rs`) — implemented, 3 unit tests, CLI smoke-tested.** SQLite experience store with hash chain; `verified_success` requires a non-empty independent verifier and evidence; self-claim verifiers (`self`, `model`, `llm`, `none`, `unverified`) are rejected; retrieval returns only verified successes (exact hash or Jaccard ≥ 0.5). **Limits:** tamper-evident only; task/evidence text stored verbatim without redaction (do not store secrets; backlog C-3).
- **Governor (`rust-core/src/governor.rs`) — implemented, 4 unit tests, CLI smoke-tested.** Composes the existing fail-closed resource guard, deterministic cascade and routing plan; reports `measured: false`; never launches inference.
- **Adapters (`rust-core/src/adapters.rs`) — implemented, 5 unit tests with loopback stubs; EXPERIMENTAL.** Loopback-only (`127.0.0.1`/`localhost`/`[::1]`), documented interfaces only, 2 s / 1.5 s timeouts, 256 KiB body cap, no redirects, OpenCode Basic auth read only from environment variables (`ORCHESTRA_OPENCODE_AUTH` / `OPENCODE_SERVER_PASSWORD`) and never printed. `verified_end_to_end` is hard-coded `false`. No public tunnels, no credential extraction from disk/browser, no screen scraping.
- **Desktop (`desktop/src/main.rs`) — 8 unit tests, clippy/fmt clean, debug+release compiled in WSL.** Runs `orchestra-core` as a literal argv child process (no shell), surfaces missing-binary path and bounded stderr/exit codes. No new network listeners.

### Dependency audit status

- No dependency versions changed in this iteration; only the root package version in both manifests and both `Cargo.lock` files (`0.1.0-alpha` → `2.0.0-alpha.1`).
- `cargo-audit` was **not** re-run locally (unavailable offline in the WSL registry cache). The unchanged historical CI job still runs `cargo-audit` on Linux once the workflow executes on the branch; the historical local advisories (two transitive `quick-xml` advisories via `eframe 0.31`) remain as recorded above.

### CI and verification evidence

- `.github/workflows/rust-ci.yml` now triggers on `orchestra-2.0-dev` and adds a Linux "CLI smoke tests for 2.0 commands" step (shield allow/deny/audit-verify, vex verified add + self-claim rejection + recommend + verify, governor deterministic path, adapters `--no-probe`). **Not yet executed on GitHub Actions** (`IMPLEMENTED_UNVERIFIED`).
- Local results: rust-core 93 tests passed, clippy/fmt clean, release build ok; desktop 8 tests passed, clippy/fmt clean, release build ok; Python 76 tests OK (skipped=1). Details in `TEST-RESULTS.md`.
- Deferred/blocked security items are tracked in `DEVELOPMENT-BACKLOG.md` Phases B/H and `BLOCKERS.md`.

---

## Scope & Methodology
- Inspected both committed lockfiles (`rust-core/Cargo.lock` and `desktop/Cargo.lock`), `.cargo/config.toml`, `rust-toolchain.toml` (`1.89.0`), and `SBOM.cyclonedx.json`.
- Python runtime uses standard library only (zero external `pip` dependencies).
- Both crates compile with `--locked` on Rust `1.89.0` across `ubuntu-latest` and `windows-latest` with `cargo clippy --all-targets --locked -- -D warnings`.

## Automated RustSec Vulnerability Audit (CI Run `49877170998`, Commit `e2fbf00`)
- **Tool:** `cargo-audit 0.23.0` (executed on `ubuntu-latest`)
- **Advisory DB Revision:** `6ec1da012ca7d3ca50dbd106194d42cbf6d84f3b` (`1,651` advisories)
- **Machine-readable artifact:** `validation-ci/rustsec-audit.json`

### Remediation & Current Advisory Status
| Crate | Before Remediation (`49865977702`) | After Remediation (`49877170998`) | Details |
|---|---:|---:|---|
| `rust-core` | 1 (`RUSTSEC-2026-0459`) | **0 vulnerabilities** | Remediated by controlled upgrade `rusqlite 0.32 -> 0.44` (`libsqlite3-sys 0.30.1 -> 0.41.0`) with Rust `1.89.0`. |
| `desktop` | 2 (`RUSTSEC-2026-0195`, `RUSTSEC-2026-0194`) | 2 (documented transitive) | Transitive `quick-xml 0.30.0` via `eframe 0.31` -> `zbus_xml 4.0.0` (accesskit). Desktop never parses untrusted external XML. Requires `eframe 0.38+` (MSRV `1.95`) in a future controlled GUI upgrade. |

## Runtime Security Controls Verified
- **Hardened loopback HTTP/1.1 transport (`rust-core/src/main.rs`):** 64 KiB max header cap, 16 MiB max body cap, checked `Content-Length` & chunk-size arithmetic, duplicate/ambiguous `Content-Length` + `Transfer-Encoding` smuggling rejection, loopback-only enforcement, and same-thread `TcpStream::shutdown(Shutdown::Both)` on emergency.
- **OS-isolated & nonce-authenticated code evaluation (`benchmark_quality.py`):** Linux Bubblewrap (`scripts/sandbox.sh`) with bounded 16 KiB pipe readers, `RLIMIT_AS`/`RLIMIT_CPU`/`RLIMIT_FSIZE`/`RLIMIT_NPROC`, `killpg` cleanup, separate `candidate.py` / `evaluator.py` with stdout redirection, hidden test cases, and 128-bit per-run nonce verdict. Fails closed (`BLOCKED`, zero subprocess spawn) without Bubblewrap.
- **Synthetic telemetry guard:** `ORCHESTRA_TELEMETRY_TRACE` rejected outside explicit `--allow-synthetic-telemetry` + `ORCHESTRA_TEST_MODE=1`; independent physical telemetry remains active.
- **Protected files verified byte-identical:** `config/models.example.json`, `config/model-recommendations.json`, all 16 `agents/*.md` profiles, and `.cargo/config.toml`.
