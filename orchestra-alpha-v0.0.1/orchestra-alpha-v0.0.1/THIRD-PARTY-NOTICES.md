# Third-Party License Notices — AI Orchestra v0.1.0-alpha

AI Orchestra v0.1.0-alpha bundles no model weights and uses only the Python standard library on the Python side.
The Rust crates (`rust-core` and `desktop`) depend on open-source crates locked in `rust-core/Cargo.lock` and `desktop/Cargo.lock` (enumerated in `SBOM.cyclonedx.json`).

Primary direct Rust dependencies and their upstream licenses (verify exact license text in each crate's upstream repository or Cargo registry metadata):
- `serde`, `serde_json`, `reqwest`, `sha2`, `fs2`, `regex`, `ctrlc`, `eframe`, `egui`: Dual-licensed MIT OR Apache-2.0
- `rusqlite`: MIT (with bundled SQLite in the Public Domain)
- `libloading`: ISC

External inference engines (`Ollama`, `llama.cpp`, `Basalt`) and model weights are acquired and licensed separately by the user.
