# AI Orchestra V7 — Basalt Blackwell Compatibility & Admission Matrix

## 1. Profile Separation

Orchestra strictly separates Blackwell GPU tiers inside `rust-core/src/basalt.rs`:

| Profile | Target Hardware | Default Concurrency | VRAM Safety Floor | Fallback Policy | Hardware Verification |
| :--- | :--- | :---: | :---: | :--- | :--- |
| `rtx5050_blackwell` | NVIDIA RTX 5050 (Blackwell) | **1** | Probed VRAM required (`> 0`), 1,024 MiB headroom | Automatic `ollama_or_llamacpp_fallback` | **UNVERIFIED (0%)** — separate host not yet connected |
| `rtx5090_blackwell` | NVIDIA RTX 5090 (Blackwell, 32 GiB) | **4** (dynamic) | Probed VRAM required (`> 0`), 2,048 MiB headroom | Automatic `ollama_or_llamacpp_fallback` | **UNVERIFIED (0%)** — future workstation not yet acquired |
| `cpu_only_laptop` | Intel Core i5-1235U (15 GiB RAM) | **1** | 4,096 MiB host RAM safety floor | Ollama CPU (`qwen2.5-coder:3b`) | **VERIFIED** |

## 2. Admission Rules Enforced in Code (`evaluate_blackwell_admission`)

1. **No Unprobed Assumptions:** If `probed_vram_mib == 0`, Basalt admission is refused (`basalt_admitted: false`, `selected_backend: "ollama_or_llamacpp_fallback"`).
2. **Checked Arithmetic:** All VRAM summation (`model_mib.checked_add(kv_cache_mib).checked_add(headroom)`) uses checked integer arithmetic (with `overflow-checks = true` active in `--release`).
3. **Conservative RTX 5050 Defaults:** When `gpu_name` matches `5050`, concurrency is locked to `1` and headroom is `1024 MiB`.
4. **Honest Reporting:** Basalt CUDA kernels are NOT claimed as physically verified until executed on actual RTX 5050 / RTX 5090 hardware.
