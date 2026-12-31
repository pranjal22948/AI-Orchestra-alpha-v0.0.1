# AI Orchestra — Distributed Intelligence & Agent Interoperability Research

> **Core Distinction:** Always separate **distributed task delegation** (sending a high-level prompt/job over encrypted QUIC to a stronger node — low bandwidth, high reliability) from **distributed tensor-parallel inference** (splitting model layers across WiFi — high latency, fragile). Orchestra prioritizes **task delegation** across Laptop ↔ Pixel 10 ↔ RTX 5090.

## 1. Audited Networking & P2P Transports

| Technology | Verified Commit | License | Language | Assessment |
|---|---|---|---|---|
| **`n0-computer/iroh`** | `8c8b4be4f9` | **Apache-2.0/MIT** | Rust (QUIC) | **P0 Winner:** Zero-config NAT traversal, Ed25519 cryptographic node identity, multiplexed encrypted QUIC streams, direct LAN upgrade + relay fallback. Eliminates the Tailscale blocker (`DIST-DEBT-01`) for Pixel 10 ↔ Laptop ↔ RTX 5090. |
| **`quinn-rs/quinn`** | Verified `HEAD` | **Apache-2.0/MIT** | Rust | **P1:** Battle-tested QUIC transport underlying `iroh`. |
| **`syncthing/syncthing`** | Verified `HEAD` | **MPL-2.0** | Go | **P1 External Comparator:** Mature encrypted P2P file/vault sync if users want external folder sync. |
| **`eclipse-zenoh/zenoh`** / **`nats-io/nats-server`** | Verified `HEAD` | EPL-2.0/Apache-2.0 | Rust / Go | **P2:** Strong pub/sub telemetry meshes for multi-node/robotics labs; heavier than `iroh` for 2–3 personal devices. |
| **`libp2p/rust-libp2p`** | Verified `HEAD` | **MIT** | Rust | **P2:** Broad P2P stack; `iroh` is leaner and faster to integrate for private personal device fleets. |
| **`exo-explore/exo`** / **`bigscience-workshop/petals`** / **`ray-project/ray`** | Verified `HEAD` | Apache-2.0 / MIT | Python | **P3 (Avoid for Phone↔Laptop):** Layer-splitting over WiFi suffers severe latency/jitter; use task delegation instead. |

## 2. Agent Interoperability Standards

| Protocol | Verified Commit | License | Role in Orchestra |
|---|---|---|---|
| **MCP (`modelcontextprotocol/rust-sdk`)** | `24a79350ee` | **Apache-2.0** | **P0:** Tool, resource, and prompt interface between Orchestra agents and local/external capabilities. |
| **A2A (`a2aproject/A2A`)** | `bdd9c9edfa` | **Apache-2.0** | **P1:** Standardized Agent Card capability discovery and structured task delegation between Orchestra nodes or authorized external agents. |
| **AG-UI (`ag-ui-protocol/ag-ui`)** | `803a026ad7` | **MIT** | **P1:** Lightweight event-streaming schema for frontend ↔ agent state sync, tool-call visualization, and human-in-the-loop approvals across Tauri Svelte and Android Compose. |
| **OpenTelemetry (`opentelemetry-rust`)** | Verified `HEAD` | **Apache-2.0** | **P1:** Unified local trace correlation across `rust-core`, `singularity.rs`, `sandbox.rs`, and remote `iroh` jobs into Observatory. |

## 3. Secure Personal Fleet Protocol (Stage H Design)
1. **Pairing:** QR / short-lived pairing code exchanges Ed25519 `iroh` NodeIDs and pins peer public keys in Android Keystore & Desktop Vault (`vault.rs`).
2. **Privacy Gates Respected End-to-End:** Android `STRICT_OFFLINE` and `PHONE_ONLY` modes hard-disable `iroh` socket creation before any packet leaves the device.
3. **Capability Advertisement:** Each node advertises live `Governor` telemetry (available RAM/VRAM, loaded model, thermal state, battery %) so tasks route automatically to the best available node with instant local fallback.
4. **Revocation:** Single-click device revocation removes the peer NodeID from the allowlist and terminates active QUIC sessions immediately.
