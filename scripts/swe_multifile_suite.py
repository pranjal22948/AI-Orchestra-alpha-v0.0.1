# SPDX-License-Identifier: Apache-2.0
"""Generation XVIII Mission 12: Independent Multi-File Software Engineering Benchmark.

Covers multi-file Python projects and Rust single-file/crate defects across:
- dependency resolution & circular import/DAG defects
- concurrency & thread-safety defects
- algorithmic & resource-accounting defects
- configuration & security path-traversal defects
- performance regressions (O(n^2) -> O(n))

Hidden independent unit tests are ONLY executed inside isolated Bubblewrap runners
(never on the user's host).
"""
from __future__ import annotations

SWE_TASKS = [
    {
        "id": "swe_py_multifile_dep_01",
        "lang": "python",
        "category": "multi_file_dependency",
        "split": "dev",
        "files": {
            "scheduler/models.py": (
                "from dataclasses import dataclass, field\n"
                "from typing import List\n\n"
                "@dataclass\n"
                "class Job:\n"
                "    id: str\n"
                "    deps: List[str] = field(default_factory=list)\n"
                "    priority: int = 0\n"
            ),
            "scheduler/planner.py": (
                "from typing import List\n"
                "from .models import Job\n\n"
                "def plan_order(jobs: List[Job]) -> List[str]:\n"
                "    # BUG: sorts only by priority, ignoring deps and cycles!\n"
                "    return [j.id for j in sorted(jobs, key=lambda x: (-x.priority, x.id))]\n"
            ),
        },
        "target_file": "scheduler/planner.py",
        "prompt": (
            "You are given a two-file Python package (`scheduler/models.py` and `scheduler/planner.py`).\n"
            "`models.py` defines `Job(id: str, deps: List[str], priority: int)`.\n"
            "Fix `plan_order(jobs: List[Job]) -> List[str]` in `scheduler/planner.py` so that:\n"
            "1. Every job runs strictly after all its `deps`.\n"
            "2. Among currently ready jobs, pick highest `priority` first (tie-break by lexicographical `id`).\n"
            "3. Raise `ValueError('cycle')` if a dependency cycle exists or if a dep is missing.\n"
            "Return only Python code for `scheduler/planner.py`."
        ),
        "hidden_test": (
            "import pytest\n"
            "from scheduler.models import Job\n"
            "from scheduler.planner import plan_order\n"
            "jobs = [Job('c', ['a', 'b'], priority=10), Job('a', [], priority=1), Job('b', ['a'], priority=5)]\n"
            "assert plan_order(jobs) == ['a', 'b', 'c']\n"
            "jobs2 = [Job('x', [], priority=2), Job('y', [], priority=5), Job('z', [], priority=5)]\n"
            "assert plan_order(jobs2) == ['y', 'z', 'x']\n"
            "try:\n"
            "    plan_order([Job('a', ['b']), Job('b', ['a'])])\n"
            "    raise AssertionError('cycle not raised')\n"
            "except ValueError:\n"
            "    pass\n"
        ),
    },
    {
        "id": "swe_py_multifile_conc_02",
        "lang": "python",
        "category": "concurrency_defect",
        "split": "validation",
        "files": {
            "pool/budget.py": (
                "class VramBudget:\n"
                "    def __init__(self, cap_mib: int):\n"
                "        self.cap_mib = cap_mib\n"
                "        self.used_mib = 0\n"
            ),
            "pool/allocator.py": (
                "import threading\n"
                "from .budget import VramBudget\n\n"
                "class SafeAllocator:\n"
                "    def __init__(self, cap_mib: int):\n"
                "        self.budget = VramBudget(cap_mib)\n"
                "        self._lock = threading.Lock()\n\n"
                "    def try_reserve(self, mib: int) -> bool:\n"
                "        # BUG: check-then-act is not protected by self._lock and allows negative mib!\n"
                "        if self.budget.used_mib + mib <= self.budget.cap_mib:\n"
                "            self.budget.used_mib += mib\n"
                "            return True\n"
                "        return False\n\n"
                "    def release(self, mib: int) -> None:\n"
                "        self.budget.used_mib -= mib\n"
            ),
        },
        "target_file": "pool/allocator.py",
        "prompt": (
            "Fix `SafeAllocator` in `pool/allocator.py` (`from .budget import VramBudget`).\n"
            "Requirements:\n"
            "1. Thread-safe `try_reserve(mib: int) -> bool` using `self._lock`; reject `mib <= 0` (return False).\n"
            "2. Thread-safe `release(mib: int) -> None` that ignores `mib <= 0` and never lets `used_mib` drop below 0.\n"
            "3. Never allow `used_mib` to exceed `cap_mib` under concurrent threads.\n"
            "Return only Python code for `pool/allocator.py`."
        ),
        "hidden_test": (
            "import threading\n"
            "from pool.allocator import SafeAllocator\n"
            "alloc = SafeAllocator(1000)\n"
            "assert alloc.try_reserve(-10) is False\n"
            "assert alloc.try_reserve(0) is False\n"
            "ok_count = 0\n"
            "lk = threading.Lock()\n"
            "def worker():\n"
            "    nonlocal_c = 0\n"
            "    for _ in range(50):\n"
            "        if alloc.try_reserve(100):\n"
            "            nonlocal_c += 1\n"
            "    with lk:\n"
            "        nonlocal ok_count\n"
            "        ok_count += nonlocal_c\n"
            "threads = [threading.Thread(target=worker) for _ in range(8)]\n"
            "for t in threads: t.start()\n"
            "for t in threads: t.join()\n"
            "assert ok_count == 10\n"
            "assert alloc.budget.used_mib == 1000\n"
            "alloc.release(5000)\n"
            "assert alloc.budget.used_mib == 0\n"
        ),
    },
    {
        "id": "swe_py_multifile_perf_03",
        "lang": "python",
        "category": "performance_regression",
        "split": "held_out",
        "files": {
            "telemetry/window.py": (
                "def sliding_max_temp(samples: list[int], k: int) -> list[int]:\n"
                "    # BUG: O(n*k) slow scan and fails for k <= 0 or k > len(samples)\n"
                "    return [max(samples[i:i+k]) for i in range(len(samples) - k + 1)]\n"
            ),
        },
        "target_file": "telemetry/window.py",
        "prompt": (
            "Fix `sliding_max_temp(samples: list[int], k: int) -> list[int]` in `telemetry/window.py`.\n"
            "Requirements:\n"
            "1. O(n) time complexity using `collections.deque` (must handle n=100_000, k=10_000 in < 0.5s).\n"
            "2. Return `[]` if `k <= 0` or `not samples` or `k > len(samples)`.\n"
            "Return only Python code for `telemetry/window.py`."
        ),
        "hidden_test": (
            "import time\n"
            "from telemetry.window import sliding_max_temp\n"
            "assert sliding_max_temp([60, 65, 62, 70, 68], 3) == [65, 70, 70]\n"
            "assert sliding_max_temp([], 3) == []\n"
            "assert sliding_max_temp([1, 2], 5) == []\n"
            "assert sliding_max_temp([1, 2], 0) == []\n"
            "t0 = time.perf_counter()\n"
            "res = sliding_max_temp(list(range(100000)), 10000)\n"
            "dt = time.perf_counter() - t0\n"
            "assert len(res) == 90001 and res[0] == 9999 and res[-1] == 99999\n"
            "assert dt < 0.5, f'too slow: {dt:.3f}s'\n"
        ),
    },
    {
        "id": "swe_py_multifile_cfg_04",
        "lang": "python",
        "category": "config_security",
        "split": "held_out",
        "files": {
            "cfg/loader.py": (
                "from pathlib import Path\n\n"
                "def resolve_sandbox_path(root_dir: str, rel_path: str) -> str | None:\n"
                "    # BUG: naive join allows ../ escape and absolute paths!\n"
                "    return str(Path(root_dir) / rel_path)\n"
            ),
        },
        "target_file": "cfg/loader.py",
        "prompt": (
            "Fix `resolve_sandbox_path(root_dir: str, rel_path: str) -> str | None` in `cfg/loader.py`.\n"
            "Requirements:\n"
            "1. Reject absolute `rel_path` (including Windows/POSIX leading slashes) and null bytes.\n"
            "2. Resolve `root_dir` and `(Path(root_dir) / rel_path)` and return the resolved string ONLY if it is strictly inside or equal to resolved `root_dir`; otherwise return `None`.\n"
            "Return only Python code for `cfg/loader.py`."
        ),
        "hidden_test": (
            "from pathlib import Path\n"
            "from cfg.loader import resolve_sandbox_path\n"
            "r = resolve_sandbox_path('/tmp/base', 'models/qwen.gguf')\n"
            "assert r is not None and r.endswith('models/qwen.gguf')\n"
            "assert resolve_sandbox_path('/tmp/base', '../etc/passwd') is None\n"
            "assert resolve_sandbox_path('/tmp/base', '/etc/passwd') is None\n"
            "assert resolve_sandbox_path('/tmp/base', 'a/../../outside') is None\n"
            "assert resolve_sandbox_path('/tmp/base', 'bad\\x00name') is None\n"
        ),
    },
    {
        "id": "swe_rs_algo_05",
        "lang": "rust",
        "category": "rust_algorithm_memory",
        "split": "dev",
        "files": {
            "src/lib.rs": (
                "pub fn admit_hybrid_layers(layers: &[u64], gpu_budget: u64, ram_budget: u64) -> Option<(usize, usize)> {\n"
                "    // BUG: overflows on large u64 and counts MiB instead of layer count!\n"
                "    let mut g = 0u64;\n"
                "    for &l in layers { g += l; }\n"
                "    if g <= gpu_budget { Some((layers.len(), 0)) } else { None }\n"
                "}\n"
            ),
        },
        "target_file": "src/lib.rs",
        "prompt": (
            "Fix the Rust function `pub fn admit_hybrid_layers(layers: &[u64], gpu_budget: u64, ram_budget: u64) -> Option<(usize, usize)>`.\n"
            "Requirements:\n"
            "1. Greedily place a contiguous prefix of `layers` onto GPU while cumulative GPU MiB <= `gpu_budget` (using `checked_add`).\n"
            "2. Place all remaining layers into CPU RAM if their sum (using `checked_add`) <= `ram_budget`; otherwise return `None`.\n"
            "3. Return `Some((gpu_layer_count, cpu_layer_count))`, or `None` on overflow or insufficient budget.\n"
            "Return only Rust code."
        ),
        "hidden_test": (
            "#[test]\n"
            "fn test_admit() {\n"
            "    assert_eq!(admit_hybrid_layers(&[100, 100, 100, 100], 250, 200), Some((2, 2)));\n"
            "    assert_eq!(admit_hybrid_layers(&[100, 100, 100, 100], 250, 150), None);\n"
            "    assert_eq!(admit_hybrid_layers(&[u64::MAX, 1], u64::MAX, u64::MAX), Some((1, 1)));\n"
            "    assert_eq!(admit_hybrid_layers(&[u64::MAX, 1, 1], 0, u64::MAX), None);\n"
            "    assert_eq!(admit_hybrid_layers(&[], 0, 0), Some((0, 0)));\n"
            "}\n"
        ),
    },
    {
        "id": "swe_rs_conc_06",
        "lang": "rust",
        "category": "rust_concurrency_checkpoint",
        "split": "held_out",
        "files": {
            "src/lib.rs": (
                "pub fn can_satisfy_dependency(state: &str, finish_reason: &str, content: &str) -> bool {\n"
                "    // BUG: accepts truncated ('length') and empty responses!\n"
                "    state == \"completed\"\n"
                "}\n"
            ),
        },
        "target_file": "src/lib.rs",
        "prompt": (
            "Fix the Rust function `pub fn can_satisfy_dependency(state: &str, finish_reason: &str, content: &str) -> bool`.\n"
            "Requirements:\n"
            "1. Return `true` ONLY when `state == \"completed\"`, `finish_reason == \"stop\"` (or `\"end_turn\"`), and `!content.trim().is_empty()`.\n"
            "2. Reject truncated (`\"length\"`), cancelled, failed, reasoning-only, or whitespace-only responses.\n"
            "Return only Rust code."
        ),
        "hidden_test": (
            "#[test]\n"
            "fn test_dep() {\n"
            "    assert!(can_satisfy_dependency(\"completed\", \"stop\", \"ok\"));\n"
            "    assert!(can_satisfy_dependency(\"completed\", \"end_turn\", \"result\"));\n"
            "    assert!(!can_satisfy_dependency(\"completed\", \"length\", \"cut\"));\n"
            "    assert!(!can_satisfy_dependency(\"completed\", \"stop\", \"   \"));\n"
            "    assert!(!can_satisfy_dependency(\"partial\", \"stop\", \"ok\"));\n"
            "}\n"
        ),
    },
]
