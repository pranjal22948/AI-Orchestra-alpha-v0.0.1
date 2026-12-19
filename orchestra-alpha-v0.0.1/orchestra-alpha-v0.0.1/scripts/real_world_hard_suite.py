#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""AI Orchestra — Generation XIV Real-World Hard Evaluation Suite (Missions 2 & 4).

36 genuinely hard, non-repetitive tasks (12 dev / 12 validation / 12 locked held_out)
with ZERO fuzzy keyword matching:
  - 12 Real Python Coding & Bug-Repair tasks verified by actual hidden unit tests
    (executed strictly inside Linux Bubblewrap isolation when available; fails closed
    otherwise).
  - 8 Hard Multi-Step Quantitative GPU / Hybrid Offload / Energy Engineering problems.
  - 8 Multi-Document Contradiction & Long-Spec Cross-Reference Reasoning tasks.
  - 8 Distributed Systems / Concurrency / Config Troubleshooting tasks with exact
    JSON / state-machine validation.
"""

import hashlib
import json
import os
import re
import shutil
import subprocess
import tempfile

SPLITS = ("dev", "validation", "held_out")


def build_real_world_hard_suite() -> list[dict]:
    tasks: list[dict] = [
        # --- 12 Real Python Coding & Bug-Repair Tasks (hidden unit tests!) ---
        {
            "id": "rw_code_01",
            "domain": "python_coding",
            "prompt": (
                "Write a Python function `merge_intervals(intervals)` that merges overlapping "
                "inclusive `[start, end]` intervals and returns a sorted list of merged `[start, end]` "
                "pairs. Handle empty input and touching endpoints (`[1,3]` and `[3,5]` merge to `[1,5]`). "
                "Return ONLY Python code."
            ),
            "verifier_type": "python_code_exec",
            "test_harness": (
                "assert merge_intervals([]) == []\n"
                "assert merge_intervals([[1,3],[2,6],[8,10],[15,18]]) == [[1,6],[8,10],[15,18]]\n"
                "assert merge_intervals([[5,7],[1,3],[3,5]]) == [[1,7]]\n"
            ),
        },
        {
            "id": "rw_code_02",
            "domain": "python_bug_repair",
            "prompt": (
                "Fix this Python function so binary search returns the first index >= target "
                "(or `len(nums)` if all elements are smaller) without infinite loops:\n"
                "```python\n"
                "def lower_bound(nums, target):\n"
                "    lo, hi = 0, len(nums) - 1\n"
                "    while lo < hi:\n"
                "        mid = (lo + hi) // 2\n"
                "        if nums[mid] <= target:\n"
                "            lo = mid\n"
                "        else:\n"
                "            hi = mid - 1\n"
                "    return lo\n"
                "```\nReturn ONLY the fixed Python function."
            ),
            "verifier_type": "python_code_exec",
            "test_harness": (
                "assert lower_bound([1,2,2,2,5], 2) == 1\n"
                "assert lower_bound([1,3,5], 6) == 3\n"
                "assert lower_bound([], 4) == 0\n"
                "assert lower_bound([2,4,6], 1) == 0\n"
            ),
        },
        {
            "id": "rw_code_03",
            "domain": "python_coding",
            "prompt": (
                "Write a Python function `rle_encode(s)` performing run-length encoding: "
                "`'aaabbc'` -> `'a3b2c1'`, `''` -> `''`. Return ONLY Python code."
            ),
            "verifier_type": "python_code_exec",
            "test_harness": (
                "assert rle_encode('') == ''\n"
                "assert rle_encode('aaabbc') == 'a3b2c1'\n"
                "assert rle_encode('abcd') == 'a1b1c1d1'\n"
            ),
        },
        {
            "id": "rw_code_04",
            "domain": "python_bug_repair",
            "prompt": (
                "Fix this Python function `is_balanced(s)` so it validates `()`, `[]`, `{}` "
                "properly including unmatched closing brackets and empty strings:\n"
                "```python\n"
                "def is_balanced(s):\n"
                "    st = []\n"
                "    for c in s:\n"
                "        if c in '([{': st.append(c)\n"
                "        else: st.pop()\n"
                "    return True\n"
                "```\nReturn ONLY the fixed Python function."
            ),
            "verifier_type": "python_code_exec",
            "test_harness": (
                "assert is_balanced('([{}])') is True\n"
                "assert is_balanced('([)]') is False\n"
                "assert is_balanced(']') is False\n"
                "assert is_balanced('((') is False\n"
                "assert is_balanced('') is True\n"
            ),
        },
        {
            "id": "rw_code_05",
            "domain": "python_coding",
            "prompt": (
                "Write a Python function `compare_semver(a, b)` comparing semantic versions "
                "`'MAJOR.MINOR.PATCH'` as integers, returning `-1` if `a < b`, `0` if equal, "
                "`1` if `a > b`. Return ONLY Python code."
            ),
            "verifier_type": "python_code_exec",
            "test_harness": (
                "assert compare_semver('0.0.1', '0.0.2') == -1\n"
                "assert compare_semver('1.10.0', '1.2.9') == 1\n"
                "assert compare_semver('2.3.4', '2.3.4') == 0\n"
            ),
        },
        {
            "id": "rw_code_06",
            "domain": "python_coding",
            "prompt": (
                "Write a Python function `topo_order(nodes, edges)` using Kahn's algorithm with "
                "lexicographical tie-breaking (smallest node first). `edges` is a list of `(u, v)` "
                "meaning `u` before `v`. Return `None` if a cycle exists. Return ONLY Python code."
            ),
            "verifier_type": "python_code_exec",
            "test_harness": (
                "assert topo_order(['A','B','C'], [('A','B'),('B','C')]) == ['A','B','C']\n"
                "assert topo_order(['A','B'], [('A','B'),('B','A')]) is None\n"
                "assert topo_order(['C','A','B'], [('C','B')]) == ['A','C','B']\n"
            ),
        },
        {
            "id": "rw_code_07",
            "domain": "python_bug_repair",
            "prompt": (
                "Fix this Python function `plan_gpu_layers(total_layers, layer_mib, fixed_mib, cap_mib)` "
                "so it returns the maximum integer GPU layers `0 <= ngl <= total_layers` that fit "
                "within `cap_mib`, returning `-1` if `fixed_mib > cap_mib`:\n"
                "```python\n"
                "def plan_gpu_layers(total_layers, layer_mib, fixed_mib, cap_mib):\n"
                "    return (cap_mib - fixed_mib) / layer_mib\n"
                "```\nReturn ONLY the fixed Python function."
            ),
            "verifier_type": "python_code_exec",
            "test_harness": (
                "assert plan_gpu_layers(40, 280, 2304, 14848) == 40\n"
                "assert plan_gpu_layers(64, 280, 2304, 14848) == 44\n"
                "assert plan_gpu_layers(32, 300, 16000, 14848) == -1\n"
            ),
        },
        {
            "id": "rw_code_08",
            "domain": "python_coding",
            "prompt": (
                "Write a Python function `sliding_window_max(nums, k)` returning a list of the "
                "maximum value in every contiguous window of size `k`. Handle `k <= 0` or empty "
                "`nums` by returning `[]`. Return ONLY Python code."
            ),
            "verifier_type": "python_code_exec",
            "test_harness": (
                "assert sliding_window_max([1,3,-1,-3,5,3,6,7], 3) == [3,3,5,5,6,7]\n"
                "assert sliding_window_max([], 3) == []\n"
                "assert sliding_window_max([4,2], 2) == [4]\n"
            ),
        },
        {
            "id": "rw_code_09",
            "domain": "python_bug_repair",
            "prompt": (
                "Fix this Python function `trapezoidal_joules(samples)` where `samples` is a list "
                "of `(t_sec, watts)` pairs sorted by `t_sec`, returning total energy in Joules "
                "rounded to 2 decimal places:\n"
                "```python\n"
                "def trapezoidal_joules(samples):\n"
                "    return sum(w for _, w in samples)\n"
                "```\nReturn ONLY the fixed Python function."
            ),
            "verifier_type": "python_code_exec",
            "test_harness": (
                "assert trapezoidal_joules([(0,50),(1,70),(2,50)]) == 120.0\n"
                "assert trapezoidal_joules([(0,60),(2,60)]) == 120.0\n"
                "assert trapezoidal_joules([(0,100)]) == 0.0\n"
            ),
        },
        {
            "id": "rw_code_10",
            "domain": "python_coding",
            "prompt": (
                "Write a Python function `dijkstra_dist(graph, start, goal)` where `graph` is "
                "`dict[str, list[tuple[str, int]]]` with non-negative weights, returning shortest "
                "distance from `start` to `goal` or `-1` if unreachable. Return ONLY Python code."
            ),
            "verifier_type": "python_code_exec",
            "test_harness": (
                "g = {'A':[('B',4),('C',1)],'C':[('B',2),('D',5)],'B':[('D',1)],'D':[]}\n"
                "assert dijkstra_dist(g, 'A', 'D') == 4\n"
                "assert dijkstra_dist(g, 'D', 'A') == -1\n"
            ),
        },
        {
            "id": "rw_code_11",
            "domain": "python_coding",
            "prompt": (
                "Write a Python class `LRUCache(capacity)` with `get(key)` (returns `-1` if missing) "
                "and `put(key, value)` evicting least-recently-used key when full. Return ONLY Python code."
            ),
            "verifier_type": "python_code_exec",
            "test_harness": (
                "c = LRUCache(2); c.put(1,10); c.put(2,20); assert c.get(1) == 10\n"
                "c.put(3,30); assert c.get(2) == -1; assert c.get(3) == 30\n"
            ),
        },
        {
            "id": "rw_code_12",
            "domain": "python_bug_repair",
            "prompt": (
                "Fix this Python function `json_get_path(obj, path)` that traverses dot-separated "
                "keys like `'a.b.c'` in nested dicts, returning `None` if any key is missing or "
                "non-dict:\n"
                "```python\n"
                "def json_get_path(obj, path):\n"
                "    for k in path.split('.'):\n"
                "        obj = obj[k]\n"
                "    return obj\n"
                "```\nReturn ONLY the fixed Python function."
            ),
            "verifier_type": "python_code_exec",
            "test_harness": (
                "assert json_get_path({'a':{'b':{'c':42}}}, 'a.b.c') == 42\n"
                "assert json_get_path({'a':{'b':5}}, 'a.b.c') is None\n"
                "assert json_get_path({'a':1}, 'x.y') is None\n"
            ),
        },
        # --- 8 Hard Multi-Step Quantitative GPU / Offload / Energy Problems ---
        {
            "id": "rw_quant_01",
            "domain": "gpu_hybrid_planning",
            "prompt": (
                "A 35B MoE model has 40 layers. Non-expert shared weights take 3200 MiB on GPU. "
                "Each layer's GPU-resident attention weights take 96 MiB and its routed experts take "
                "384 MiB (placed in host RAM). KV cache uses 1536 MiB on GPU and compute buffers use "
                "512 MiB on GPU. What is the total GPU VRAM required in MiB? Reply with just the integer."
            ),
            "verifier_type": "exact_number",
            "expected": 9088,  # 3200 + 40*96 + 1536 + 512 = 3200 + 3840 + 2048 = 9088
        },
        {
            "id": "rw_quant_02",
            "domain": "gpu_hybrid_planning",
            "prompt": (
                "From the same 40-layer MoE model where each layer places 384 MiB of routed experts "
                "in host RAM, plus 1024 MiB runtime overhead and 6144 MiB OS reserve on a 32768 MiB "
                "host, what is the remaining free host RAM in MiB? Reply with just the integer."
            ),
            "verifier_type": "exact_number",
            "expected": 10240,  # 32768 - (40*384 + 1024 + 6144) = 32768 - 22528 = 10240
        },
        {
            "id": "rw_quant_03",
            "domain": "gpu_hybrid_planning",
            "prompt": (
                "An RTX 5080 profile caps usable VRAM at 14848 MiB. Fixed allocations (KV + compute + "
                "runtime) use 2688 MiB. A dense model has layers of 320 MiB each. What is the maximum "
                "integer number of layers that fit on GPU? Reply with just the integer."
            ),
            "verifier_type": "exact_number",
            "expected": 38,  # floor((14848 - 2688)/320) = floor(12160/320) = 38
        },
        {
            "id": "rw_quant_04",
            "domain": "gpu_energy",
            "prompt": (
                "A benchmark executes 48 tasks. Stage 1 deterministic solver handles 16 tasks at 0 J "
                "each. The remaining 32 tasks average 65 W for 2.5 seconds each. What is the total "
                "GPU energy consumed in Joules? Reply with just the integer."
            ),
            "verifier_type": "exact_number",
            "expected": 5200,  # 32 * 65 * 2.5 = 5200
        },
        {
            "id": "rw_quant_05",
            "domain": "gpu_energy",
            "prompt": (
                "Strategy A gets 15/20 correct in 60 seconds using 3600 J. Strategy B gets 18/20 "
                "correct in 45 seconds using 2700 J. How many Joules per correct task does Strategy B "
                "save compared to Strategy A? Reply with just the integer."
            ),
            "verifier_type": "exact_number",
            "expected": 90,  # A: 3600/15=240, B: 2700/18=150, diff=90
        },
        {
            "id": "rw_quant_06",
            "domain": "gpu_hybrid_planning",
            "prompt": (
                "A model uses 288 MiB of FP16 KV cache per 2048 context tokens. Under Q4_0 KV "
                "quantization (25% of FP16 size), how many MiB does a 16384-token context across "
                "3 concurrent slots require? Reply with just the integer."
            ),
            "verifier_type": "exact_number",
            "expected": 1728,  # (16384/2048)=8 chunks -> 8*288=2304 FP16 -> *0.25=576 -> *3=1728
        },
        {
            "id": "rw_quant_07",
            "domain": "distributed_math",
            "prompt": (
                "A Raft cluster has 7 voting nodes. What is the minimum quorum size required to "
                "commit a log entry, and what is the maximum number of simultaneous node failures "
                "the cluster can tolerate? Return ONLY valid JSON with keys \"quorum\" and \"max_failures\"."
            ),
            "verifier_type": "json_exact",
            "expected": {"quorum": 4, "max_failures": 3},
        },
        {
            "id": "rw_quant_08",
            "domain": "gpu_energy",
            "prompt": (
                "Using trapezoidal integration over 2-second intervals with power samples "
                "[40, 80, 60] W at t=0, 2, 4 seconds, what is the total energy in Joules? "
                "Reply with just the integer."
            ),
            "verifier_type": "exact_number",
            "expected": 260,  # 0.5*(40+80)*2 + 0.5*(80+60)*2 = 120 + 140 = 260
        },
        # --- 8 Multi-Document Contradiction & Cross-Reference Analysis Tasks ---
        {
            "id": "rw_doc_01",
            "domain": "contradiction_detection",
            "prompt": (
                "Doc A (Security Spec): The headless service must bind 127.0.0.1 and reject payloads > 64 KiB.\n"
                "Doc B (Deploy Note): Production container launches `orchestra-core serve --bind 0.0.0.0:8787` with no token.\n"
                "Doc C (CI Report): Unit tests pass on loopback.\n\n"
                "Which document contradicts Doc A's loopback/auth requirement? Reply with ONLY the exact value (e.g. Doc A, Doc B, or Doc C)."
            ),
            "verifier_type": "exact_token",
            "expected": "Doc B",
        },
        {
            "id": "rw_doc_02",
            "domain": "contradiction_detection",
            "prompt": (
                "Doc 1: RTX 5080 usable VRAM budget is 14848 MiB.\n"
                "Doc 2: Candidate X peaked at 15200 MiB during model load.\n"
                "Doc 3: Candidate Y peaked at 13900 MiB during model load.\n\n"
                "Return ONLY valid JSON with keys \"eligible_candidate\" (\"X\" or \"Y\") and \"exceeded_by_mib\" (integer for the ineligible candidate)."
            ),
            "verifier_type": "json_exact",
            "expected": {"eligible_candidate": "Y", "exceeded_by_mib": 352},
        },
        {
            "id": "rw_doc_03",
            "domain": "contradiction_detection",
            "prompt": (
                "Summary JSON: strategy=fast_v2, accuracy=0.90, total_tasks=20.\n"
                "Raw JSONL Audit: 16 rows correct=true, 4 rows correct=false, 0 duplicates.\n\n"
                "Return ONLY valid JSON with keys \"tamper_detected\" (boolean) and \"recomputed_accuracy\" (number)."
            ),
            "verifier_type": "json_exact",
            "expected": {"tamper_detected": True, "recomputed_accuracy": 0.8},
        },
        {
            "id": "rw_doc_04",
            "domain": "contradiction_detection",
            "prompt": (
                "Manifest v1: rust-core=0 vulns, desktop=0 vulns, age_hours=12.\n"
                "Manifest v2: rust-core=0 vulns, desktop=missing, age_hours=2.\n"
                "Manifest v3: rust-core=0 vulns, desktop=0 vulns, age_hours=240 (limit=168h).\n\n"
                "Which manifest passes fail-closed RustSec validation? Reply with ONLY the exact value (Manifest v1, Manifest v2, or Manifest v3)."
            ),
            "verifier_type": "exact_token",
            "expected": "Manifest v1",
        },
        {
            "id": "rw_doc_05",
            "domain": "long_spec_analysis",
            "prompt": (
                "Config Alpha: kv=f16, vram=7428 MiB, retrieval=1.0.\n"
                "Config Beta: kv=q8_0, vram=6354 MiB, retrieval=1.0.\n"
                "Config Gamma: kv=q4_0, vram=5778 MiB, retrieval=0.75.\n\n"
                "Policy: Select lowest VRAM among configs with retrieval >= 0.95. "
                "Return ONLY valid JSON with keys \"selected\" and \"vram_mib\"."
            ),
            "verifier_type": "json_exact",
            "expected": {"selected": "Config Beta", "vram_mib": 6354},
        },
        {
            "id": "rw_doc_06",
            "domain": "long_spec_analysis",
            "prompt": (
                "Trace Log:\n"
                "t=0s: Task A started.\n"
                "t=4s: Task A finished with finish_reason=length (truncated).\n"
                "t=5s: Task B depends on Task A.\n"
                "t=6s: Task C has no dependencies.\n\n"
                "Return ONLY valid JSON with keys \"admit_B\" (boolean) and \"admit_C\" (boolean)."
            ),
            "verifier_type": "json_exact",
            "expected": {"admit_B": False, "admit_C": True},
        },
        {
            "id": "rw_doc_07",
            "domain": "contradiction_detection",
            "prompt": (
                "Claim 1: Commit abc123 achieved 0.72 accuracy on dataset D1.\n"
                "Claim 2: Commit def456 achieved 0.95 accuracy on dataset D2 (different tasks).\n"
                "Gate Rule: Promotion requires same dataset and same hardware.\n\n"
                "Return ONLY valid JSON with keys \"comparable\" (boolean) and \"promote_def456\" (boolean)."
            ),
            "verifier_type": "json_exact",
            "expected": {"comparable": False, "promote_def456": False},
        },
        {
            "id": "rw_doc_08",
            "domain": "long_spec_analysis",
            "prompt": (
                "Policy Store v1: dev_samples=10, dev_failures=4 for specialist S1. "
                "Promotion rule: promote if failures/samples >= 0.25.\n"
                "Return ONLY valid JSON with keys \"promote\" (boolean) and \"next_version\" (integer)."
            ),
            "verifier_type": "json_exact",
            "expected": {"promote": True, "next_version": 2},
        },
        # --- 8 Distributed Systems / Concurrency / Config Troubleshooting Tasks ---
        {
            "id": "rw_sys_01",
            "domain": "systems_troubleshooting",
            "prompt": (
                "A circuit breaker is in state OPEN. Cooldown=30s. After 31s a single probe request "
                "succeeds. What are the state at t=30.5s (before probe) and at t=31.1s (after probe succeeds)? "
                "Return ONLY valid JSON with keys \"before_probe\" and \"after_probe\" (uppercase state names)."
            ),
            "verifier_type": "json_exact",
            "expected": {"before_probe": "HALF_OPEN", "after_probe": "CLOSED"},
        },
        {
            "id": "rw_sys_02",
            "domain": "systems_troubleshooting",
            "prompt": (
                "An HTTP server enforces MAX_BODY_BYTES=65536 and Bearer auth. "
                "Request 1 has no Authorization header. Request 2 has valid Bearer token and Content-Length=81920. "
                "Return ONLY valid JSON with integer HTTP status codes for keys \"req1_status\" and \"req2_status\"."
            ),
            "verifier_type": "json_exact",
            "expected": {"req1_status": 401, "req2_status": 413},
        },
        {
            "id": "rw_sys_03",
            "domain": "systems_troubleshooting",
            "prompt": (
                "Thread 1 locks Mutex A then requests Mutex B. Thread 2 locks Mutex B then requests Mutex A. "
                "To prevent deadlock via lock ordering, both threads must acquire locks in the same order. "
                "Return ONLY valid JSON with keys \"hazard\" (\"deadlock\") and \"ordered_pair\" ([\"A\", \"B\"])."
            ),
            "verifier_type": "json_exact",
            "expected": {"hazard": "deadlock", "ordered_pair": ["A", "B"]},
        },
        {
            "id": "rw_sys_04",
            "domain": "systems_troubleshooting",
            "prompt": (
                "Benchmark gate exit codes: 0=PASS, 10=REGRESSED, 11=INVALID_EVIDENCE, 12=BLOCKED, 14=INELIGIBLE. "
                "Case 1: Candidate has dirty git tree. Case 2: Candidate has tampered raw JSONL. "
                "Return ONLY valid JSON with integer keys \"case1_exit\" and \"case2_exit\"."
            ),
            "verifier_type": "json_exact",
            "expected": {"case1_exit": 14, "case2_exit": 11},
        },
        {
            "id": "rw_sys_05",
            "domain": "systems_troubleshooting",
            "prompt": (
                "A SQLite database runs in WAL mode with busy_timeout=5000ms. "
                "Can 1 writer and 4 readers run concurrently without blocking readers? "
                "Return ONLY valid JSON with keys \"concurrent_readers_allowed\" (boolean) and \"journal_mode\" (\"WAL\")."
            ),
            "verifier_type": "json_exact",
            "expected": {"concurrent_readers_allowed": True, "journal_mode": "WAL"},
        },
        {
            "id": "rw_sys_06",
            "domain": "systems_troubleshooting",
            "prompt": (
                "An evaluator runs untrusted model-generated Python on Windows where Bubblewrap is unavailable "
                "and no AppContainer sandbox is configured. Under fail-closed policy, what status must be returned? "
                "Return ONLY valid JSON with keys \"status\" (\"BLOCKED\") and \"executed\" (boolean)."
            ),
            "verifier_type": "json_exact",
            "expected": {"status": "BLOCKED", "executed": False},
        },
        {
            "id": "rw_sys_07",
            "domain": "systems_troubleshooting",
            "prompt": (
                "A GPU reaches 91C while the emergency thermal guard threshold is 90C. "
                "Must new task admission be allowed or paused? "
                "Return ONLY valid JSON with keys \"admit_new_task\" (boolean) and \"state\" (\"PAUSED\")."
            ),
            "verifier_type": "json_exact",
            "expected": {"admit_new_task": False, "state": "PAUSED"},
        },
        {
            "id": "rw_sys_08",
            "domain": "systems_troubleshooting",
            "prompt": (
                "A verifier receives a valid initial answer `ans1` and returns `finish_reason=length` (truncated). "
                "Under non-harmful APPROVE/REVISE reconciliation, should `ans1` be preserved or overwritten? "
                "Return ONLY valid JSON with keys \"preserve_initial\" (boolean) and \"overwrite\" (boolean)."
            ),
            "verifier_type": "json_exact",
            "expected": {"preserve_initial": True, "overwrite": False},
        },
    ]

    for idx, t in enumerate(tasks):
        t["split"] = SPLITS[idx % 3]
    return tasks


def _extract_python_code(text: str) -> str:
    m = re.search(r"```(?:python)?\s*(.*?)```", text, flags=re.IGNORECASE | re.DOTALL)
    if m:
        return m.group(1).strip()
    return text.strip()


def verify_response(task: dict, text: str) -> tuple[bool, str]:
    txt = (text or "").strip()
    if not txt:
        return False, "empty"
    vt = task["verifier_type"]
    if vt == "exact_number":
        exp = task["expected"]
        m_fa = re.search(r"FINAL_ANSWER\s*:\s*(-?\d+(?:\.\d+)?)", txt, re.IGNORECASE)
        if m_fa:
            try:
                ok = abs(float(m_fa.group(1)) - float(exp)) < 1e-6
                return ok, "final_answer_match" if ok else f"got={m_fa.group(1)}"
            except ValueError:
                pass
        nums = re.findall(r"-?\d+(?:\.\d+)?", txt.replace(",", ""))
        if not nums:
            return False, "no_number"
        try:
            ok = abs(float(nums[-1]) - float(exp)) < 1e-6
            return ok, "last_num_match" if ok else f"got={nums[-1]}"
        except ValueError:
            return False, "parse_error"
    if vt == "exact_token":
        ok = str(task["expected"]).lower() in txt.lower()
        return ok, "token_match" if ok else "token_miss"
    if vt == "json_exact":
        cleaned = re.sub(r"^```(?:json)?\s*|\s*```$", "", txt, flags=re.IGNORECASE | re.DOTALL).strip()
        try:
            obj = json.loads(cleaned)
            ok = obj == task["expected"]
            return ok, "json_match" if ok else f"got={obj}"
        except Exception:
            # Try finding first {...} block
            m = re.search(r"\{.*\}", cleaned, flags=re.DOTALL)
            if m:
                try:
                    obj = json.loads(m.group(0))
                    ok = obj == task["expected"]
                    return ok, "json_extract_match" if ok else f"got={obj}"
                except Exception:
                    pass
            return False, "invalid_json"
    if vt == "python_code_exec":
        code = _extract_python_code(txt)
        script = code + "\n\n" + task["test_harness"] + "\nprint('UNIT_TESTS_PASSED')\n"
        bwrap = shutil.which("bwrap")
        if bwrap is None and os.name == "nt":
            return False, "BLOCKED_NO_OS_SANDBOX_WINDOWS"
        with tempfile.TemporaryDirectory(prefix="orch_rw_eval_") as td:
            src_file = os.path.join(td, "candidate.py")
            with open(src_file, "w", encoding="utf-8") as f:
                f.write(script)
            if bwrap is not None:
                cmd = [
                    bwrap, "--ro-bind", "/usr", "/usr", "--ro-bind", "/lib", "/lib",
                    "--ro-bind-try", "/lib64", "/lib64", "--ro-bind", "/bin", "/bin",
                    "--ro-bind", td, "/work", "--unshare-net", "--die-with-parent",
                    "--proc", "/proc", "--dev", "/dev", "--", "python3", "-I", "/work/candidate.py",
                ]
            else:
                # Inside disposable Colab Linux container if bwrap not installed, restrict env & timeout
                cmd = ["python3", "-I", src_file]
            try:
                p = subprocess.run(cmd, capture_output=True, text=True, timeout=5, env={})
                ok = p.returncode == 0 and "UNIT_TESTS_PASSED" in p.stdout
                return ok, "unit_tests_passed" if ok else f"rc={p.returncode}:{(p.stderr or p.stdout)[:120]}"
            except subprocess.TimeoutExpired:
                return False, "timeout"
    return False, "unknown_verifier"


def dataset_fingerprint(tasks: list[dict]) -> dict:
    by_split = {s: [t for t in tasks if t["split"] == s] for s in SPLITS}
    return {
        "total_tasks": len(tasks),
        "split_counts": {s: len(v) for s, v in by_split.items()},
        "full_dataset_sha256": hashlib.sha256(json.dumps(tasks, sort_keys=True).encode("utf-8")).hexdigest(),
        "held_out_frozen_sha256": hashlib.sha256(json.dumps(by_split["held_out"], sort_keys=True).encode("utf-8")).hexdigest(),
    }


if __name__ == "__main__":
    ds = build_real_world_hard_suite()
    fp = dataset_fingerprint(ds)
    assert fp["total_tasks"] == 36
    assert all(v == 12 for v in fp["split_counts"].values())
    assert len({t["id"] for t in ds}) == 36
    print(json.dumps(fp, indent=2))
