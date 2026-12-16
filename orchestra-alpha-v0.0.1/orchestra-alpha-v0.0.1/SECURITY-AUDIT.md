# Dependency & Release Security Audit — AI Orchestra Alpha v0.0.1

## Scope & Methodology
- Inspected both committed lockfiles (`rust-core/Cargo.lock` and `desktop/Cargo.lock`), `.cargo/config.toml`, and `SBOM.cyclonedx.json` (434 components covering all 432 unique locked external packages).
- Python runtime uses standard library only (zero external `pip` dependencies).
- Both crates compile with `--locked` on Rust 1.88.0 across `ubuntu-latest` and `windows-latest` with `cargo clippy --all-targets --locked -- -D warnings`.

## Automated RustSec Vulnerability Audit (CI Measured)
- **Tool:** `cargo-audit 0.23.0` (executed on `ubuntu-latest` in CI run `49861817140`)
- **Advisory DB Revision:** `6ec1da012ca7d3ca50dbd106194d42cbf6d84f3b` (`1,651` advisories, updated `2026-12-16T11:38:03+01:00`)
- **Audited Timestamp (UTC):** `2026-12-16T17:46:00Z`
- **Machine-readable artifact:** `validation-ci/rustsec-audit.json`

### Reported Advisories & Warnings
| Crate | Advisories Found | Advisory IDs & Packages | Warnings | Policy Action |
|---|---:|---|---|---|
| `rust-core` | 1 | `RUSTSEC-2026-0459` (`libsqlite3-sys 0.30.1`) | 0 | Documented; no uncontrolled lockfile upgrade during Alpha v0.0.1 RC freeze. Scheduled for controlled dependency refresh in Phase 5 after lockfile compatibility verification. |
| `desktop` | 2 | `RUSTSEC-2026-0195`, `RUSTSEC-2026-0194` (`quick-xml 0.30.0`, transitive via `eframe`/`egui`) | 5 `unmaintained` | Documented; desktop does not parse untrusted external XML. Scheduled for controlled `eframe`/`egui` refresh in Phase 5. |

## Runtime Security Controls Verified
- **Loopback-only HTTP inference endpoints:** `127.0.0.1`, `localhost`, `[::1]`; no credentials, redirects, queries, or fragments.
- **Honest active TCP cancellation:** Same-thread `TcpStream` with `Shutdown::Both` + drop on emergency; zero abandoned background workers; verified server-observed client disconnect (`server_saw_client_disconnect: true`, `server_side_cancellation_verified: false`).
- **Loopback-only read-only monitoring:** `monitor.py` & `orchestra-core monitor` with strict `Host` header validation (`403` on mismatch) and CSP headers.
- **OS-isolated code evaluation:** `benchmark_quality.py` executes model-generated code strictly inside Linux Bubblewrap (`scripts/sandbox.sh`, unshared network/PID/mount namespaces, `RLIMIT_AS`/`RLIMIT_CPU`/`RLIMIT_FSIZE`, process-group kill on timeout) and fails closed (`BLOCKED`, zero subprocess spawn) on Windows or when `bwrap` is unavailable.
- **Synthetic telemetry guard:** `ORCHESTRA_TELEMETRY_TRACE` is rejected outside explicit `--allow-synthetic-telemetry` + `ORCHESTRA_TEST_MODE=1`, while independent physical telemetry (`mem()`) remains active in `WaveMonitor`.
- **Protected files verified byte-identical:** `config/models.example.json`, `config/model-recommendations.json`, all 16 `agents/*.md` profiles, `rust-core/Cargo.lock`, `desktop/Cargo.lock`, and `.cargo/config.toml`.
