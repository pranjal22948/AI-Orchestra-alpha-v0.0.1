# Federation & Distributed Intelligence Comparison — InfiniBot OS vs AI Orchestra

- **Primary Sources Inspected:** `infinibot-os/src/federation/pairing-code.ts` (lines 1–127), `src/federation/compute-router.ts` (lines 1–666), `src/federation/compute-manifest.ts`, `src/federation/failover-manager.ts`, `src/federation/crdt.ts`, `src/federation/memory-sync.ts`, `robovoice-os/electron/src/main/rvl1.ts` (lines 1–95) (`Apache-2.0`).

## 1. Comparative Matrix

| Capability | InfiniBot OS (`src/federation/`) | AI Orchestra V18.2 (`iroh` + `Loro`) | Verdict |
| :--- | :--- | :--- | :--- |
| **Transport & NAT Traversal** | HTTP/WS hub-and-spoke + LAN mDNS + Tailscale assumption | Native Rust **`iroh`** QUIC P2P with cryptographic Ed25519 node identities | **KEEP_ORCHESTRA** — superior cryptographic P2P transport without central hub |
| **CRDT State Sync** | Custom JS `src/federation/crdt.ts` + `memory-sync.ts` | Native Rust **`Loro`** CRDT backed by SQLite WAL | **KEEP_ORCHESTRA** — battle-tested Rust CRDT |
| **Human-Friendly Pairing Codes** | `pairing-code.ts` (**VERIFIED PASS**): 40-bit Crockford base32 (`K7QF-29XM`), single-use, 10-min TTL, per-IP (5/min) + global (30/min) brute-force lockout | Cryptographic pairing keys | **PORT_TO_RUST** — wrap Orchestra's `iroh` invite tickets behind `PairingCodeStore` UX + rate limiter |
| **Offline Stage-Scoped Device Tokens** | RoboVoice `rvl1.ts` (**VERIFIED PASS**): HKDF-SHA256 + HMAC-SHA256 + `timingSafeEqual`, max 600s TTL, device + stage scoping | Vault + Shield session tokens | **PORT_TO_RUST** — ideal for short-lived delegated worker/stage capability tokens |
| **GPU / Compute Routing** | `compute-router.ts` (note: line 3 marks it *"Reserved for future automatic gateway spawn/tool routing"*; core uses `router.ts`) | Governor capability detection + Basalt/CUDA/Pixel 10 profiles | **KEEP_ORCHESTRA** — adapt `compute-manifest.ts` load-score schema only |

## 2. Recommendation

Preserve Orchestra's native Rust `iroh` + `Loro` + `STRICT_OFFLINE` federation core. Port `pairing-code.ts` (127 lines) and `rvl1.ts` (95 lines) to Rust for human-friendly, brute-force-resistant device pairing and stage-scoped offline verification.
