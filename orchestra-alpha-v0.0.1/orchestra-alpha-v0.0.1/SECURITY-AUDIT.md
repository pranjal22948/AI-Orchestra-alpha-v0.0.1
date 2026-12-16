# Dependency & Release Security Audit — AI Orchestra Alpha v0.0.1

## Scope & Methodology
- Inspected both committed lockfiles (`rust-core/Cargo.lock` and `desktop/Cargo.lock`) and `.cargo/config.toml`.
- Python runtime uses standard library only (zero external `pip` dependencies).
- Both crates compile with `--locked` on Rust 1.88.0 across `ubuntu-latest` and `windows-latest` with `cargo clippy --all-targets --locked -- -D warnings`.

## Vulnerability Audit Status (Honest Reporting)
- **Lockfile integrity**: Both `Cargo.lock` files are complete, pinned, and contain crates.io SHA-256 checksums for every external crate.
- **Offline / Advisory DB Note**: `cargo-audit` (RustSec advisory database lookup) is not bundled in the offline release environment; operators should run `cargo audit -f rust-core/Cargo.lock` and `cargo audit -f desktop/Cargo.lock` in a networked environment before production deployment.
- **Uncontrolled upgrades policy**: No uncontrolled dependency upgrades were performed during Alpha v0.0.1 stabilization to preserve lockfile determinism.

## Runtime Security Controls Verified
- Loopback-only HTTP inference endpoints (`127.0.0.1`, `localhost`, `[::1]`; no credentials, redirects, queries, or fragments).
- Loopback-only read-only monitoring (`monitor.py` & `orchestra-core monitor`) with strict `Host` header validation (`403` on mismatch) and CSP headers.
- Linux Bubblewrap (`scripts/sandbox.sh`) verified with positive/negative network controls, workspace read-only/isolation, PID namespace isolation, cleared env, and fail-closed exit when `bwrap` is absent.
- Synthetic telemetry (`ORCHESTRA_TELEMETRY_TRACE`) strictly blocked outside explicit `--allow-synthetic-telemetry` + `ORCHESTRA_TEST_MODE=1`, while independent physical telemetry checks remain active.
