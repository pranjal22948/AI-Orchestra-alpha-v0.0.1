# Project Genesis Phase III — Verification Results

## Rust Core (`orchestra-core`)
- `cargo test --offline -- server::tests mission::tests vault::tests guardian::tests`: **8/8 PASS**
  - `mission::tests::dag_scheduler_executes_tasks_in_dependency_order`: **PASS** (`t1: 546` -> `t2: guardian_check` -> `t3: checkpoint`)
  - `server::tests::headless_service_end_to_end_jobs_cancel_auth_and_limits`: **PASS**
  - `vault::tests::vault_list_redacts_raw_nonces_gen_sec_01`: **PASS**
  - `guardian::tests::guardian_snapshot_is_read_only_and_structured`: **PASS**
- `cargo build --release --offline`: **PASS** (`22.86s`)

## Live Security Probes (`127.0.0.1:8787`)
- Fresh `X-Orchestra-Nonce` + `X-Orchestra-Timestamp`: **`HTTP 200`**
- Duplicate nonce: **`HTTP 409`** (`replay_detected_or_invalid_nonce`)
- Stale timestamp (`-600s` outside `±300s` skew window): **`HTTP 409`** (`stale_request_timestamp`)
- Server-side `POST /api/cancel`: **`HTTP 200`** (`{"cancelled_jobs":0,"cancelled_stream":false,"stopped":true}`)

## Physical Pixel 10 (`58051FDCR00A4Z`, `frankel`, Android 17 / API 37, Tensor G5)
- **APK:** `v2.0.0-genesis.3` R8-minified release test APK (`1.99 MB`, `SHA-256: db9f89f919f0d6a353eaecfd6c65daf8561dae6ddf6d3bed2e24e9d8fb3baf44`)
- **Cold Launch:** **`166 ms`** (down from `541 ms` debug -> `228 ms` g2 -> **`166 ms` g3**)
- **Total PSS:** **`89.6 MiB`** (`91,761 kB`, down from `133.8 MiB` debug -> `95.4 MiB` g2 -> **`89.6 MiB` g3**)
- **Device Governor Readout (live on Home):** `Pixel 10 (frankel) · Android 17 · Battery 46% · Thermal Nominal` (battery temp `28.3°C`)
- **Upgrade Persistence:** Local Chat **`History: 4`** and Android Keystore pairing token automatically survived upgrade from `v2.0.0-genesis.2` to `v2.0.0-genesis.3`.
- **Note on `gfxinfo`:** Short 8-frame cold-launch sample measured `P50 14 ms`; steady-state scrolling benchmark from `v2.0.0-genesis.2` (`507` frames) remains `P50 6 ms / P95 8 ms / P99 26 ms / 0.99% jank`.
- **Deferred (Offline / Approval-Gated):** Android NDK + `llama.cpp` Android on-device weights transfer (`NANO-RESEARCH.md`), Tailscale private-overlay wireless pairing (`WIRELESS-DESIGN.md`), `androidx.biometric`, and `androidx.glance`.
