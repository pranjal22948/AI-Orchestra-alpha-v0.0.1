# Secure Wireless Connectivity Design (Track 4)

- **Host Check:** `/usr/bin/tailscale` is installed on CachyOS; `wg`/`wg-quick` not installed.
- **Active Development Transport:** USB `adb reverse tcp:8787 tcp:8787` bound strictly to `127.0.0.1:8787`.
- **Proposed Wireless Architecture (Disabled Until Explicitly Authorized):**
  1. Private Tailscale tailnet (`100.x.y.z` WireGuard-encrypted overlay) — **zero public internet ports**.
  2. Bind `orchestra-core serve` strictly to the private Tailscale interface IP (never `0.0.0.0` without explicit strong token + ACL).
  3. Require `>= 16`-byte Bearer token encrypted in **Android Keystore (`AES/GCM/NoPadding`)**, per-request `X-Orchestra-Nonce`, and freshness-bound **`X-Orchestra-Timestamp`** (`±300s` skew window; `409 Conflict` on replay or stale timestamp).
  4. Never expose raw Ollama (`11434`/`11435`), filesystem, or shell endpoints over the network.
