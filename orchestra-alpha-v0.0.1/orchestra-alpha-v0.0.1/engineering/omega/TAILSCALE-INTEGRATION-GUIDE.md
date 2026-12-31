# AI Orchestra V7 — Tailscale Private Mesh Integration Guide

## 1. Current Status

- **Preparation Status:** Documented and loopback-safe (`127.0.0.1` default binding; zero public ports exposed).
- **Live Connectivity Status:** **NOT CONFIGURED / DEFERRED** — Tailscale authentication on the primary laptop and remote RTX 5050 host is currently unavailable by owner constraint.

## 2. Security Principles

1. **Loopback by Default:** `orchestra-core` and Ollama remain bound to `127.0.0.1` until the owner explicitly enables a Tailscale interface binding.
2. **No Public Port Forwarding:** Never expose Ollama (`11434`) or Orchestra APIs to `0.0.0.0` on untrusted networks.
3. **Defense in Depth:** Even over an encrypted WireGuard Tailscale tailnet, every remote device must complete Orchestra's `sha256-challenge-response-v1` pairing handshake (`omega cloud-invite` + `omega cloud-complete-pair`) and maintain an unrevoked active session.
4. **Instant Kill Switch:** `omega cloud-revoke <device_id>` immediately terminates all active sessions (`SESSION_TERMINATED_BY_REVOCATION`) regardless of Tailscale peer reachability.

## 3. Activation Steps (When Owner Restores Tailscale)

1. Run `tailscale up` on both the primary laptop and the RTX 5050 host.
2. Verify private tailnet IP (`100.x.y.z`) with `tailscale status`.
3. Run `./scripts/rtx5050_preflight.sh` on the RTX 5050 host.
4. Pair the node using `orchestra-core omega cloud-invite rtx5050-node "RTX 5050 Host"` and complete the challenge-response proof.
5. Configure the Tailscale ACL to permit only TCP `11434` (Ollama) and Orchestra's authenticated control port between the owner's tagged devices.
