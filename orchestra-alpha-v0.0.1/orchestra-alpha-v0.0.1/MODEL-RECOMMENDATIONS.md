# AI Orchestra Alpha v0.0.1 | Hardware and benchmark-aware model advisor

The advisor is **read-only**. It does not change `config/models.example.json`, launch an engine, download weights, or modify settings. It provides an optional curated catalog of abliterated variants, including the existing four model families and smaller alternatives. Publisher model cards were checked on 2026-12-16; claims, licenses and compatibility are not independently verified. Models are recommended for general coding, review and reasoning tasks, not ranked by reduced refusals. Keep external access controls and human approval of sensitive actions.

## Quick start

From the project root (use `python` instead of `python3` on native Windows):

```sh
python3 model_recommend.py
python3 model_recommend.py --scenario legion-32
python3 model_recommend.py --scenario cpu-16
python3 model_recommend.py --headless
python3 model_recommend.py --directory /path/to/existing/model/drive
python3 model_recommend.py --machine-benchmark machine-benchmark.json
```

For Windows, for example `python model_recommend.py --directory D:\AI-Orchestra` (directory must exist). The WSL storage guard remains conservative: even with a project on D:, unknown VHD backing or low host free space can prevent a new-download suggestion. Do not bypass storage protection. Scenario results are synthetic, not measured. `cpu-16` assumes 12 GiB available RAM, and `legion-32` assumes 24 GiB available RAM, 14 GiB free VRAM, 100 GiB free storage, native Linux. Live measurements may differ. Run the advisor when engines are unloaded to obtain the idle fit budget.

The native desktop has a new **Suggest local models (read-only)** button (requires recompilation); output goes to its job log. The existing Python browser monitor (`python3 monitor.py`, loopback port 8765) shows a read-only shortlist from its latest hardware sample. Use the CLI for detailed source links, scenario and benchmark options. The Rust-only monitor is unchanged.

## How candidates are selected

- Read available RAM, available dedicated NVIDIA VRAM, OS/WSL, and conservative physical free storage. On WSL, cap RAM availability by Windows host availability; if host RAM is unknown, do not suggest a fit. Do not count integrated GPU shared RAM twice. AMD/Intel accelerated fit is not inferred by this release.
- Protect at least the existing configured RAM reserve (8 GiB in shipped settings) or adaptive reserve, whichever is larger. Hold back 3 GiB of reported free VRAM and an additional 2 or 4 GiB of host RAM for runtime/context estimates. These are engineering allowances, not exact KV/cache calculations. Use one 4,096-token text context and one slot for the first trial.
- Check disk space for model file plus a 10 GiB reserve (native Windows also checks the system drive); this does not approve a download. File sizes are decimal GB; convert to MiB before comparing memory.
- Prefer RANA 9B Q4_K_M for suitable GPUs; Q6_K is a higher-precision alternative, not automatically superior. For CPU-only candidates, prefer a small 4B or 1.7B trial. Larger models requiring partial offload are separately labeled experimental, never automatically selected as a first trial by the heuristic. Basalt candidates require detected Blackwell RTX 50-series and native Linux in this policy. Actual architecture support, offload and thermal stability must be checked.
- All results remain `local_fit_verified: false`. A file may be memory mapped, partially offloaded, or need extra buffers; weight budgets are not actual resident memory. No vision or speculative draft weights are included in the estimate. No inferred tokens/sec, quality scores or concurrent-agent promises.

## Catalog highlights and target hardware

| Candidate | Quant / file | Published size (GB) | Initial use |
|---|---|---:|---|
| Qwen3-1.7B | Q4_K_M | 1.11 | CPU smoke test |
| Huihui Qwen3-4B v2 | Q4_K_M | 2.6 | CPU lightweight tasks if RAM permits |
| Qwen3.5-9B RANA | Q4_K_M / Q6_K | 5.63 / 7.36 | First RTX 5080 trial / higher precision alternative |
| Qwen3-14B | Q4_K_M | 9.0 | Larger GPU trial |
| Qwen3.8-27B | Q4_K_M | 16.5 | Experimental GPU+RAM offload |
| Qwen3.5-27B | Q4_K_M | 16.6 | Alternative offload trial |
| Qwen3.5-35B-A3B | Q4_K_M | 21.3 | Experimental MoE offload |
| Inkling-2-Mini (Nu0p) | Q4_K_M | 17.5 | Experimental offload; compatible build needed |
| Qwen4-35B-A3B (Basalt) | NVFP4 mixed pack | 34.4 | Blocked under example 32 GB/16 GB budgets |
| Qwen4-35B-A3B (GGUF) | Q4_K_M | 36.008 | Blocked under example 32 GB/16 GB budgets |

The Qwen4 variants have large additional embedding weights; the advertised active parameter count is not the memory footprint. The Basalt publisher specifies version 0.7.0 or later and Blackwell sm_120; verify the exact binary and pack before use. On 32 GB RAM and 16 GB VRAM, start with the 9B model and validate larger models independently. Consider 64 GB RAM for more offload headroom rather than assuming a 34 GB pack fits. On the current 16 GB CPU-only laptop, the previously reported 2.6 GiB system-drive free space is a reason to defer any new download. Once disk and RAM checks pass, a small 1.7B–4B model is the initial real-inference candidate. Mock tests require no model at all.

## Publisher benchmark evidence (not a local leaderboard)

The RANA BF16 model card reports a HumanEval change of -0.9 percentage points and MMLU-Pro change of -1.2 points versus the base. The GGUF publisher reports KL divergence from BF16 of 0.0184 for Q4_K_M and 0.0058 for Q6_K; this is a distribution-fidelity measurement, not a downstream quality or speed score. The Qwen4 BF16 card reports 91.3% MMLU, 86.8% MMLU-Pro and 95.3% GSM8K on its specific evaluation samples; those numbers were not measured on the Basalt pack. These protocols are different and are deliberately not used to rank across candidates. The catalog links to the precise variants and relevant evaluation sources.

## Benchmark-aware ranking

The hardware report and optional local measurements are separate. Existing `machine_bench.py` machine reports can be displayed using `--machine-benchmark`, but SHA-256 and cached-copy rates are not inference benchmarks. Existing `tournament.py` results are useful for benign smoke accuracy; they do not by themselves identify the exact artifact, hardware, GPU temperature or TTFT. The new advisor deliberately does not treat these bare results, publisher results, or mock results as local evidence.

To compare actual models, after approving the workload and obtaining compatible local artifacts:

```sh
python3 model_recommend.py --benchmark-template > local-model-benchmarks.json
# Collect real benchmark data and fill the rows as described below.
python3 model_recommend.py --benchmark local-model-benchmarks.json
```

Run each model sequentially, using the existing guarded engine supervisor and verified backend flags. Do not benchmark oversized candidates or run multiple engines concurrently. Use the same 4,096-token context, one slot, text-only, no optional drafts, same power mode and benign four tasks in `tournament.py` (temperature 0, max output 512), three repetitions (12 completed requests). Record wall-clock duration, completion token counts from the engine, first-content token latency (streaming measurement), peak GPU temperature and minimum available RAM/VRAM. `median_tokens_s` is median end-to-end completion tokens / wall time, not isolated decode speed. If usage or first-content timing is unavailable, leave the row out rather than estimating. Stop on safety guard, missing required telemetry, or resource breach. Use logs from actual requests, not mock responses or invented data.

The operator fills each row in the template with `id` (catalog ID), `engine`, `quant`, `fit_mode` (the idle candidate classification), `engine_version`, `artifact_sha256` (64 hex digits from verified local artifact), `trials` (at least 12), `accuracy` (0–1, proportion correct), `median_tokens_s`, `median_ttft_s`, `min_available_ram_mib`, `guard_passed` (true only if actual guards passed), and for GPU/offload, `peak_gpu_c` and `min_free_vram_mib`. Keep exact file identity and benchmark logs. Set `operator_attested` true only after checking all provenance and metrics; this is self-reported evidence, not independent certification. The import rejects mismatched hardware descriptors, context, slot count, mock mode, missing fields, low accuracy (<75%), RAM reserve violations, accelerated trials at >=80 C or with <1 GiB free VRAM, and candidates blocked by current fit policy. It then sorts accepted comparable results by accuracy, end-to-end throughput, and TTFT. It never authorizes launch or download; a measured suggestion may refer to an already-existing model even if new-download storage is blocked.

The evidence schema is manually populated from actual measurement logs in this alpha. There is no new automated real-model benchmark runner or automatic deployment. The supplied test fixtures exercise ranking and rejection paths, not actual model inference. Hardware identity is a descriptor (OS, CPU model, RAM, GPU and headless state), not a cryptographic machine identity. Validate model checksums, licenses, and backend compatibility before use.

## Validation

See `MODEL-ADVICE-TESTS.md`. No model weights were downloaded; no NVIDIA tools installed; no physical GPU runs, local NVML execution or native Windows/Rust desktop compilation were performed for this addition.
