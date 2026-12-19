<!-- SPDX-License-Identifier: Apache-2.0 -->

# Contributing to AI Orchestra

Thank you for your interest in contributing to **AI Orchestra**.

## Core Principles

1. **Preserve the First Ideology:** Agents are not models. Avoid designs that force a separate loaded model instance per specialist agent.
2. **Preserve Safety & Honesty:** Never bypass hardware thermal, memory, storage, or sandbox protections, and never represent synthetic or constrained measurements as physical hardware equivalence.
3. **Preserve Protected Assets:** Do not silently alter the original model registry (`config/models.example.json`), recommendation catalog (`config/model-recommendations.json`), or the 16 baseline specialist profiles (`agents/*.md`) without explicit review.

## Development Workflow

1. Fork the repository and create a feature branch from `main` (or active development branch).
2. Keep changes focused and include deterministic regression tests.
3. Verify formatting, linting, and tests before opening a pull request:
   ```bash
   cargo fmt --check --manifest-path rust-core/Cargo.toml
   cargo fmt --check --manifest-path desktop/Cargo.toml
   cargo clippy --all-targets --locked --manifest-path rust-core/Cargo.toml -- -D warnings
   cargo clippy --all-targets --locked --manifest-path desktop/Cargo.toml -- -D warnings
   cargo test --locked --manifest-path rust-core/Cargo.toml
   cargo test --locked --manifest-path desktop/Cargo.toml
   python -m unittest discover -s tests -v
   ```
4. Never commit model weights, API keys, credentials, or personal machine paths.

## Licensing

By contributing to AI Orchestra, you agree that your contributions will be licensed under the **Apache License, Version 2.0** (`Apache-2.0`).
