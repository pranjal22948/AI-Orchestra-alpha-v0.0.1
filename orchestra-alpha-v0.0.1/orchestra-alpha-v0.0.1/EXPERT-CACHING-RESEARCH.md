<!-- SPDX-License-Identifier: Apache-2.0 -->

# Expert Caching Research — Orchestra 2.1 (AIE)

## Core Principle from Primary Source (`BFinn/5080-llm-configs`)
For sparse MoE inference split across 16 GB VRAM and host DDR5 RAM, **decode throughput is dominated by bytes moved per token divided by effective memory bandwidth** — not GPU FLOPs.
- Primary-source desktop RTX 5080 measurement (`BFinn/5080-llm-configs`, **desktop** card + 64 GB DDR5 running at 3600 MT/s, 33.6 GB/s STREAM triad — **not** a Laptop RTX 5080):
  - **Qwen3.8-Flash-Next (177B MoE, GSQ-RCO Q2_0, 66.4 GB)** with LRU expert cache at 131K ctx: `1,101 tok/s` prefill / `50–54 tok/s` decode (30K prompt depth), dropping to `825 tok/s` prefill / `19.7 tok/s` decode at 119K depth.
  - **Qwen3.8-27B (dense, UD-IQ3_S, 12 GB)** at 98K ctx: `1,756 tok/s` prefill / `95–96 tok/s` decode with speculative decoding (`+127%` vs `42 tok/s` without). **Speculation hurt the MoE**, because extra draft tokens trigger additional uncached expert reads over PCIe/RAM.

## Policies Implemented in `rust-core/src/aie.rs`
1. **`Static`** — pin expert indices `0..cache_slots`. Simple baseline; fails badly when hot experts live outside the pinned range.
2. **`Lru`** — evict least-recently-used expert. Adapts naturally to topic/domain shifts.
3. **`Lfu`** — evict least-frequently-used expert with recency tie-break. Resists one-off outlier bursts.
4. **`FrequencyPinned` (Oracle ceiling)** — offline top-`k` frequency placement over the full trace. **Upper-bound reference only** (requires future knowledge).
5. **`PredictivePrefetch` (1-step Markov)** — predicts most frequent follower expert and prefetches into the LRU backing cache. Tracks both `prefetches` and `prefetch_hits` so wasted PCIe bandwidth is honestly visible.

## Safety & Correctness Guarantee
Every policy preserves exact model routing decisions: `hits + misses == total_accesses` (`routing_preserved: true`). No required expert is ever skipped or approximated.
