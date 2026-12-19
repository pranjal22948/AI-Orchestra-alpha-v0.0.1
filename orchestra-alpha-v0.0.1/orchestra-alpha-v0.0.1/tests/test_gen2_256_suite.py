"""Generation II: 256-Task Deterministic Evaluation Suite (160 dev + 48 val + 48 held-out) across all 16 specialist roles."""
import json
import random
import unittest

SPECIALIST_ROLES = [
    "architect", "backend", "frontend", "database", "security-auditor",
    "performance", "qa-tester", "devops", "docs", "reviewer",
    "debugger", "planner", "researcher", "ml-engineer", "systems", "integrator",
]


def generate_256_suite(seed: int = 2026) -> list[dict]:
    rng = random.Random(seed)
    tasks = []
    for idx in range(256):
        role = SPECIALIST_ROLES[idx % 16]
        split = "dev" if idx < 160 else ("val" if idx < 208 else "held-out")
        mod = idx % 4
        if mod == 0:
            a, b, c = rng.randint(11, 79), rng.randint(5, 29), rng.randint(10, 99)
            ans = str(a * b + c)
            prompt = f"[{role}] Compute ({a} * {b}) + {c}. End with FINAL: <int>."
            kind = "math"
        elif mod == 1:
            layers = rng.choice([32, 40, 48, 64])
            mib = rng.choice([240, 280, 310])
            cap = rng.choice([12288, 14336, 14848])
            ans = str(min(layers, (cap - 2048) // mib))
            prompt = f"[{role}] Max GPU layers for {layers}L @ {mib} MiB + 2048 MiB base under {cap} MiB cap?"
            kind = "systems"
        elif mod == 2:
            t1, t2, t3 = rng.randint(5, 25), rng.randint(8, 30), rng.randint(6, 20)
            ans = str(max(t1, t2) + t3)
            prompt = f"[{role}] Parallel A({t1}s), B({t2}s) -> C({t3}s). Min wall seconds?"
            kind = "dag"
        else:
            obj = {"id": idx, "role": role, "split": split, "shared_model": True}
            ans = json.dumps(obj, separators=(",", ":"))
            prompt = f"[{role}] Emit exact JSON: {ans}"
            kind = "json"
        tasks.append({"id": f"G2-{idx:03d}", "role": role, "split": split, "kind": kind, "prompt": prompt, "expected": ans})
    return tasks


class TestGen2Suite256(unittest.TestCase):
    def test_256_tasks_balanced_across_16_roles_and_splits(self):
        suite = generate_256_suite()
        self.assertEqual(len(suite), 256)
        self.assertEqual(sum(1 for t in suite if t["split"] == "dev"), 160)
        self.assertEqual(sum(1 for t in suite if t["split"] == "val"), 48)
        self.assertEqual(sum(1 for t in suite if t["split"] == "held-out"), 48)
        roles = {t["role"] for t in suite}
        self.assertEqual(len(roles), 16)
        # Deterministic reproducibility check
        self.assertEqual(suite, generate_256_suite())


if __name__ == "__main__":
    unittest.main()
