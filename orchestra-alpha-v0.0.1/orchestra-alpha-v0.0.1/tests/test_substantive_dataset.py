# SPDX-License-Identifier: Apache-2.0
"""Regression tests for the 96-task substantive multi-domain benchmark dataset."""

import json
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import substantive_benchmark_suite as sbs  # noqa: E402


class TestSubstantiveDataset(unittest.TestCase):
    def test_counts_disjoint_splits_and_domain_balance(self):
        tasks = sbs.build_substantive_dataset()
        self.assertEqual(len(tasks), 96)

        ids = [t["id"] for t in tasks]
        self.assertEqual(len(ids), len(set(ids)), "Task IDs must be unique")

        prompts_by_split = {s: set() for s in sbs.SPLITS}
        counts_by_split = {s: 0 for s in sbs.SPLITS}
        domains_by_split = {s: set() for s in sbs.SPLITS}

        for t in tasks:
            s = t["split"]
            counts_by_split[s] += 1
            prompts_by_split[s].add(t["prompt"])
            domains_by_split[s].add(t["domain"])
            self.assertTrue(t["requires_llm"])

        for s in sbs.SPLITS:
            self.assertEqual(counts_by_split[s], 32, f"Split {s} must have 32 tasks")
            self.assertEqual(len(domains_by_split[s]), 8, f"Split {s} must cover all 8 domains")

        # Strict zero-overlap between dev, validation, and held_out
        self.assertEqual(len(prompts_by_split["dev"] & prompts_by_split["validation"]), 0)
        self.assertEqual(len(prompts_by_split["dev"] & prompts_by_split["held_out"]), 0)
        self.assertEqual(len(prompts_by_split["validation"] & prompts_by_split["held_out"]), 0)

    def test_long_context_tasks_exceed_2000_chars(self):
        tasks = [t for t in sbs.build_substantive_dataset() if t["domain"] == "long_context"]
        self.assertEqual(len(tasks), 12)
        for t in tasks:
            self.assertGreaterEqual(len(t["prompt"]), 2000)

    def test_verifiers_positive_and_negative(self):
        tasks = {t["id"]: t for t in sbs.build_substantive_dataset()}

        # Exact JSON
        self.assertTrue(sbs.verify_response(tasks["json_01"], json.dumps(tasks["json_01"]["expected"])))
        self.assertFalse(sbs.verify_response(tasks["json_01"], '{"engine":"llama.cpp","gpu_layers":43}'))

        # Exact number (GPU engineering)
        self.assertTrue(sbs.verify_response(tasks["gpu_01"], "The remaining VRAM is 11264"))
        self.assertFalse(sbs.verify_response(tasks["gpu_01"], "11260"))
        self.assertTrue(sbs.verify_response(tasks["gpu_12"], "0.01"))

        # Exact token (long-context)
        self.assertTrue(sbs.verify_response(tasks["lc_09"], "KV-9920"))
        self.assertFalse(sbs.verify_response(tasks["lc_09"], "MEM-3319"))

        # Keywords (Rust / Security)
        self.assertTrue(sbs.verify_response(tasks["rust_01"], "Circular wait on the mutex causes a deadlock."))
        self.assertFalse(sbs.verify_response(tasks["rust_01"], "It runs slightly slower."))

    def test_manifest_deterministic_sha256(self):
        m1 = sbs.dataset_manifest()
        m2 = sbs.dataset_manifest()
        self.assertEqual(m1, m2)
        self.assertEqual(m1["total_tasks"], 96)
        for s in sbs.SPLITS:
            self.assertEqual(len(m1["splits"][s]["sha256"]), 64)


if __name__ == "__main__":
    unittest.main()
