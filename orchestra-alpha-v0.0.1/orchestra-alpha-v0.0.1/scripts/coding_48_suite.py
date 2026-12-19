#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""AI Orchestra — Generation XVI 48-Task Real Programming & Software Repair Suite (Missions 4 & 5).

48 substantive programming & bug-repair tasks (16 dev / 16 validation / 16 frozen held_out)
covering: algorithms, Python debugging, concurrency/synchronization, memory/VRAM admission,
dependency DAGs, configuration parsing, and multi-function repair.
ALL tasks execute exclusively inside Linux Bubblewrap (`bwrap --unshare-all --die-with-parent`)
and fail closed (`BLOCKED`) when verified OS isolation is unavailable.
"""
import hashlib
import json
import os
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

SPLITS = ("dev", "validation", "held_out")


def _base_specs():
    return [
        # 1-8: Algorithms & Data Structures
        ("c48_algo_01", "algorithms", "Write a Python function `merge_intervals(intervals)` that merges all overlapping `[start, end]` intervals and returns a sorted list of merged `[start, end]` lists. Return ONLY Python code.",
         "assert merge_intervals([[1,3],[2,6],[8,10],[15,18]]) == [[1,6],[8,10],[15,18]]\nassert merge_intervals([[1,4],[4,5]]) == [[1,5]]\nassert merge_intervals([]) == []\n"),
        ("c48_algo_02", "algorithms", "Write a Python function `toposort(nodes, edges)` returning a lexicographically smallest topological ordering of `nodes` given directed `(u, v)` edges, or `None` if a cycle exists. Return ONLY Python code.",
         "assert toposort(['a','b','c','d'], [('a','c'),('b','c'),('c','d')]) == ['a','b','c','d']\nassert toposort(['a','b'], [('a','b'),('b','a')]) is None\n"),
        ("c48_algo_03", "algorithms", "Write a Python function `lru_simulate(capacity, ops)` processing `('put', k, v)` and `('get', k)` operations on an LRU cache of size `capacity` and returning the list of `get` results (`-1` if missing). Return ONLY Python code.",
         "assert lru_simulate(2, [('put',1,10),('put',2,20),('get',1),('put',3,30),('get',2),('get',3)]) == [10, -1, 30]\n"),
        ("c48_algo_04", "algorithms", "Write a Python function `shortest_path_len(edges, src, dst)` using Dijkstra's algorithm on non-negative weighted directed edges `(u, v, w)` returning the minimum distance or `-1` if unreachable. Return ONLY Python code.",
         "assert shortest_path_len([('A','B',2),('B','C',3),('A','C',10)], 'A', 'C') == 5\nassert shortest_path_len([('A','B',1)], 'A', 'Z') == -1\n"),
        ("c48_algo_05", "algorithms", "Write a Python function `min_meeting_rooms(intervals)` returning the minimum number of concurrent rooms needed for `[start, end)` intervals. Return ONLY Python code.",
         "assert min_meeting_rooms([[0,30],[5,10],[15,20]]) == 2\nassert min_meeting_rooms([[7,10],[2,4]]) == 1\nassert min_meeting_rooms([]) == 0\n"),
        ("c48_algo_06", "algorithms", "Write a Python function `k_most_frequent(nums, k)` returning the `k` most frequent integers sorted by descending frequency then ascending value. Return ONLY Python code.",
         "assert k_most_frequent([1,1,1,2,2,3], 2) == [1,2]\nassert k_most_frequent([4,4,2,2,3], 2) == [2,4]\n"),
        ("c48_algo_07", "algorithms", "Write a Python function `longest_unique_substring(s)` returning the length of the longest substring without repeating characters. Return ONLY Python code.",
         "assert longest_unique_substring('abcabcbb') == 3\nassert longest_unique_substring('bbbbb') == 1\nassert longest_unique_substring('') == 0\n"),
        ("c48_algo_08", "algorithms", "Write a Python function `balanced_brackets(s)` returning `True` iff all `()`, `[]`, `{}` brackets in `s` are properly balanced. Return ONLY Python code.",
         "assert balanced_brackets('({[]})') is True\nassert balanced_brackets('([)]') is False\nassert balanced_brackets('') is True\n"),

        # 9-16: Python Bug Repair (Software Defect Fixing)
        ("c48_bug_01", "python_bug_repair", "Fix this buggy Python function so it safely computes integer binary search returning the index of `target` or `-1`:\n```python\ndef bsearch(arr, target):\n    lo, hi = 0, len(arr)\n    while lo < hi:\n        mid = (lo + hi) // 2\n        if arr[mid] == target: return mid\n        elif arr[mid] < target: lo = mid\n        else: hi = mid\n    return -1\n```\nReturn ONLY the fixed Python function.",
         "assert bsearch([1,3,5,7,9], 7) == 3\nassert bsearch([1,3,5,7,9], 2) == -1\nassert bsearch([5], 5) == 0\nassert bsearch([], 1) == -1\n"),
        ("c48_bug_02", "python_bug_repair", "Fix this buggy Python function so mutable default arguments do not leak across calls:\n```python\ndef append_tag(tag, tags=[]):\n    tags.append(tag)\n    return tags\n```\nReturn ONLY the fixed Python function.",
         "a = append_tag('x')\nb = append_tag('y')\nassert a == ['x'] and b == ['y']\nassert append_tag('z', ['w']) == ['w', 'z']\n"),
        ("c48_bug_03", "python_bug_repair", "Fix this buggy Python function so it removes all even numbers from a list and returns a new list without skipping elements:\n```python\ndef remove_evens(nums):\n    for n in nums:\n        if n % 2 == 0: nums.remove(n)\n    return nums\n```\nReturn ONLY the fixed Python function.",
         "orig = [2, 4, 6, 7, 8, 9]\nassert remove_evens(orig) == [7, 9]\nassert orig == [2, 4, 6, 7, 8, 9]\n"),
        ("c48_bug_04", "python_bug_repair", "Fix this buggy Python function so it computes `a / b` safely, returning `None` on zero division instead of raising:\n```python\ndef safe_div(a, b):\n    return a / b\n```\nReturn ONLY the fixed Python function.",
         "assert safe_div(10, 2) == 5.0\nassert safe_div(5, 0) is None\n"),
        ("c48_bug_05", "python_bug_repair", "Fix this buggy Python function so it deeply flattens arbitrarily nested lists of integers:\n```python\ndef flatten(xs):\n    out = []\n    for x in xs:\n        if isinstance(x, list): out.extend(x)\n        else: out.append(x)\n    return out\n```\nReturn ONLY the fixed Python function.",
         "assert flatten([1, [2, [3, 4], 5], []]) == [1, 2, 3, 4, 5]\nassert flatten([]) == []\n"),
        ("c48_bug_06", "python_bug_repair", "Fix this buggy Python function so it parses `KEY=VALUE` lines where `VALUE` may contain `=` signs and ignores blank/comment `#` lines:\n```python\ndef parse_env(text):\n    out = {}\n    for line in text.splitlines():\n        k, v = line.split('=')\n        out[k] = v\n    return out\n```\nReturn ONLY the fixed Python function.",
         "assert parse_env('# comment\\n\\nURL=https://a.com?x=1&y=2\\nMODE=prod') == {'URL': 'https://a.com?x=1&y=2', 'MODE': 'prod'}\n"),
        ("c48_bug_07", "python_bug_repair", "Fix this buggy Python function so it counts word frequencies case-insensitively stripping punctuation `.,!?;:`:\n```python\ndef word_counts(text):\n    d = {}\n    for w in text.split():\n        d[w] = d.get(w, 0) + 1\n    return d\n```\nReturn ONLY the fixed Python function.",
         "assert word_counts('Rust, rust! RUST.') == {'rust': 3}\n"),
        ("c48_bug_08", "python_bug_repair", "Fix this buggy Python function so it merges two dicts recursively without mutating either input dict:\n```python\ndef deep_merge(a, b):\n    a.update(b)\n    return a\n```\nReturn ONLY the fixed Python function.",
         "x = {'a': {'k1': 1}, 'b': 2}\ny = {'a': {'k2': 3}, 'c': 4}\nres = deep_merge(x, y)\nassert res == {'a': {'k1': 1, 'k2': 3}, 'b': 2, 'c': 4}\nassert x == {'a': {'k1': 1}, 'b': 2}\n"),

        # 17-24: Memory, VRAM & Resource Admission Engineering
        ("c48_mem_01", "memory_management", "Write a Python function `admit_vram(total_mib, reserve_mib, weights_mib, kv_mib, slots)` returning `True` iff `weights_mib + kv_mib * slots <= max(0, total_mib - reserve_mib)` and all inputs are non-negative with `slots >= 1`. Return ONLY Python code.",
         "assert admit_vram(16384, 2048, 9640, 768, 2) is True\nassert admit_vram(16384, 2048, 12000, 1500, 2) is False\nassert admit_vram(16384, 2048, 5000, 500, 0) is False\n"),
        ("c48_mem_02", "memory_management", "Write a Python function `plan_hybrid_layers(layer_sizes_mib, gpu_budget_mib, ram_budget_mib)` that greedily places layers on GPU while they fit in `gpu_budget_mib`, places remaining layers in CPU RAM if they fit in `ram_budget_mib`, and returns `(gpu_count, cpu_count)` or `None` if total remaining exceeds `ram_budget_mib`. Return ONLY Python code.",
         "assert plan_hybrid_layers([100, 100, 100, 100], 250, 200) == (2, 2)\nassert plan_hybrid_layers([100, 100, 100], 100, 150) is None\n"),
        ("c48_mem_03", "memory_management", "Write a Python function `unified_memory_budget(total_gib, os_reserve_gib, app_mib)` returning the integer usable MiB `min(int(total_gib*1024*0.75), max(0, total_gib*1024 - os_reserve_gib*1024 - app_mib))` without double counting. Return ONLY Python code.",
         "assert unified_memory_budget(16, 4, 1024) == 11264\nassert unified_memory_budget(8, 3, 0) == 5120\n"),
        ("c48_mem_04", "memory_management", "Write a Python function `kv_cache_mib(fp16_per_2k_mib, ctx_tokens, quant)` where `quant` is `'f16'` (1.0x), `'q8_0'` (0.5x), or `'q4_0'` (0.25x), returning the exact integer MiB (or `None` for invalid quant/ctx<=0). Return ONLY Python code.",
         "assert kv_cache_mib(288, 8192, 'q8_0') == 576\nassert kv_cache_mib(288, 4096, 'q4_0') == 144\nassert kv_cache_mib(288, 4096, 'bad') is None\n"),
        ("c48_mem_05", "memory_management", "Write a Python function `select_kv_quant(ctx_tokens, is_reasoning)` that returns `'q8_0'` if `is_reasoning` and `ctx_tokens >= 8192`, `'q4_0'` if not `is_reasoning` and `ctx_tokens <= 4096`, otherwise `'q8_0'`. Return ONLY Python code.",
         "assert select_kv_quant(8192, True) == 'q8_0'\nassert select_kv_quant(4096, False) == 'q4_0'\nassert select_kv_quant(16384, False) == 'q8_0'\n"),
        ("c48_mem_06", "memory_management", "Write a Python function `evict_lru_models(models, target_free_mib)` where `models` is a list of `(name, vram_mib, last_used_ts, pinned)` tuples. Evict unpinned models in ascending `last_used_ts` order until freed VRAM `>= target_free_mib`, returning the list of evicted names (or `None` if impossible). Return ONLY Python code.",
         "assert evict_lru_models([('m1',4000,10,False),('m2',6000,5,True),('m3',5000,20,False)], 7000) == ['m1','m3']\nassert evict_lru_models([('m1',4000,10,True)], 1000) is None\n"),
        ("c48_mem_07", "memory_management", "Write a Python function `loading_peak_mib(weights_mib, kv_mib, overhead_pct=12)` returning `weights_mib + kv_mib + (weights_mib * overhead_pct) // 100`. Return ONLY Python code.",
         "assert loading_peak_mib(10000, 1000, 12) == 12200\n"),
        ("c48_mem_08", "memory_management", "Write a Python function `hysteresis_slots(temp_c, cur_slots, max_slots)` that drops slots to `1` if `temp_c >= 85`, reduces by `1` (min `1`) if `temp_c >= 80`, increases by `1` (max `max_slots`) if `temp_c <= 68`, and keeps `cur_slots` unchanged otherwise. Return ONLY Python code.",
         "assert hysteresis_slots(86, 4, 4) == 1\nassert hysteresis_slots(81, 4, 4) == 3\nassert hysteresis_slots(75, 3, 4) == 3\nassert hysteresis_slots(65, 2, 4) == 3\n"),

        # 25-32: Concurrency, Scheduling & Distributed Systems
        ("c48_conc_01", "concurrency", "Write a Python function `detect_deadlock(wait_for)` where `wait_for` is a dict mapping process ID to list of process IDs it waits on, returning `True` iff there is a cycle. Return ONLY Python code.",
         "assert detect_deadlock({'p1':['p2'],'p2':['p3'],'p3':['p1']}) is True\nassert detect_deadlock({'p1':['p2'],'p2':['p3'],'p3':[]}) is False\n"),
        ("c48_conc_02", "concurrency", "Write a Python function `canonical_lock_order(lock_names)` returning a sorted list of unique lock names so all threads acquire locks in deadlock-free canonical order. Return ONLY Python code.",
         "assert canonical_lock_order(['db', 'cache', 'db', 'auth']) == ['auth', 'cache', 'db']\n"),
        ("c48_conc_03", "concurrency", "Write a Python function `rate_limit_allow(timestamps, now, window_s, max_req)` returning `(allowed, new_timestamps)` where timestamps older than `now - window_s` are pruned, and if `len(kept) < max_req` append `now` and return `True`, else `False`. Return ONLY Python code.",
         "ok, ts = rate_limit_allow([1.0, 2.0, 9.0], 10.0, 5.0, 2)\nassert ok is True and ts == [9.0, 10.0]\nok2, ts2 = rate_limit_allow([8.0, 9.0], 10.0, 5.0, 2)\nassert ok2 is False and ts2 == [8.0, 9.0]\n"),
        ("c48_conc_04", "concurrency", "Write a Python function `backoff_delay(attempt, base_s=0.5, cap_s=30.0)` returning `min(cap_s, base_s * (2 ** attempt))` for `attempt >= 0`. Return ONLY Python code.",
         "assert backoff_delay(0) == 0.5\nassert backoff_delay(3) == 4.0\nassert backoff_delay(10, 0.5, 30.0) == 30.0\n"),
        ("c48_conc_05", "concurrency", "Write a Python function `circuit_breaker_next(state, failures, threshold, success)` where states are `'closed'`, `'open'`, `'half_open'`: in `'closed'`, `failures >= threshold` moves to `'open'`; in `'half_open'`, `success=True` moves to `'closed'` else `'open'`; in `'open'`, stays `'open'`. Return ONLY Python code.",
         "assert circuit_breaker_next('closed', 3, 3, False) == 'open'\nassert circuit_breaker_next('half_open', 0, 3, True) == 'closed'\nassert circuit_breaker_next('half_open', 1, 3, False) == 'open'\n"),
        ("c48_conc_06", "concurrency", "Write a Python function `quorum_size(n)` returning the minimum strict majority `n // 2 + 1` for a Raft cluster of `n >= 1` nodes (or `None` if `n < 1`). Return ONLY Python code.",
         "assert quorum_size(3) == 2\nassert quorum_size(5) == 3\nassert quorum_size(0) is None\n"),
        ("c48_conc_07", "concurrency", "Write a Python function `dag_ready_tasks(deps, completed)` where `deps` maps task->set/list of prerequisites and `completed` is a set of completed tasks; return sorted list of not-yet-completed tasks whose prerequisites are all in `completed`. Return ONLY Python code.",
         "assert dag_ready_tasks({'a':[],'b':['a'],'c':['a','b']}, {'a'}) == ['b']\nassert dag_ready_tasks({'a':[],'b':['a']}, set()) == ['a']\n"),
        ("c48_conc_08", "concurrency", "Write a Python function `validate_dag_checkpoint(records)` returning `True` iff every task marked `'completed'` has `finish_reason == 'stop'` and non-empty `content`. Return ONLY Python code.",
         "assert validate_dag_checkpoint([{'state':'completed','finish_reason':'stop','content':'ok'}]) is True\nassert validate_dag_checkpoint([{'state':'completed','finish_reason':'length','content':'cut'}]) is False\nassert validate_dag_checkpoint([{'state':'completed','finish_reason':'stop','content':'  '}]) is False\n"),

        # 33-40: Configuration, Security & Dependency Verification
        ("c48_sec_01", "config_security", "Write a Python function `is_loopback_bind(host)` returning `True` ONLY for `'127.0.0.1'`, `'localhost'`, or `'::1'` (case-insensitive, stripped). Return ONLY Python code.",
         "assert is_loopback_bind('127.0.0.1') is True\nassert is_loopback_bind('0.0.0.0') is False\nassert is_loopback_bind('::1') is True\n"),
        ("c48_sec_02", "config_security", "Write a Python function `safe_join(root, rel_path)` returning the resolved `pathlib.Path` inside `root` or `None` if `rel_path` escapes `root` via `..` or absolute paths. Return ONLY Python code.",
         "import pathlib\nassert safe_join('/tmp/base', 'a/b.txt') is not None\nassert safe_join('/tmp/base', '../etc/passwd') is None\nassert safe_join('/tmp/base', '/etc/passwd') is None\n"),
        ("c48_sec_03", "config_security", "Write a Python function `redact_secrets(text)` that replaces any token starting with `ghp_`, `sk-`, or `AIza` (followed by >=8 alnum/underscore/hyphen chars) with `'[REDACTED]'`. Return ONLY Python code.",
         "assert '[REDACTED]' in redact_secrets('token=ghp_1234567890abcdef ok')\nassert 'ghp_' not in redact_secrets('token=ghp_1234567890abcdef ok')\n"),
        ("c48_sec_04", "config_security", "Write a Python function `verify_sha256_manifest(manifest_text, actual_hashes)` returning a sorted list of filenames that are missing from `actual_hashes` or have mismatched hashes. Manifest lines are `<sha256>  <filename>`. Return ONLY Python code.",
         "assert verify_sha256_manifest('aaa  f1.txt\\nbbb  f2.txt\\n', {'f1.txt':'aaa','f2.txt':'xxx'}) == ['f2.txt']\n"),
        ("c48_sec_05", "config_security", "Write a Python function `reject_stale_telemetry(age_secs, max_age_secs=10.0)` returning `False` if `age_secs is None` or `age_secs < 0` or `age_secs > max_age_secs`, else `True`. Return ONLY Python code.",
         "assert reject_stale_telemetry(2.5) is True\nassert reject_stale_telemetry(None) is False\nassert reject_stale_telemetry(15.0) is False\nassert reject_stale_telemetry(-1.0) is False\n"),
        ("c48_sec_06", "config_security", "Write a Python function `validate_rustsec_record(rec)` returning `True` iff `rec` is a dict containing non-empty `tool`, `audited_at_utc`, and `crates` with both `'rust-core'` and `'desktop'` having `vuln_count == 0`. Return ONLY Python code.",
         "assert validate_rustsec_record({'tool':'cargo-audit','audited_at_utc':'2026-01-01','crates':{'rust-core':{'vuln_count':0},'desktop':{'vuln_count':0}}}) is True\nassert validate_rustsec_record({'crates':{}}) is False\n"),
        ("c48_sec_07", "config_security", "Write a Python function `parse_semver(s)` returning `(major, minor, patch)` as ints for `'v1.2.3'` or `'1.2.3'`, or `None` if invalid. Return ONLY Python code.",
         "assert parse_semver('v0.0.5') == (0, 0, 5)\nassert parse_semver('1.12.3') == (1, 12, 3)\nassert parse_semver('bad') is None\n"),
        ("c48_sec_08", "config_security", "Write a Python function `enforce_release_gate(build_ok, sec_ok, regressed)` returning `{'eligible': build_ok and sec_ok, 'promote': build_ok and sec_ok and not regressed}`. Return ONLY Python code.",
         "assert enforce_release_gate(True, True, True) == {'eligible': True, 'promote': False}\nassert enforce_release_gate(True, True, False) == {'eligible': True, 'promote': True}\n"),

        # 41-48: Multi-Function & Policy/Optimizer Engineering
        ("c48_opt_01", "optimizer_policy", "Write a Python function `bayes_fail_rate(failures, total)` returning `round((failures + 1) / (total + 2), 4)` using Beta(1,1) smoothing. Return ONLY Python code.",
         "assert bayes_fail_rate(0, 8) == 0.1\nassert bayes_fail_rate(8, 8) == 0.9\n"),
        ("c48_opt_02", "optimizer_policy", "Write a Python function `pareto_frontier(points)` where each point is `(name, acc, jpc)` (maximize `acc`, minimize `jpc`); return sorted list of non-dominated `name`s. Return ONLY Python code.",
         "assert pareto_frontier([('a',0.8,150),('b',0.7,200),('c',0.9,180)]) == ['a','c']\n"),
        ("c48_opt_03", "optimizer_policy", "Write a Python function `switch_break_even_tasks(switch_cost_s, base_s_per_task, fast_s_per_task)` returning the integer ceiling number of tasks needed for the faster model to amortize `switch_cost_s`, or `None` if `fast_s_per_task >= base_s_per_task`. Return ONLY Python code.",
         "assert switch_break_even_tasks(24.0, 6.0, 3.0) == 8\nassert switch_break_even_tasks(24.0, 3.0, 5.0) is None\n"),
        ("c48_opt_04", "optimizer_policy", "Write a Python function `exclude_held_out(rows)` returning only rows where `row.get('split') != 'held_out'`. Return ONLY Python code.",
         "assert exclude_held_out([{'id':1,'split':'dev'},{'id':2,'split':'held_out'},{'id':3,'split':'validation'}]) == [{'id':1,'split':'dev'},{'id':3,'split':'validation'}]\n"),
        ("c48_opt_05", "optimizer_policy", "Write a Python function `trapezoidal_joules(samples)` where `samples` is a list of `(timestamp_s, watts)` pairs; return total energy in joules rounded to 2 decimal places. Return ONLY Python code.",
         "assert trapezoidal_joules([(0.0, 50.0), (2.0, 70.0), (4.0, 70.0)]) == 260.0\nassert trapezoidal_joules([(0.0, 50.0)]) == 0.0\n"),
        ("c48_opt_06", "optimizer_policy", "Write a Python function `coherent_champion(candidates)` where each candidate is a dict with `id`, `accuracy`, `ctps`; return the `id` of the single candidate maximizing `(accuracy, ctps)` without mixing fields across candidates. Return ONLY Python code.",
         "assert coherent_champion([{'id':'c1','accuracy':0.9,'ctps':0.4},{'id':'c2','accuracy':0.8,'ctps':0.9}]) == 'c1'\n"),
        ("c48_opt_07", "optimizer_policy", "Write a Python function `rollback_policy(store)` that pops the latest snapshot from `store['rollback_history']` (if non-empty) and restores `store['policy_version']` and `store['promoted_overrides']`, returning `True` if rolled back else `False`. Return ONLY Python code.",
         "s = {'policy_version':2,'promoted_overrides':{'a':1},'rollback_history':[{'policy_version':1,'promoted_overrides':{}}]}\nassert rollback_policy(s) is True and s['policy_version'] == 1 and s['promoted_overrides'] == {}\nassert rollback_policy(s) is False\n"),
        ("c48_opt_08", "optimizer_policy", "Write a Python function `route_workload_model(is_coding, vram_mib, profile)` returning `'qwen3:14b'` iff `is_coding and vram_mib >= 10240 and profile != 'eco'`, else `'qwen3:8b'`. Return ONLY Python code.",
         "assert route_workload_model(True, 14848, 'balanced') == 'qwen3:14b'\nassert route_workload_model(True, 14848, 'eco') == 'qwen3:8b'\nassert route_workload_model(False, 14848, 'balanced') == 'qwen3:8b'\n"),
    ]


def build_coding_48_suite():
    tasks = []
    for idx, (tid, domain, prompt, harness) in enumerate(_base_specs()):
        tasks.append({
            "id": tid,
            "domain": domain,
            "split": SPLITS[idx % 3],
            "verifier_type": "python_code_exec",
            "prompt": prompt,
            "test_harness": harness,
        })
    return tasks


def extract_python_code(text: str) -> str:
    m = re.findall(r"```(?:python|py)?\s*\n(.*?)```", text, flags=re.S | re.I)
    if m:
        return m[-1].strip()
    return text.strip()


def run_in_bubblewrap(code: str, test_harness: str, timeout_s: int = 8):
    if os.name == "nt" or not shutil.which("bwrap"):
        return False, "BLOCKED: verified Linux Bubblewrap (bwrap) isolation unavailable"
    with tempfile.TemporaryDirectory(prefix="orch_c48_") as td:
        cand = Path(td) / "candidate.py"
        cand.write_text(code + "\n\n" + test_harness + "\nprint('__PASS__')\n", encoding="utf-8")
        cmd = [
            "bwrap", "--unshare-all", "--die-with-parent",
            "--ro-bind", "/usr", "/usr",
            "--ro-bind", "/lib", "/lib",
            "--ro-bind", "/bin", "/bin",
            "--symlink", "usr/lib64", "/lib64",
            "--proc", "/proc", "--dev", "/dev",
            "--bind", td, "/work", "--chdir", "/work",
            "--setenv", "PYTHONNOUSERSITE", "1",
            "python3", "-I", "/work/candidate.py",
        ]
        if not Path("/lib").exists():
            cmd = [c for c in cmd if c != "/lib"]
        try:
            p = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout_s)
        except subprocess.TimeoutExpired:
            return False, "timeout"
        if p.returncode == 0 and "__PASS__" in p.stdout:
            return True, "bwrap_pass"
        return False, f"rc={p.returncode}:{(p.stderr or p.stdout)[:220]}"


def verify_response(task: dict, response_text: str):
    code = extract_python_code(response_text)
    return run_in_bubblewrap(code, task["test_harness"])


def dataset_fingerprint(tasks):
    held = [t for t in tasks if t["split"] == "held_out"]
    return {
        "total_tasks": len(tasks),
        "split_counts": {s: sum(1 for t in tasks if t["split"] == s) for s in SPLITS},
        "full_sha256": hashlib.sha256(json.dumps(tasks, sort_keys=True).encode()).hexdigest(),
        "held_out_frozen_sha256": hashlib.sha256(json.dumps(held, sort_keys=True).encode()).hexdigest(),
    }


if __name__ == "__main__":
    print(json.dumps(dataset_fingerprint(build_coding_48_suite()), indent=2))
