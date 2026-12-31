# AI Orchestra — Benchmark Evidence Ledger

> **Evidence Discipline:** Every claim below is strictly tagged as one of:
> - **`ORCHESTRA_MEASURED`** — directly measured on owner's hardware inside this project.
> - **`PUBLISHED_RESEARCH`** — peer-reviewed / arXiv paper benchmark under authors' conditions.
> - **`DEVELOPER_CLAIM`** — upstream README / project release claim (unverified by Orchestra).
> - **`COMMUNITY_BENCHMARK`** — third-party public benchmark.
>
> **Hardware Separation Rule:** Desktop RTX 5090 (32GB, 575W) results **never** represent RTX 5090 Laptop (24GB, ~150–175W) performance. Separate optimizations (e.g., NVFP4 + DFlash + LMCache) must be benchmarked independently before assuming combined gains.

## 1. Orchestra-Measured Baselines (`ORCHESTRA_MEASURED`)

| Target Hardware | Workload / Component | Measured Result | Conditions |
|---|---|---|---|
| **Google Pixel 10 (`Tensor G5`, Android DEV `DP21`)** | `Gemini Nano` (`nano-v4-full`, ML Kit GenAI `1.0.0`) | **`335–466 ms` TTFT**, **`405–1031 ms` total**, `32,768` ctx | Offline in-app verified, system AICore |
| **Google Pixel 10 (`Tensor G5`)** | `Qwen2.5 0.5B Q4` (`llama.cpp` `b13712` JNI, `6t` CPU) | **`621 ms` load**, **`272 ms` TTFT**, **`812 ms` total**, **`771.3 MiB` PSS** | Self-contained in-app JNI (`GGML_VK_VISIBLE_DEVICES=-1`) |
| **Google Pixel 10 (`Tensor G5`)** | `Qwen2.5 0.5B Q4` (`llama.cpp` `b13712` CLI, `6t` vs `8t`) | **`225.60 tok/s` PP**, **`65.94 tok/s` TG (`6t`)** vs **`52.87 tok/s` (`8t`)** | `6t` outperforms `8t` due to E-core stragglers |
| **Google Pixel 10 (`Tensor G5`)** | Orchestra Mobile APK (`v2.0.0-omega.9`) | **`191 ms` cold launch**, **`22.4 MB` APK** (`7/7` `.so` SHA-256 verified) | Release R8 build |
| **Intel `i5-1235U` (`15 GiB RAM`, CachyOS)** | `rust-core` full regression suite (`5296a8e`) | **`250/250` PASS**, `0` warnings, live `bwrap 0.13.1` + `g++` worktree E2E | `rustc 1.89.0`, `-j 1`, `9.6–10 GiB` RAM available |
| **Intel `i5-1235U` (`15 GiB RAM`, CachyOS)** | `singularity_e2e_acceptance.py` (`fb3c90a`) | **`732.4 ms`** non-mocked worktree E2E | Disposable Git repo, real compile/verify |
| **Intel `i5-1235U` (`15 GiB RAM`, CachyOS)** | `asg017/sqlite-vec` (`04d28bd217`, `v0.1.10-alpha.4`) | **`188,088` B** `vec0.so`; **`31.16 ms`** (`1,000 × 384-d` insert); **`0.988 ms`** top-5 KNN | Compiled locally via `gcc -O2 -shared`; in-memory Python `sqlite3` `load_extension` |
| **Intel `i5-1235U` (`15 GiB RAM`, CachyOS)** | `rust-core` Wave 0 (`shield exec --sandbox`) | **`251/251` PASS**, `0` warnings, `0` new deps | Live `bwrap 0.13.1` OS isolation in `shield_exec_sandbox_enforces_bwrap_os_isolation` |
| **Intel `i5-1235U` (`15 GiB RAM`, CachyOS)** | `rust-core` Release (`4bd3cce`, 5 native crates) | **`35,671,504` B (`34.02 MiB`)** stripped (`44,592,072` B unstripped); **`2.85 ms`** median startup | `cargo build --release --locked -j 1` (`820s`); includes `sqlite-vec`, `yara-x`+`wasmtime`, `cedar`, `tree-sitter`, `rmcp` |

## 2. External Published & Developer Evidence (Require Orchestra Reproduction on Target Hardware)

| Technology | Evidence Tier | Reported Metric | Conditions / Caveats |
|---|---|---|---|
| **`DFlash`** (`arXiv:2602.06036`) | `PUBLISHED_RESEARCH` (ICML 2026) | **`> 6x` lossless speedup** over autoregressive decoding; beats EAGLE-3 | Research GPUs; requires trained block-diffusion drafter matched to target model |
| **`DSpark`** (`arXiv:2607.05147`) | `PUBLISHED_RESEARCH` | **`60%–85%` speedup** under high-concurrency serving | Evaluated on DeepSeek-V4 serving stack; verify at laptop batch sizes (`1–8`) |
| **`MFlashKV`** (`arXiv:2612.09588`) | `PUBLISHED_RESEARCH` | Outpaces DRAM offloading on 3T-param sparse-attention workloads | Server HBM + RDMA/NVMe testbed; not directly transferable to consumer laptop |
| **`GEPA`** (`gepa-ai/gepa`) | `PUBLISHED_RESEARCH` (ICLR 2026 Oral) | Matches/beats GRPO RL prompt optimization with **drastically fewer rollouts** | Evaluated on multi-step agent/DSPy benchmarks with frozen weights |
| **`NVIDIA/hyperflare-inference`** | `DEVELOPER_CLAIM` | Eliminates Python serving overhead via Rust runtime + CUDA graphs | Targets SM103/SM120/SM121 (Blackwell); unverified on RTX 5090 Laptop |
| **`jesdga95/basalt`** | `DEVELOPER_CLAIM` | Runs large MoE models exceeding VRAM via hot/cold VRAM↔RAM expert spilling | Blackwell-only; unverified on RTX 5090 Laptop (`24GB GDDR7` + `64GB DDR5`) |
| **`moonshine-ai/moonshine`** | `PUBLISHED_RESEARCH` / `DEVELOPER_CLAIM` | **Up to `5x` lower latency** than Whisper Tiny on short utterances | Edge CPU/ONNX; needs Orchestra measurement on `i5-1235U` & Pixel 10 |
| **`lightpanda-io/browser`** | `DEVELOPER_CLAIM` | **~9x lower RAM & ~11x faster** than headless Chrome | Zig + V8 without layout/paint; **AGPL-3.0** restricts to external CDP subprocess |
| **`VectifyAI/PageIndex`** | `DEVELOPER_CLAIM` | High accuracy on FinanceBench without vector chunking | Long structured PDFs; costs LLM tree-walk tokens per query |
| **`hindsight`** (`vectorize-io`) | `DEVELOPER_CLAIM` | `< 100 ms` context retrieval across 4-tier agent memory | Needs Orchestra SQLite + `sqlite-vec` benchmark |

## 3. Mandatory Pre-Integration Benchmark Protocol
Before promoting any P0/P1 candidate into default production paths:
1. Measure **task completion accuracy per unit of wall-time, peak RSS/VRAM, and energy** on the actual target machine.
2. Benchmark **each optimization in isolation** (A/B against `5296a8e` baseline) before combining two optimizations.
3. Log exact hardware, driver version, commit SHA, quantization, context length, and concurrency into this ledger.
