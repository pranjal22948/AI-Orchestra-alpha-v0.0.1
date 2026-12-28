# AI Orchestra — Reconciled Defect & Technical-Debt Register

> **Checkpoint:** `5296a8e` + Global Technology Discovery Audit (`orchestra-2.0-stabilization`)

| ID | Severity | Component | Description | Status | Planned Resolution |
|---|---|---|---|---|---|
| `OMEGA-BLK-VK` | **High (HW)** | `mobile-android` (`libggml-vulkan.so`) | Pixel 10 `PowerVR DXT-48-1536` throws `vk::Device::createComputePipeline: ErrorUnknown` under `llama.cpp` Vulkan | **Quarantined (`GGML_VK_VISIBLE_DEVICES=-1`)** | Evaluate `google-ai-edge/LiteRT-LM` (`fc17a81321`, Apache-2.0) GPU/NPU delegate alongside `llama.cpp` CPU |
| `OMEGA-BLK-TPU` | **Medium (HW)** | `mobile-android` | No public Android API exists to execute arbitrary GGUF weights directly on Tensor G5 TPU | **Confirmed Unsupported** | Route TPU workloads through official `ML Kit GenAI` (`Gemini Nano`) & `LiteRT-LM` delegates |
| `OMEGA-BLK-VOICE` | **High** | Desktop + Android Voice | Android `SpeechRecognizer` can silently depend on online packs; Linux host lacks offline STT/TTS binaries | **Open (Stage E)** | Integrate unified Apache-2.0/MIT `sherpa-onnx` + `Moonshine` + `Kokoro-82M` + `Silero VAD` |
| `PROD-WIRE-01` | **High** | `rust-core/src/sandbox.rs`, `shield_cli.rs`, `enforce.rs` | `bwrap` OS sandbox is live and tested (`3/3`) and exposed via `shield sandbox-probe`, but not yet default execution wrapper for `shield exec` | **Open (Next Unblocked Slice)** | Wire `sandbox.rs` into `shield exec --sandbox` & approved execution paths |
| `PROD-WIRE-02` | **High** | `rust-core/src/singularity.rs`, `server.rs`, `desktop-next` | `singularity::run_worktree_mission` is tested (`2/2`) but not yet wired to CLI (`mission run-worktree`), HTTP (`POST /api/missions/<id>/execute-worktree`), or live Ollama/Basalt `PatchProvider` | **Open (Next Unblocked Slice)** | Expose CLI/HTTP endpoints + wire `Observatory.svelte` to `GET /api/observatory` via Tauri IPC |
| `CTX-DEBT-01` | **Medium** | `rust-core/src/context.rs` | Naive file slicing consumes unnecessary tokens on large repositories | **Open (P0 Acquisition)** | Integrate `tree-sitter` + Aider PageRank RepoMap + Goose `StructuredSummary` (Phase 7G.2) |
| `SEC-DEBT-01` | **Medium** | `rust-core/src/shield.rs` | Regex-only skill/MCP inspection lacks YARA signature and OSV CVE scanning | **Open (P0 Acquisition)** | Integrate `VirusTotal/yara-x` + `NVIDIA/SkillSpector` rules + `RustSec`/`OSV-Scanner` |
| `DIST-DEBT-01` | **Medium** | `rust-core/src/relay.rs` | Remote Laptop ↔ Pixel 10 bridge currently blocked on Tailscale authentication | **Open (Stage H)** | Replace Tailscale dependency with native Rust `n0-computer/iroh` encrypted QUIC P2P |
| `LIC-GUARD-01` | **Policy** | Global Acquisition | `Lightpanda` (`AGPL-3.0`), `SearXNG` (`AGPL-3.0`), `Piper` (`GPL-3.0`), `Restate` (`BSL-1.1`) cannot be statically linked or vendored | **Enforced** | Documented in `LICENSE-INVENTORY.md`; restricted to external isolated subprocesses or replaced (`Kokoro-82M`) |
