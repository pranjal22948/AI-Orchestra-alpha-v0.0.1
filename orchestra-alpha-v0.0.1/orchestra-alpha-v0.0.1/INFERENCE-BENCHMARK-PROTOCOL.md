<!-- SPDX-License-Identifier: Apache-2.0 -->

# Inference Benchmark Protocol — Orchestra 2.1 (AIE)

## Matched Comparison Rules
1. Identical model revision, SHA-256 digest, quantization, tokenizer, prompt set, context depth, sampling parameters, and backend commit across all compared targets.
2. Never compare desktop RTX 5080 numbers as if they were RTX 5080 Laptop numbers (different TDP, cooling, PCIe link, and RAM bandwidth).
3. Never claim superiority when quantization, context length, or output quality differs.
4. Keep negative results and failed configurations verbatim.

## Target Model Classes
- 8B dense (baseline VRAM-resident)
- 14B dense (VRAM-resident with long context)
- 27–32B dense (quantized VRAM-fit vs spill)
- 30–40B MoE (selective expert cache)
- 70B dense (memory-bandwidth ceiling test)
- 80B-class MoE (heterogeneous expert offload vs unified memory)

## Mandatory Metrics (Machine-Readable JSON)
- `prompt_eval_tok_s` (prefill speed)
- `decode_tok_s` (generation speed)
- `ttft_ms` (time to first token)
- `total_latency_ms`
- `peak_vram_mib`, `peak_ram_mib`
- `pcie_bytes_transferred`, `expert_cache_hit_rate`, `prefetch_hit_rate`
- `cpu_util_pct`, `gpu_util_pct`, `temp_c`, `power_watts` (where measurable)
- `correctness_verified` (independent check, never model self-report)
- `measured`: `true` only for real hardware runs; `false` for simulated plans.

## Safety Guard (Learned from `BFinn/5080-llm-configs`)
- Never launch two multi-GB loaders concurrently.
- Pass secrets via `--api-key-file` (mode `600`), never `--api-key` CLI flags.
- Enforce cgroup/memory caps before running any large model workload.
