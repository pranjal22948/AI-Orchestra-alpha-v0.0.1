#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Substantive Multi-Domain Benchmark Dataset (Sections 47-48).

96 curated, non-synthetic software engineering, systems, security, GPU/KV-cache,
structured JSON, and long-context retrieval tasks partitioned into three strictly
disjoint SHA-256-fingerprinted splits: dev (32), validation (32), held_out (32).
Zero trivial arithmetic padding; every task has an objective deterministic verifier.
"""

from __future__ import annotations

import hashlib
import json
import re
from typing import Any, Dict, List

SPLITS = ("dev", "validation", "held_out")


def _make_long_context_log(seed_idx: int, target_key: str, target_val: str, conflict_note: str) -> str:
    """Build a realistic ~2,200-char operational telemetry log with an embedded fact."""
    lines = [f"[LOG-STREAM-{seed_idx:02d}] AI Orchestra Hybrid Runtime Diagnostic Dump"]
    for i in range(1, 36):
        if i == 11 + (seed_idx % 9):
            lines.append(
                f"2026-12-17T04:{i:02d}:12Z WARN scheduler node=worker-{i % 4} "
                f"{target_key}={target_val} note=\"{conflict_note}\""
            )
        else:
            lines.append(
                f"2026-12-17T04:{i:02d}:00Z INFO telemetry node=worker-{i % 4} "
                f"ram_avail_mib={11200 + (i * 37) % 900} vram_free_mib={12800 - (i * 29) % 700} "
                f"gpu_temp_c={58 + (i % 14)} active_slots={(i % 4) + 1} status=healthy"
            )
    return "\n".join(lines)


def build_substantive_dataset() -> List[Dict[str, Any]]:
    """Return all 96 tasks (32 dev, 32 validation, 32 held_out) across 8 domains."""
    tasks: List[Dict[str, Any]] = []

    # 1. Rust Ownership & Memory Safety (12 tasks)
    rust_specs = [
        ("rust_01", "dev", "moderate", "Why does holding a `std::sync::MutexGuard` across a blocking `.recv()` on a channel fed by another thread that locks the same mutex cause a deadlock? Name the exact concurrency hazard.", ["deadlock", "mutex"]),
        ("rust_02", "dev", "complex", "In Rust, why is `Rc<RefCell<T>>` rejected when moved into `std::thread::spawn`? Name the missing marker trait.", ["send"]),
        ("rust_03", "dev", "moderate", "In `rust-core`, computing `kv_bytes = layers * ctx * slots * bytes_per_elem` with `u64` can silently wrap in release builds. Which Rust method prevents silent overflow?", ["checked_mul"]),
        ("rust_04", "dev", "complex", "Why does returning a `&str` referencing a local `String` inside a function fail borrow checking? State the lifetime issue concisely.", ["dangling", "lifetime"]),
        ("rust_05", "validation", "moderate", "If a thread panics while holding a `std::sync::Mutex`, what error state does the mutex enter for subsequent `.lock()` calls?", ["poison"]),
        ("rust_06", "validation", "complex", "In Rust atomics, why is `Ordering::Relaxed` insufficient to publish a newly initialized heap struct pointer to another thread?", ["acquire", "release"]),
        ("rust_07", "validation", "moderate", "Why is `transmute` between `u32` and `f32` discouraged when `f32::from_bits` exists?", ["from_bits", "unsafe"]),
        ("rust_08", "validation", "complex", "When implementing `Drop` for a wrapper holding a child process handle, why must errors in `kill()` be handled without panicking during unwinding?", ["double panic", "abort"]),
        ("rust_09", "held_out", "moderate", "What is the key difference between `saturating_sub` and `checked_sub` when computing `usable_ram = available - reserve`?", ["saturating", "none"]),
        ("rust_10", "held_out", "complex", "Why can `Arc<T>` share `T` across threads only when `T: Send + Sync` rather than just `T: Send`?", ["sync", "shared"]),
        ("rust_11", "held_out", "moderate", "Why does `std::fs::write` risk partial files on sudden power loss compared to write-temp + sync_all + rename?", ["atomic", "rename"]),
        ("rust_12", "held_out", "high_risk", "Why must `OnceLock` initialization not recursively acquire the same `OnceLock` on the same thread?", ["deadlock", "reentrant"]),
    ]
    for tid, split, diff, prompt, kws in rust_specs:
        tasks.append({"id": tid, "split": split, "domain": "rust_safety", "difficulty": diff, "prompt": prompt, "verifier_type": "all_keywords", "expected": kws, "requires_llm": True})

    # 2. Systems Concurrency & Scheduling (12 tasks)
    conc_specs = [
        ("conc_01", "dev", "moderate", "A wave monitor thread sleeps 150ms via `thread::sleep` before checking a stop flag, adding 150ms latency per wave. Which synchronization primitive allows immediate wakeup on completion?", ["condvar"]),
        ("conc_02", "dev", "complex", "Explain why hysteresis (separate throttle-down and scale-up thresholds plus cooldown) prevents concurrency oscillation under noisy GPU temperature telemetry.", ["oscillat", "cooldown"]),
        ("conc_03", "dev", "moderate", "Why does closing a client TCP socket NOT guarantee that an upstream `llama-server` immediately stops token generation?", ["server", "generation"]),
        ("conc_04", "dev", "high_risk", "In a DAG scheduler, if task A produces a truncated response (`finish_reason=length`), why must downstream dependent task B NOT be admitted?", ["partial", "dependen"]),
        ("conc_05", "validation", "moderate", "Why must a rate limiter prune expired timestamps from a `VecDeque` rather than growing unboundedly?", ["memory", "bound"]),
        ("conc_06", "validation", "complex", "What is priority inversion in a multi-agent scheduler and how does bounded aging prevent starvation?", ["starvation", "aging"]),
        ("conc_07", "validation", "moderate", "Why should SQLite WAL mode with `busy_timeout` be enabled when multiple processes read/write checkpoints?", ["wal", "lock"]),
        ("conc_08", "validation", "high_risk", "If telemetry age is unknown (`None`), should a fail-closed admission controller treat age as 0 seconds or stale?", ["stale", "fail-closed"]),
        ("conc_09", "held_out", "moderate", "Why is a single shared loaded model serving 4 concurrent specialist prompts via continuous batching more VRAM-efficient than 4 separate model instances?", ["shared", "vram"]),
        ("conc_10", "held_out", "complex", "Why does reducing HTTP request concurrency NOT automatically free preallocated KV-cache VRAM in `llama-server`?", ["preallocat", "kv"]),
        ("conc_11", "held_out", "moderate", "Why should a supervisor use a PID lockfile with stale-PID verification before starting a recovery cycle?", ["duplicate", "stale"]),
        ("conc_12", "held_out", "high_risk", "When an emergency thermal event triggers (`gpu_temp >= 90C`), why must active requests be cancelled while preserving already-completed checkpoints?", ["checkpoint", "cancel"]),
    ]
    for tid, split, diff, prompt, kws in conc_specs:
        tasks.append({"id": tid, "split": split, "domain": "concurrency", "difficulty": diff, "prompt": prompt, "verifier_type": "all_keywords", "expected": kws, "requires_llm": True})

    # 3. Security & Isolation Auditing (12 tasks)
    sec_specs = [
        ("sec_01", "dev", "high_risk", "Why are Python flags `-I -S` with `env={}` NOT an OS-level security sandbox for untrusted model-generated code?", ["filesystem", "network"]),
        ("sec_02", "dev", "high_risk", "Why must a headless HTTP service refuse to bind `0.0.0.0` when no authentication token is configured?", ["loopback", "auth"]),
        ("sec_03", "dev", "moderate", "Why should Bearer token comparison use constant-time byte XOR accumulation rather than `==`?", ["timing"]),
        ("sec_04", "dev", "high_risk", "What vulnerability occurs when extracting a ZIP archive without validating that member paths stay inside the target directory?", ["zip", "traversal"]),
        ("sec_05", "validation", "high_risk", "Why must synthetic benchmark records (`evidence_class=synthetic`) be rejected by the physical optimizer?", ["synthetic", "physical"]),
        ("sec_06", "validation", "moderate", "What happens if an HTTP server trusts an unbounded `Content-Length: 99999999999` header before allocating a buffer?", ["oom", "dos"]),
        ("sec_07", "validation", "high_risk", "Why must retrieved untrusted document chunks be separated from trusted system instructions in context assembly?", ["injection", "trust"]),
        ("sec_08", "validation", "moderate", "Why should `ORCHESTRA_TELEMETRY_TRACE` require BOTH `--allow-synthetic-telemetry` AND `ORCHESTRA_TEST_MODE=1`?", ["production", "synthetic"]),
        ("sec_09", "held_out", "high_risk", "Why should an automated code evaluator return `BLOCKED` rather than silently falling back to `subprocess.run` when Bubblewrap is missing?", ["fail-closed", "blocked"]),
        ("sec_10", "held_out", "moderate", "Why does pinning `Cargo.lock` with `--locked` improve supply-chain security in CI?", ["reproduc", "lock"]),
        ("sec_11", "held_out", "high_risk", "Why must SSRF defenses verify resolved IP addresses rather than only checking the URL hostname string?", ["dns", "loopback"]),
        ("sec_12", "held_out", "moderate", "Why must secret scanning run in CI before release packaging?", ["credential", "leak"]),
    ]
    for tid, split, diff, prompt, kws in sec_specs:
        tasks.append({"id": tid, "split": split, "domain": "security", "difficulty": diff, "prompt": prompt, "verifier_type": "all_keywords", "expected": kws, "requires_llm": True})

    # 4. GPU & Hybrid VRAM/RAM Engineering (12 tasks — exact numeric answers)
    gpu_specs = [
        ("gpu_01", "dev", "moderate", "A target RTX 5080 profile has 16384 MiB total VRAM and a 2048 MiB safety reserve. If KV cache uses 1536 MiB, compute buffers use 512 MiB, and non-expert tensors use 1024 MiB, how many MiB remain for GPU-resident expert layers? Reply with just the integer.", 11264),
        ("gpu_02", "dev", "moderate", "A 40-layer model has 320 MiB per layer. With 11264 MiB available for layers, what is the maximum integer number of full layers that fit in VRAM? Reply with just the integer.", 35),
        ("gpu_03", "dev", "complex", "In a 40-layer model where 35 layers are placed on GPU and 5 layers on CPU RAM at 320 MiB/layer, how many MiB of expert weights reside in CPU RAM? Reply with just the integer.", 1600),
        ("gpu_04", "dev", "complex", "An 8B model with GQA uses 144 MiB per 1024 tokens of FP16 KV cache. Under Q8_0 KV quantization (50% size), how many MiB does an 8192-token context require? Reply with just the integer.", 576),
        ("gpu_05", "validation", "moderate", "A 32768 MiB RAM host reserves 6144 MiB for the OS and 1024 MiB for runtime overhead. What is the remaining orchestration RAM budget in MiB? Reply with just the integer.", 25600),
        ("gpu_06", "validation", "moderate", "If a GPU draws 60 W for 20 seconds and 40 W for 10 seconds, what is the total energy consumed in Joules? Reply with just the integer.", 1600),
        ("gpu_07", "validation", "complex", "Using trapezoidal integration over 1-second intervals with power samples [50, 70, 50] W (t=0,1,2s), what is the total energy in Joules? Reply with just the integer.", 120),
        ("gpu_08", "validation", "complex", "A strategy completes 30 correct tasks out of 36 in 120 seconds, consuming 4500 Joules. What is Joules per correct task? Reply with just the integer.", 150),
        ("gpu_09", "held_out", "moderate", "An L4 GPU has 23034 MiB physical VRAM, capped at 14848 MiB (14.5 GiB). If fixed allocations are 2304 MiB and each layer is 280 MiB, what is the max integer GPU layers within the 14.5 GiB cap? Reply with just the integer.", 44),
        ("gpu_10", "held_out", "moderate", "Under Q4_0 KV cache (25% of FP16 size), if FP16 KV cache for 16384 tokens is 2048 MiB, how many MiB is Q4_0? Reply with just the integer.", 512),
        ("gpu_11", "held_out", "complex", "If 4 concurrent slots each require 768 MiB KV cache and 128 MiB compute buffer, what is the total dynamic VRAM in MiB? Reply with just the integer.", 3584),
        ("gpu_12", "held_out", "complex", "A Brier score over 2 predictions: (p=0.9, y=1) and (p=0.1, y=0). Compute the exact Brier score as a decimal (e.g., 0.01).", 0.01),
    ]
    for tid, split, diff, prompt, expected_num in gpu_specs:
        tasks.append({"id": tid, "split": split, "domain": "gpu_engineering", "difficulty": diff, "prompt": prompt, "verifier_type": "exact_number", "expected": expected_num, "requires_llm": True})

    # 5. Distributed Systems & Fault Tolerance (12 tasks)
    dist_specs = [
        ("dist_01", "dev", "moderate", "Why does exponential backoff require random jitter when many workers retry after a transient API outage?", ["jitter", "thundering"]),
        ("dist_02", "dev", "complex", "What role does a monotonically increasing fencing token play in preventing a paused stale leader from corrupting shared storage?", ["stale", "monoton"]),
        ("dist_03", "dev", "moderate", "Why must an idempotency key be persisted atomically with the side effect in a retryable job queue?", ["duplicate", "idempoten"]),
        ("dist_04", "dev", "complex", "Explain why a circuit breaker transitions from Open to Half-Open after a cooldown rather than immediately to Closed.", ["probe", "half-open"]),
        ("dist_05", "validation", "moderate", "Why is wall-clock time (`SystemTime`) unsafe for measuring elapsed cooldown durations compared to monotonic time (`Instant`)?", ["monotonic", "ntp"]),
        ("dist_06", "validation", "complex", "In a checkpointed pipeline, why should partial outputs be stored under a distinct `partial` state rather than overwriting `completed`?", ["partial", "corrupt"]),
        ("dist_07", "validation", "moderate", "Why must a shadow/canary rollout gate require non-regression on held-out accuracy before promoting a learned policy?", ["held-out", "regress"]),
        ("dist_08", "validation", "complex", "What failure mode occurs if a supervisor restarts a process in an unbounded loop when a quota limit is active?", ["backoff", "quota"]),
        ("dist_09", "held_out", "moderate", "Why should raw benchmark measurements be written to append-only JSONL rather than overwritten only at script exit?", ["crash", "resum"]),
        ("dist_10", "held_out", "complex", "Why does separating `dev`, `validation`, and `held_out` benchmark splits prevent policy overfitting?", ["overfit", "generaliz"]),
        ("dist_11", "held_out", "moderate", "Why must an autonomous rollback restore the previous verified configuration when a challenger regresses p95 latency beyond threshold?", ["rollback", "p95"]),
        ("dist_12", "held_out", "complex", "Why is a deterministic PRNG seed essential in property-based tests for CI reproducibility?", ["reproduc", "seed"]),
    ]
    for tid, split, diff, prompt, kws in dist_specs:
        tasks.append({"id": tid, "split": split, "domain": "distributed_systems", "difficulty": diff, "prompt": prompt, "verifier_type": "all_keywords", "expected": kws, "requires_llm": True})

    # 6. Algorithmic & Debugging Analysis (12 tasks)
    algo_specs = [
        ("algo_01", "dev", "moderate", "What is the worst-case time complexity of Kahn's topological sort on a DAG with V vertices and E edges? Answer in Big-O notation.", ["o(v+e)"]),
        ("algo_02", "dev", "moderate", "A binary search computes `mid = (low + high) / 2` with 32-bit signed integers. What bug can occur and how is it fixed?", ["overflow", "low + (high - low)"]),
        ("algo_03", "dev", "complex", "Why does an LRU cache backed by a hash map plus doubly linked list achieve O(1) get and put?", ["doubly", "o(1)"]),
        ("algo_04", "dev", "complex", "In Dijkstra's algorithm with a binary heap, why do negative edge weights break correctness?", ["negative", "greedy"]),
        ("algo_05", "validation", "moderate", "What is the time complexity of building a binary heap bottom-up from N elements?", ["o(n)"]),
        ("algo_06", "validation", "moderate", "Why does a Bloom filter have false positives but zero false negatives?", ["hash", "collision"]),
        ("algo_07", "validation", "complex", "Why does quicksort degrade to O(n^2) on already-sorted input with naive first-element pivot selection?", ["pivot", "partition"]),
        ("algo_08", "validation", "complex", "How does union-find with path compression and union by rank achieve nearly O(1) amortized time?", ["compression", "rank"]),
        ("algo_09", "held_out", "moderate", "Why is reservoir sampling useful for sampling k items uniformly from an unknown-length stream in O(k) memory?", ["stream", "uniform"]),
        ("algo_10", "held_out", "moderate", "What is the space complexity of iterative DFS on a balanced binary tree of N nodes?", ["o(log n)"]),
        ("algo_11", "held_out", "complex", "Why does KMP string matching avoid re-examining previously matched text characters?", ["prefix", "lps"]),
        ("algo_12", "held_out", "complex", "Why can a greedy interval scheduling algorithm pick earliest-finish-time first and remain optimal?", ["finish", "exchange"]),
    ]
    for tid, split, diff, prompt, kws in algo_specs:
        tasks.append({"id": tid, "split": split, "domain": "algorithms", "difficulty": diff, "prompt": prompt, "verifier_type": "all_keywords", "expected": kws, "requires_llm": True})

    # 7. Strict Structured JSON Compliance (12 tasks — exact JSON dict verification)
    json_specs = [
        ("json_01", "dev", "moderate", "Return ONLY valid JSON with keys `engine`=\"llama.cpp\", `mode`=\"hybrid\", `admitted`=true, `gpu_layers`=44.", {"engine": "llama.cpp", "mode": "hybrid", "admitted": True, "gpu_layers": 44}),
        ("json_02", "dev", "moderate", "Return ONLY valid JSON with keys `status`=\"paused\", `reason`=\"ram_below_reserve\", `admitted`=0.", {"status": "paused", "reason": "ram_below_reserve", "admitted": 0}),
        ("json_03", "dev", "complex", "Return ONLY valid JSON with keys `ideology`=\"Agents are not models\", `shared_model`=true, `specialists`=[\"architect\",\"security\"].", {"ideology": "Agents are not models", "shared_model": True, "specialists": ["architect", "security"]}),
        ("json_04", "dev", "complex", "Return ONLY valid JSON with keys `stage`=1, `zero_llm`=true, `answer`=546.", {"stage": 1, "zero_llm": True, "answer": 546}),
        ("json_05", "validation", "moderate", "Return ONLY valid JSON with keys `profile`=\"rtx5080-constrained\", `vram_cap_mib`=14848, `verified_physical`=false.", {"profile": "rtx5080-constrained", "vram_cap_mib": 14848, "verified_physical": False}),
        ("json_06", "validation", "moderate", "Return ONLY valid JSON with keys `decision`=\"reject\", `evidence_class`=\"synthetic\", `advisory_only`=true.", {"decision": "reject", "evidence_class": "synthetic", "advisory_only": True}),
        ("json_07", "validation", "complex", "Return ONLY valid JSON with keys `http_status`=413, `error`=\"payload_too_large\", `max_body_kib`=64.", {"http_status": 413, "error": "payload_too_large", "max_body_kib": 64}),
        ("json_08", "validation", "complex", "Return ONLY valid JSON with keys `kv_quant`=\"q8_0\", `context_tokens`=8192, `slots`=4.", {"kv_quant": "q8_0", "context_tokens": 8192, "slots": 4}),
        ("json_09", "held_out", "moderate", "Return ONLY valid JSON with keys `license`=\"Apache-2.0\", `rustsec_vulns`=0, `sbom_format`=\"CycloneDX\".", {"license": "Apache-2.0", "rustsec_vulns": 0, "sbom_format": "CycloneDX"}),
        ("json_10", "held_out", "moderate", "Return ONLY valid JSON with keys `state`=\"cancelled\", `checkpoints_preserved`=true, `exit_code`=0.", {"state": "cancelled", "checkpoints_preserved": True, "exit_code": 0}),
        ("json_11", "held_out", "complex", "Return ONLY valid JSON with keys `action`=\"rollback\", `metric`=\"p95_latency_ms\", `regressed`=true.", {"action": "rollback", "metric": "p95_latency_ms", "regressed": True}),
        ("json_12", "held_out", "complex", "Return ONLY valid JSON with keys `sandbox`=\"bubblewrap\", `fallback_allowed`=false, `status`=\"BLOCKED\".", {"sandbox": "bubblewrap", "fallback_allowed": False, "status": "BLOCKED"}),
    ]
    for tid, split, diff, prompt, expected_obj in json_specs:
        tasks.append({"id": tid, "split": split, "domain": "structured_json", "difficulty": diff, "prompt": prompt, "verifier_type": "exact_json", "expected": expected_obj, "requires_llm": True})

    # 8. Long-Context Multi-Fact Retrieval (12 tasks — ~2.2K-char logs each)
    lc_specs = [
        ("lc_01", "dev", "complex", "alert_code", "THERM-8841", "gpu_hotspot_spike"),
        ("lc_02", "dev", "complex", "evicted_model", "qwen3-14b-q4km", "vram_pressure"),
        ("lc_03", "dev", "complex", "checkpoint_sha", "a9f4c201", "partial_truncation"),
        ("lc_04", "dev", "high_risk", "breaker_trip", "CB-OPEN-77", "consecutive_timeouts"),
        ("lc_05", "validation", "complex", "alert_code", "MEM-3319", "wsl_balloon_limit"),
        ("lc_06", "validation", "complex", "evicted_model", "llama3-8b-q6k", "idle_cooldown"),
        ("lc_07", "validation", "complex", "checkpoint_sha", "b7e2d914", "resume_verified"),
        ("lc_08", "validation", "high_risk", "breaker_trip", "CB-HALF-42", "probe_succeeded"),
        ("lc_09", "held_out", "complex", "alert_code", "KV-9920", "context_overflow"),
        ("lc_10", "held_out", "complex", "evicted_model", "qwen25-32b-q4km", "cap_14_5g_exceeded"),
        ("lc_11", "held_out", "complex", "checkpoint_sha", "f1c8e305", "cancel_clean"),
        ("lc_12", "held_out", "high_risk", "breaker_trip", "CB-TRIP-63", "sqlite_busy"),
    ]
    for idx, (tid, split, diff, key, val, note) in enumerate(lc_specs):
        log_blob = _make_long_context_log(idx + 1, key, val, note)
        prompt = (
            f"Read the following runtime diagnostic log carefully and extract the exact value of "
            f"`{key}` from the WARN line. Reply with ONLY the exact value.\n\n{log_blob}"
        )
        tasks.append({"id": tid, "split": split, "domain": "long_context", "difficulty": diff, "prompt": prompt, "verifier_type": "exact_token", "expected": val, "requires_llm": True})

    return tasks


def verify_response(task: Dict[str, Any], response_text: str) -> bool:
    """Objective deterministic verifier for a single task response."""
    vtype = task["verifier_type"]
    expected = task["expected"]
    raw = (response_text or "").strip()
    if not raw:
        return False

    if vtype == "exact_json":
        cleaned = re.sub(r"^```(?:json)?\s*|\s*```$", "", raw, flags=re.IGNORECASE | re.DOTALL).strip()
        try:
            obj = json.loads(cleaned)
        except Exception:
            m = re.search(r"\{.*\}", cleaned, flags=re.DOTALL)
            if not m:
                return False
            try:
                obj = json.loads(m.group(0))
            except Exception:
                return False
        return obj == expected

    if vtype == "exact_number":
        nums = re.findall(r"-?\d+(?:\.\d+)?", raw)
        if not nums:
            return False
        try:
            got = float(nums[-1])
            return abs(got - float(expected)) <= 1e-4
        except ValueError:
            return False

    if vtype == "exact_token":
        return str(expected) in raw

    if vtype == "all_keywords":
        low = raw.lower().replace(" ", "")
        low_spaced = raw.lower()
        for kw in expected:
            k = kw.lower()
            if k not in low_spaced and k.replace(" ", "") not in low:
                return False
        return True

    return False


def dataset_manifest() -> Dict[str, Any]:
    """Compute per-split counts, domain coverage, and SHA-256 fingerprints."""
    tasks = build_substantive_dataset()
    by_split: Dict[str, List[Dict[str, Any]]] = {s: [] for s in SPLITS}
    for t in tasks:
        by_split[t["split"]].append(t)

    splits_meta = {}
    for s, items in by_split.items():
        canonical = json.dumps(items, sort_keys=True, separators=(",", ":")).encode("utf-8")
        splits_meta[s] = {
            "count": len(items),
            "sha256": hashlib.sha256(canonical).hexdigest(),
            "domains": sorted({x["domain"] for x in items}),
        }
    return {
        "suite": "ai-orchestra-substantive-v1",
        "total_tasks": len(tasks),
        "splits": splits_meta,
    }


if __name__ == "__main__":
    print(json.dumps(dataset_manifest(), indent=2))
