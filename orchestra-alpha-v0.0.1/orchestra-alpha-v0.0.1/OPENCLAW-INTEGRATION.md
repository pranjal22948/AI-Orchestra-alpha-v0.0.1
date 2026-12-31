<!-- SPDX-License-Identifier: Apache-2.0 -->

# OpenClaw Integration (Optional)

Module: `rust-core/src/openclaw.rs` (zero extra crate dependencies).

## Independently Verified Upstream Facts
- **Repository:** `openclaw/openclaw` (GitHub)
- **License:** MIT
- **Default Gateway:** Loopback `127.0.0.1:18789` (WebSocket v4 with `connect.challenge` nonce handshake + operator credentials; optional OpenAI-compatible HTTP `POST /v1/chat/completions` when explicitly enabled).
- **Security model:** Single trusted operator — **not** multi-tenant adversarial isolation. External skills are untrusted until reviewed.

## Orchestra Safety Boundaries
- **Disabled by default** (`--enable-openclaw` required to opt in).
- **Loopback-only** (`http://127.0.0.1`, `localhost`, `[::1]`); non-loopback endpoints are refused to prevent unauthenticated exposure.
- **Token-gated:** Requires `OPENCLAW_GATEWAY_TOKEN` from the environment (never logged or echoed).
- **Shield-gated:** Evaluates `net.request` and logs hash-chained audit records when `--policy`/`--audit` are provided.
- **Untrusted skills:** `skills_trusted_by_default: false`.

## Current Status
- Implemented and unit-tested (passed 3-OS CI run `51557200370`).
- **Not yet live-verified:** OpenClaw is not installed on the owner's laptop or disposable remote test host. Live validation must occur in an authorized disposable remote environment with no access to personal files or browser sessions.