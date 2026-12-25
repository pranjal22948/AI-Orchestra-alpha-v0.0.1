# Project Genesis Phase II — Verification & Benchmark Results

## Rust Core (`orchestra-core`)
- `cargo test --offline -- server::tests vault::tests mission::tests guardian::tests`: **7/7 PASS**
  - Replay protection: `X-Orchestra-Nonce` first request `200 OK`, duplicate nonce **`409 Conflict`** (`replay_detected_or_invalid_nonce`) — verified in both unit test and live `curl` check.
  - `vault::tests::vault_list_redacts_raw_nonces_gen_sec_01`: PASS
  - `mission::tests::mission_lifecycle_transitions_and_checkpoint_recovery`: PASS
  - `guardian::tests::guardian_snapshot_is_read_only_and_structured`: PASS
- `cargo build --release --offline`: **PASS** (`21.08s`)

## Native Android — Debug vs R8 Release Comparison (Physical Pixel 10 `frankel`, Android 17 / API 37)

| Metric | Debug APK (`v2.0.0-genesis.1`) | R8 Release APK (`v2.0.0-genesis.2`) | Change |
|---|---|---|---|
| **APK Size** | `51.95 MB` | **`1.99 MB`** | **`26.1×` smaller (`-96.2%`)** |
| **Cold Launch** | `541 ms` | **`228 ms`** (`137 ms` via Share Intent) | **`2.37×` faster** |
| **Steady-State PSS** | `133.8 MiB` (`136,995 kB`) | **`95.4 MiB` (`97,702 kB`)** | **`-28.7%` RAM** |
| **`P50` Frame Time** | `6 ms` | **`6 ms`** | Consistent |
| **`P95` Frame Time** | `26 ms` | **`8 ms`** | **`3.25×` smoother** |
| **`P99` Frame Time** | `109 ms` | **`26 ms`** | **`4.19×` smoother** |
| **Janky Frames** | `18 / 287 (6.27%)` | **`5 / 507 (0.99%)`** | **`6.3×` fewer janks** |

## Live End-to-End Proofs on Physical Pixel 10
- **Live NDJSON Streaming (`qwen2.5:0.5b` via laptop loopback bridge `127.0.0.1:8787`):**
  - Prompt: `"Name the capital of France in one word."` (delivered via real Android `ACTION_SEND` Share Intent!)
  - Response rendered live on Pixel 10: **`Paris.`** · `laptop_ollama_stream:qwen2.5:0.5b · 152ms · 3 tok` · `completed · unverified (local-llm-stream)`
- **Live Replay Protection:** `first_nonce=200` -> `replayed_nonce=409`
- **Native Integrations:** `OrchestraTileService` (Quick Settings tile), `OrchestraNotifications` (`orchestra_missions` + `orchestra_alerts` channels with `VISIBILITY_PRIVATE`), `ACTION_SEND` Share Intent, `enableOnBackInvokedCallback="true"`, `SecureRandom` `X-Orchestra-Nonce` per request.
- **Note:** `androidx.biometric` and `androidx.glance` remain deferred (absent offline; zero unapproved downloads). No additional model weights transferred to Pixel 10.
