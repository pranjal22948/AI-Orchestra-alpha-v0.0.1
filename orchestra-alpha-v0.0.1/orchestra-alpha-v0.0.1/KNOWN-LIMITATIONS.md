<!-- SPDX-License-Identifier: Apache-2.0 -->

# AI Orchestra v0.1.0-alpha — Known Limitations

1. **Pre-Release Alpha Status:** `v0.1.0-alpha` is an experimental pre-release, not a production-ready stable release.
2. **Physical RTX 5080 & Basalt Blackwell (`sm_120`):** RTX 5080 `<= 14.5 GiB` memory constraints were tested on physical NVIDIA L4 (`23 GiB`), not physical RTX 5080 hardware. Performance equivalence is NOT claimed; Basalt Blackwell inference remains unverified.
3. **Physical Apple Silicon Metal & MLX:** CI `macos-latest` runs on virtualized `Apple M1 (Virtual)` with `metal_detected: false`. Physical Metal/MLX GPU inference remains **BLOCKED**.
4. **macOS Code Signing & Notarization:** macOS ARM64 binaries and `AI Orchestra.app` are **unsigned and un-notarized**.
5. **Windows & macOS Generated-Code Isolation:** Untrusted generated-code execution fails closed (`BLOCKED`) on Windows and macOS; OS-isolated execution is verified on Linux Bubblewrap (`bwrap`).
6. **Pure-Coding 14B Champion Gap:** Direct `single_agent_14b` (`45/48`, `93.75%`) remains the verified pure-coding accuracy champion over `orchestra_gen18_unified_14b` (`42/48`, `87.50%`). Gen XIX (`c5870d5`) added `OutputType`-aware verification to block prose LLM verifiers on code prompts; physical 48-task re-benchmarking of that fix remains pending.
7. **Desktop Interactive UI Automation:** Native Windows desktop launch (`88.41 MB` RSS) and graceful shutdown are verified; automated interactive GUI click-through testing remains unverified.
8. **External Engine Server-Side Cancellation:** Client-side HTTP cancellation and headless service job cancellation (`8/8`) are verified; cancelling in-flight token generation inside an external inference server depends on engine RPC support.
9. **Distro-Specific Native VMs:** Fedora, Arch, and CachyOS installer paths are dry-run validated rather than tested inside dedicated distro VMs.
