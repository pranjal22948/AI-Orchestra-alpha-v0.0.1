# Dependency Inventory — AI Orchestra Alpha v0.0.1

- **Python runtime**: Standard library only (`python3 >= 3.10`, zero third-party `pip` packages required).
- **`rust-core/Cargo.lock`**: 133 locked packages (Rust 1.88.0).
- **`desktop/Cargo.lock`**: 391 locked packages (Rust 1.88.0).
- **Unique Rust packages across both crates**: 434 (full CycloneDX 1.5 SBOM in `SBOM.cyclonedx.json`).

## Direct Rust Dependencies
| Crate | Direct Dependencies (from `Cargo.toml`) |
|---|---|
| `rust-core` | `serde_json 1`, `reqwest 0.12` (`blocking`, `json`), `rusqlite 0.32` (`bundled`), `sha2 0.10`, `fs2 0.4`, `regex 1`, `ctrlc 3`, `libloading 0.8` |
| `desktop` | `eframe` (egui native desktop frontend) |

## Complete Locked Crate Summary (Top-Level & Transitive)
See `SBOM.cyclonedx.json` for all locked crate versions, `pkg:cargo` PURLs, and SHA-256 checksums.
