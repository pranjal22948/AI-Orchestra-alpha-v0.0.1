# Local & Hybrid Inference Plan (Awaiting Model Download Approval)

Current host: `i5-1235U`, Intel Iris Xe (`0x8086:0x46a8`, `i915`), `15 GiB` RAM (`~7.3 GiB` available), `/tmp` tmpfs (`4.9 GiB` free), `ollama 0.34.2` running on `127.0.0.1:11434`.

## Verified Installed Model (Do NOT Load Unattended)
- `qwen3.5:latest` (`9.7B`, `Q4_K_M`, `6,594,474,711` bytes / `6.14 GiB`, ctx `262144`): exceeds the `4 GiB` available-RAM safety floor on this `15 GiB` host. Verified via read-only `orchestra-core ollama-models` only.

## Lightweight Candidate Models for Owner Approval
| Model | Download Size | Context Window | Est. Runtime RAM (`num_ctx=4096`) | Headroom on Host | Recommendation |
|---|---|---|---|---|---|
| `qwen2.5:0.5b` (`Q4_K_M`) | **~398 MB** | 32,768 | ~0.7–1.1 GiB | **~6.2 GiB free** | **Approve first** for live local inference, streaming, cancellation, token accounting, and cloud-supervised local tests |
| `llama3.2:1b` (`Q4_K_M`) | **~1.32 GB** | 131,072 | ~1.8–2.4 GiB | **~4.9 GiB free** | Optional second model for cross-family comparison |

## Safe Storage & Execution Plan (Once Approved)
- Store temporary Ollama blobs in an isolated RAM-backed path inside `/tmp` (do not touch the damaged Btrfs repo or download without explicit approval).
- Adapter guarantees already implemented in `rust-core/src/ollama.rs`:
  - Loopback-only (`127.0.0.1`, `localhost`, `[::1]`) via `reqwest::Url::parse`.
  - `.no_proxy()` and `redirect::Policy::none()`.
  - Shield-gated (`net.request`) with optional SHA-256 hash-chained audit logging.
  - Cooperative `AtomicBool` streaming cancellation and honest `verified: false` marking for unverified model outputs.
- Hybrid cloud-supervised mode remains strictly opt-in; paid providers and quota bypasses are never activated silently.

## Approval Command (Not Executed)
```bash
# Run only after explicit owner approval:
ollama pull qwen2.5:0.5b
```
