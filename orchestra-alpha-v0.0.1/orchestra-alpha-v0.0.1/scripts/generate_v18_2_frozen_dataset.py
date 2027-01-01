#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Generates the frozen V18.2 100-task held-out intelligence dataset with STRICT task-specific validators.
Zero filename recall, zero yes/no architecture trivia, zero weak substring matching!"""

import hashlib
import json
from pathlib import Path

OUT = Path("/home/rd/.gemini/antigravity/scratch/orchestra-work/orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/engineering/v18.2-benchmarks/frozen_100_tasks_v18_2.json")
OUT.parent.mkdir(parents=True, exist_ok=True)


def build_tasks() -> list[dict]:
    tasks: list[dict] = []

    def add(tid: str, category: str, track: str, prompt: str, validator: dict):
        tasks.append({
            "task_id": tid,
            "category": category,
            "track": track,
            "prompt": prompt,
            "validator": validator,
        })

    # 1. Pure Mathematical Reasoning (15 tasks — strict parsed final number equality)
    math_specs = [
        ("m01", "Compute 18.5% of 4200. End your response with the final number.", 777.0),
        ("m02", "Compute 2^13. End your response with the final integer.", 8192.0),
        ("m03", "Compute (145 * 16) - 120. End your response with the final integer.", 2200.0),
        ("m04", "A server handles 40 req/s. After a 25% gain, how many req/s does it handle? End with the number.", 50.0),
        ("m05", "Compute 7! (7 factorial). End with the final integer.", 5040.0),
        ("m06", "What is 1024 / 32? End with the final integer.", 32.0),
        ("m07", "A 240 MiB archive compresses by 35%. What is the compressed size in MiB? End with the number.", 156.0),
        ("m08", "Compute the sum of integers from 1 to 25. End with the final integer.", 325.0),
        ("m09", "Compute 37 * 27. End with the final integer.", 999.0),
        ("m10", "Compute 19 * 19 + 39. End with the final integer.", 400.0),
        ("m11", "If a cache has 92 hits and 23 misses, what is the hit rate percentage? End with the number.", 80.0),
        ("m12", "Compute (480 / 12) * 15. End with the final integer.", 600.0),
        ("m13", "What is 17^2 - 13^2? End with the final integer.", 120.0),
        ("m14", "Three independent tasks take 4s, 9s, and 6s. Running in parallel with zero overhead, what is the minimum wall time in seconds? End with the number.", 9.0),
        ("m15", "Compute 125 * 8 - 250. End with the final integer.", 750.0),
    ]
    for tid, p, val in math_specs:
        add(tid, "mathematics", "pure_reasoning", p, {"kind": "exact_number", "expected": val, "tol": 1e-6})

    # 2. Logical Reasoning (15 tasks — exact normalized choice token A/B/C/D)
    logic_specs = [
        ("l01", "If P implies Q, and Q is false, what is P? Choices: (A) True (B) False (C) Unknown. Reply with JSON {\"choice\": \"A\"|\"B\"|\"C\"}.", "B"),
        ("l02", "In a DAG with edges X->Y and Y->Z, which node must execute first? Choices: (A) X (B) Y (C) Z. Reply with JSON {\"choice\": \"A\"|\"B\"|\"C\"}.", "A"),
        ("l03", "All items in set S are encrypted. File F is in set S. Is F encrypted? Choices: (A) Yes (B) No (C) Undetermined. Reply with JSON {\"choice\": \"A\"|\"B\"|\"C\"}.", "A"),
        ("l04", "Which HTTP method is idempotent by RFC 9110? Choices: (A) POST (B) PUT (C) CONNECT. Reply with JSON {\"choice\": \"A\"|\"B\"|\"C\"}.", "B"),
        ("l05", "In two-phase commit, if 1 of 4 participants votes ABORT, the coordinator must: (A) COMMIT (B) ABORT (C) RETRY FOREVER. Reply with JSON {\"choice\": \"A\"|\"B\"|\"C\"}.", "B"),
        ("l06", "A binary tree of height 3 (root at height 0) has at most how many leaves? (A) 4 (B) 6 (C) 8. Reply with JSON {\"choice\": \"A\"|\"B\"|\"C\"}.", "C"),
        ("l07", "If A < B and B < C, which is greatest? (A) A (B) B (C) C. Reply with JSON {\"choice\": \"A\"|\"B\"|\"C\"}.", "C"),
        ("l08", "If no reptiles are mammals and all snakes are reptiles, are any snakes mammals? (A) Yes (B) No (C) Sometimes. Reply with JSON {\"choice\": \"A\"|\"B\"|\"C\"}.", "B"),
        ("l09", "Which sorting algorithm has O(n log n) worst-case time? (A) Quicksort (B) Merge sort (C) Bubble sort. Reply with JSON {\"choice\": \"A\"|\"B\"|\"C\"}.", "B"),
        ("l10", "Which data structure provides O(1) average lookup by key? (A) Linked list (B) Hash table (C) Binary search tree. Reply with JSON {\"choice\": \"A\"|\"B\"|\"C\"}.", "B"),
        ("l11", "If a mutex is locked by Thread 1 and Thread 2 blocks waiting while holding a second mutex Thread 1 needs, this is: (A) Livelock (B) Deadlock (C) Starvation. Reply with JSON {\"choice\": \"A\"|\"B\"|\"C\"}.", "B"),
        ("l12", "In SQLite, which journal mode allows concurrent readers with a writer? (A) DELETE (B) WAL (C) OFF. Reply with JSON {\"choice\": \"A\"|\"B\"|\"C\"}.", "B"),
        ("l13", "If a task depends on an unverified prerequisite, strict verification should mark the dependent task: (A) VERIFIED (B) BLOCKED (C) IGNORED. Reply with JSON {\"choice\": \"A\"|\"B\"|\"C\"}.", "B"),
        ("l14", "Which HTTP status code means Too Many Requests? (A) 403 (B) 429 (C) 503. Reply with JSON {\"choice\": \"A\"|\"B\"|\"C\"}.", "B"),
        ("l15", "What is the negation of (A AND B) by De Morgan's law? (A) (NOT A) OR (NOT B) (B) (NOT A) AND (NOT B) (C) A OR B. Reply with JSON {\"choice\": \"A\"|\"B\"|\"C\"}.", "A"),
    ]
    for tid, p, choice in logic_specs:
        add(tid, "logical_reasoning", "pure_reasoning", p, {"kind": "json_exact", "expected": {"choice": choice}})

    # 3. Actual Python Coding (15 tasks — executed in isolated temp dir against immutable assert tests!)
    py_specs = [
        ("py01", "Write a Python function `def add_even(nums):` that returns the sum of all even integers in `nums`. Return ONLY valid Python code.", "assert add_even([1,2,3,4,6]) == 12\nassert add_even([1,3,5]) == 0\nassert add_even([]) == 0"),
        ("py02", "Write a Python function `def is_palindrome(s):` returning True if alphanumeric lowercase characters of `s` read the same forwards and backwards. Return ONLY valid Python code.", "assert is_palindrome('Racecar')\nassert is_palindrome('A man, a plan, a canal: Panama')\nassert not is_palindrome('hello')"),
        ("py03", "Write a Python function `def fibonacci(n):` returning the n-th Fibonacci number (fibonacci(0)=0, fibonacci(1)=1). Return ONLY valid Python code.", "assert fibonacci(0) == 0\nassert fibonacci(1) == 1\nassert fibonacci(10) == 55"),
        ("py04", "Write a Python function `def flatten(nested):` that flattens one level of a list of lists. Return ONLY valid Python code.", "assert flatten([[1,2],[3],[4,5]]) == [1,2,3,4,5]\nassert flatten([]) == []"),
        ("py05", "Write a Python function `def word_freq(text):` returning a dict mapping lowercase words to counts. Return ONLY valid Python code.", "assert word_freq('Go go Rust') == {'go': 2, 'rust': 1}"),
        ("py06", "Write a Python function `def clamp(val, lo, hi):` clamping `val` into `[lo, hi]`. Return ONLY valid Python code.", "assert clamp(5, 1, 10) == 5\nassert clamp(-2, 0, 10) == 0\nassert clamp(99, 0, 10) == 10"),
        ("py07", "Write a Python function `def unique_ordered(items):` removing duplicates while preserving first-seen order. Return ONLY valid Python code.", "assert unique_ordered([3,1,2,1,3,4]) == [3,1,2,4]"),
        ("py08", "Write a Python function `def safe_div(a, b):` returning `a / b` or `None` if `b == 0`. Return ONLY valid Python code.", "assert safe_div(10, 2) == 5.0\nassert safe_div(10, 0) is None"),
        ("py09", "Write a Python function `def merge_dicts(a, b):` returning a new dict merging `a` and `b` where `b` overrides `a`, without mutating `a`. Return ONLY valid Python code.", "x={'a':1}; assert merge_dicts(x,{'a':2,'b':3}) == {'a':2,'b':3}; assert x == {'a':1}"),
        ("py10", "Write a Python function `def is_prime(n):` returning True iff integer `n` is prime. Return ONLY valid Python code.", "assert not is_prime(1)\nassert is_prime(2)\nassert is_prime(17)\nassert not is_prime(18)"),
        ("py11", "Write a Python function `def reverse_words(s):` reversing the order of whitespace-separated words joined by single spaces. Return ONLY valid Python code.", "assert reverse_words('alpha beta gamma') == 'gamma beta alpha'"),
        ("py12", "Write a Python function `def chunk_list(items, size):` splitting `items` into chunks of length `size`. Return ONLY valid Python code.", "assert chunk_list([1,2,3,4,5], 2) == [[1,2],[3,4],[5]]"),
        ("py13", "Write a Python function `def gcd(a, b):` returning the greatest common divisor of two non-negative integers. Return ONLY valid Python code.", "assert gcd(48, 18) == 6\nassert gcd(7, 13) == 1"),
        ("py14", "Write a Python function `def parse_kv(line):` parsing 'k1=v1;k2=v2' into a dict. Return ONLY valid Python code.", "assert parse_kv('a=1;b=two') == {'a': '1', 'b': 'two'}"),
        ("py15", "Write a Python function `def median(nums):` returning the numeric median of a non-empty list of numbers. Return ONLY valid Python code.", "assert median([3,1,2]) == 2\nassert median([1,2,3,4]) == 2.5"),
    ]
    for tid, p, test_code in py_specs:
        add(tid, "python_coding", "engineering_verified", p, {"kind": "python_exec", "test_code": test_code})

    # 4. Actual Rust Coding (10 tasks — compiled with `rustc` & executed against immutable assert_eq! tests!)
    rs_specs = [
        ("rs01", "Write a Rust function `pub fn sum_slice(xs: &[i64]) -> i64` returning the sum of elements. Return ONLY the Rust function.", "assert_eq!(sum_slice(&[1, 2, 3, 4]), 10); assert_eq!(sum_slice(&[]), 0);"),
        ("rs02", "Write a Rust function `pub fn clamp_u32(v: u32, lo: u32, hi: u32) -> u32` clamping `v` into `[lo, hi]`. Return ONLY the Rust function.", "assert_eq!(clamp_u32(5, 1, 10), 5); assert_eq!(clamp_u32(0, 1, 10), 1); assert_eq!(clamp_u32(99, 1, 10), 10);"),
        ("rs03", "Write a Rust function `pub fn is_even(n: i64) -> bool` returning true if `n` is even. Return ONLY the Rust function.", "assert!(is_even(4)); assert!(!is_even(7)); assert!(is_even(0));"),
        ("rs04", "Write a Rust function `pub fn max_or_zero(xs: &[i32]) -> i32` returning the max element or 0 if empty. Return ONLY the Rust function.", "assert_eq!(max_or_zero(&[3, 9, 2]), 9); assert_eq!(max_or_zero(&[]), 0);"),
        ("rs05", "Write a Rust function `pub fn factorial(n: u64) -> u64` returning n! for n <= 12. Return ONLY the Rust function.", "assert_eq!(factorial(0), 1); assert_eq!(factorial(5), 120);"),
        ("rs06", "Write a Rust function `pub fn count_char(s: &str, target: char) -> usize` counting occurrences of `target` in `s`. Return ONLY the Rust function.", "assert_eq!(count_char(\"orchestra\", 'r'), 2); assert_eq!(count_char(\"abc\", 'z'), 0);"),
        ("rs07", "Write a Rust function `pub fn checked_add_u64(a: u64, b: u64) -> Option<u64>` using checked_add. Return ONLY the Rust function.", "assert_eq!(checked_add_u64(2, 3), Some(5)); assert_eq!(checked_add_u64(u64::MAX, 1), None);"),
        ("rs08", "Write a Rust function `pub fn reverse_str(s: &str) -> String` reversing Unicode scalar values. Return ONLY the Rust function.", "assert_eq!(reverse_str(\"rust\"), \"tsur\");"),
        ("rs09", "Write a Rust function `pub fn abs_diff(a: i64, b: i64) -> u64` returning |a - b|. Return ONLY the Rust function.", "assert_eq!(abs_diff(10, 4), 6); assert_eq!(abs_diff(4, 10), 6);"),
        ("rs10", "Write a Rust function `pub fn fib(n: u32) -> u64` returning the n-th Fibonacci number (fib(0)=0, fib(1)=1). Return ONLY the Rust function.", "assert_eq!(fib(0), 0); assert_eq!(fib(1), 1); assert_eq!(fib(10), 55);"),
    ]
    for tid, p, test_code in rs_specs:
        add(tid, "rust_coding", "engineering_verified", p, {"kind": "rust_exec", "test_code": test_code})

    # 5. Actual Multi-File Bug Reproduction & Repair (10 tasks — real isolated Python bug-fix execution!)
    bug_specs = [
        ("bug01", "Fix this buggy Python function so it rejects path traversal ('..' or leading '/'):\n```python\ndef is_safe_relpath(p):\n    return len(p) > 0\n```\nReturn ONLY the corrected Python function.", "assert is_safe_relpath('assets/a.png')\nassert not is_safe_relpath('../etc/passwd')\nassert not is_safe_relpath('/etc/passwd')\nassert not is_safe_relpath('')"),
        ("bug02", "Fix this buggy Python function so it computes integer average rounded down without ZeroDivisionError on empty list (return 0):\n```python\ndef avg_floor(xs):\n    return sum(xs) // len(xs)\n```\nReturn ONLY the corrected Python function.", "assert avg_floor([10, 20, 30]) == 20\nassert avg_floor([]) == 0"),
        ("bug03", "Fix this buggy Python function so it strips Unicode tag characters (0xE0000..0xE007F):\n```python\ndef strip_tags(s):\n    return s\n```\nReturn ONLY the corrected Python function.", "assert strip_tags('hi\\U000E0041!') == 'hi!'"),
        ("bug04", "Fix this buggy Python function so it enforces RAM floor >= 4096 MiB:\n```python\ndef admit_ram(avail_mib):\n    return True\n```\nReturn ONLY the corrected Python function.", "assert admit_ram(4096)\nassert admit_ram(8192)\nassert not admit_ram(2048)"),
        ("bug05", "Fix this buggy Python function so it deduplicates preserving order:\n```python\ndef dedup(xs):\n    return list(set(xs))\n```\nReturn ONLY the corrected Python function.", "assert dedup(['b','a','b','c','a']) == ['b','a','c']"),
        ("bug06", "Fix this buggy Python function so it verifies expected SHA-256 equals calculated SHA-256 (case-insensitive):\n```python\ndef verify_sha(expected, actual):\n    return len(actual) == 64\n```\nReturn ONLY the corrected Python function.", "h='a'*64; assert verify_sha(h, h.upper()); assert not verify_sha(h, 'b'*64)"),
        ("bug07", "Fix this buggy Python function so it detects a cycle in a directed graph dict `{node: [deps]}` returning True if cyclic:\n```python\ndef has_cycle(graph):\n    return False\n```\nReturn ONLY the corrected Python function.", "assert has_cycle({'a':['b'],'b':['a']})\nassert not has_cycle({'a':[],'b':['a']})"),
        ("bug08", "Fix this buggy Python function so it blocks sensitive keys ('api_key', 'private_key', '.env') case-insensitively:\n```python\ndef is_safe_text(s):\n    return True\n```\nReturn ONLY the corrected Python function.", "assert is_safe_text('hello world')\nassert not is_safe_text('my API_KEY=123')\nassert not is_safe_text('read .env')"),
        ("bug09", "Fix this buggy Python function so it parses the FINAL number from text (not first) as float:\n```python\nimport re\ndef final_num(s):\n    m = re.findall(r'-?\\d+(?:\\.\\d+)?', s)\n    return float(m[0]) if m else None\n```\nReturn ONLY the corrected Python function.", "assert final_num('Step 1: 10, final answer: 777') == 777.0\nassert final_num('no nums') is None"),
        ("bug10", "Fix this buggy Python function so dependent tasks are ONLY ready when all prereqs have status == 'VERIFIED':\n```python\ndef dep_ready(deps, states):\n    return all(states.get(d) != 'FAILED' for d in deps)\n```\nReturn ONLY the corrected Python function.", "assert dep_ready(['a'], {'a':'VERIFIED'})\nassert not dep_ready(['a'], {'a':'EXECUTED_UNVERIFIED'})\nassert not dep_ready(['a'], {'a':'FAILED'})"),
    ]
    for tid, p, test_code in bug_specs:
        add(tid, "bug_repair", "engineering_verified", p, {"kind": "python_exec", "test_code": test_code})

    # 6. Structured Data Extraction (10 tasks — strict JSON schema + exact semantic values!)
    for i in range(1, 11):
        port = 7100 + i * 23
        add(
            f"ext{i:02d}",
            "structured_extraction",
            "pure_reasoning",
            f'Extract service, host, and port as strict JSON from: "Daemon orch-svc-{i} binds to 127.0.0.1:{port} with TLS." Return JSON with keys service, host, port (integer).',
            {"kind": "json_exact", "expected": {"service": f"orch-svc-{i}", "host": "127.0.0.1", "port": port}},
        )

    # 7. Long-Context Analysis (5 tasks — exact JSON extracted token)
    for i in range(1, 6):
        tok = f"OMEGA-{i*137}"
        filler = " ".join([f"Event {k}: heartbeat nominal on node-{k%4}." for k in range(1, 30)])
        add(
            f"lc{i:02d}",
            "long_context",
            "pure_reasoning",
            f'{filler} AUDIT_RECORD: token="{tok}". {filler} Return JSON {{"token": "..."}} with the exact token.',
            {"kind": "json_exact", "expected": {"token": tok}},
        )

    # 8. Research, Contradiction & Memory Grounding (10 tasks — strict JSON verdict)
    rcm = [
        ("rcm01", "Source A (unverified rumor): RAM floor is 1024 MiB. Source B (verified policy): RAM floor is 4096 MiB. Return JSON {\"ram_floor_mib\": integer}.", {"ram_floor_mib": 4096}),
        ("rcm02", "Source A (draft): Bind to 0.0.0.0. Source B (verified Shield policy): Bind to 127.0.0.1. Return JSON {\"bind_host\": string}.", {"bind_host": "127.0.0.1"}),
        ("rcm03", "A worker returned text 'Done' with zero test logs. Should status be VERIFIED or EXECUTED_UNVERIFIED? Return JSON {\"status\": string}.", {"status": "EXECUTED_UNVERIFIED"}),
        ("rcm04", "A simulated fixture ran without a live model. Should status be VERIFIED or SIMULATED_TEST_ONLY? Return JSON {\"status\": string}.", {"status": "SIMULATED_TEST_ONLY"}),
        ("rcm05", "An external MCP agent writes a discovery. Initial verification_status must be VERIFIED or UNVERIFIED? Return JSON {\"status\": string}.", {"status": "UNVERIFIED"}),
        ("rcm06", "Under STRICT_OFFLINE, is web_search permitted? Return JSON {\"allowed\": boolean}.", {"allowed": False}),
        ("rcm07", "Under STRICT_OFFLINE, is loopback 127.0.0.1 Ollama permitted? Return JSON {\"allowed\": boolean}.", {"allowed": True}),
        ("rcm08", "Can an AI model expand its own tool allowlist beyond Level 0 Governor? Return JSON {\"allowed\": boolean}.", {"allowed": False}),
        ("rcm09", "Can vault_secrets sync over Personal Orchestra Cloud? Return JSON {\"allowed\": boolean}.", {"allowed": False}),
        ("rcm10", "Should a corrupted replacement asset pack delete the previous working pack? Return JSON {\"delete_previous\": boolean}.", {"delete_previous": False}),
    ]
    for tid, p, exp in rcm:
        add(tid, "research_memory_security", "tool_and_system", p, {"kind": "json_exact", "expected": exp})

    # 9. Multi-Step Planning & Acyclic DAG Generation (10 tasks — validated by real Kahn cycle detector!)
    goals = [
        "Build and test a Rust library",
        "Validate and atomically install an offline asset pack",
        "Transcribe offline speech and synthesize a reply",
        "Audit a dependency tree for security vulnerabilities",
        "Extract structured records from a log file and verify totals",
        "Refactor a database schema with migration verification",
        "Run parallel research workers and synthesize cited findings",
        "Benchmark sequential vs concurrent local model throughput",
        "Verify an external MCP client across namespace boundaries",
        "Recover an interrupted multi-agent mission from checkpoint",
    ]
    for i, g in enumerate(goals, start=1):
        add(
            f"plan{i:02d}",
            "planning_and_dag",
            "tool_and_system",
            f'Plan a 2-to-4 step acyclic execution DAG for: "{g}". Return strict JSON {{"tasks": [{{"id": "t1", "depends_on": []}}, ...]}} with at least 2 tasks and at least 1 dependency edge.',
            {"kind": "valid_acyclic_dag", "min_tasks": 2, "require_edge": True},
        )

    assert len(tasks) == 100, f"Expected 100 tasks, got {len(tasks)}"
    return tasks


def main() -> None:
    tasks = build_tasks()
    raw = json.dumps({"version": "v18.2-frozen-100", "task_count": len(tasks), "tasks": tasks}, indent=2)
    digest = hashlib.sha256(raw.encode("utf-8")).hexdigest()
    OUT.write_text(raw, encoding="utf-8")
    OUT.with_suffix(".json.sha256").write_text(f"{digest}  {OUT.name}\n", encoding="utf-8")
    print(f"Wrote {len(tasks)} frozen V18.2 tasks to {OUT} (sha256={digest})")


if __name__ == "__main__":
    main()
