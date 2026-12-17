# Dependency & Release Security Audit — AI Orchestra Alpha v0.0.1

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
