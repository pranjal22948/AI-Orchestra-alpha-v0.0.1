"""Generation III (Mission 54): 512-Task Deterministic Evaluation Suite (320 dev + 96 val + 96 held-out)."""
import json
import random
import unittest

ROLES = [
    "architect", "backend", "frontend", "database", "security-auditor",
    "performance", "qa-tester", "devops", "docs", "reviewer",
    "debugger", "planner", "researcher", "ml-engineer", "systems", "integrator",
]


def build_512_suite(seed: int = 3003) -> list[dict]:
    rng = random.Random(seed)
    tasks = []
    for i in range(512):
        role = ROLES[i % 16]
        split = "dev" if i < 320 else ("val" if i < 416 else "held-out")
        mod = i % 4
        if mod == 0:
            a, b = rng.randint(10, 99), rng.randint(2, 25)
            tasks.append({"id": f"G3-{i:03d}", "role": role, "split": split, "stage1_solvable": True, "prompt": f"Compute {a} * {b}", "expected": str(a * b)})
        elif mod == 1:
            layers = rng.choice([32, 40, 48, 64])
            mib = rng.choice([250, 300, 310])
            cap = rng.choice([12288, 14336, 14848])
            tasks.append({"id": f"G3-{i:03d}", "role": role, "split": split, "stage1_solvable": False, "prompt": f"[{role}] Max GPU layers: {layers}L @ {mib} MiB + 2048 MiB <= {cap} MiB", "expected": str(min(layers, (cap - 2048) // mib))})
        elif mod == 2:
            t1, t2, t3 = rng.randint(5, 30), rng.randint(5, 30), rng.randint(5, 25)
            tasks.append({"id": f"G3-{i:03d}", "role": role, "split": split, "stage1_solvable": False, "prompt": f"[{role}] DAG critical path max({t1},{t2})+{t3}", "expected": str(max(t1, t2) + t3)})
        else:
            obj = {"id": i, "role": role, "gen": 3, "shared_model": True}
            js = json.dumps(obj, separators=(",", ":"))
            tasks.append({"id": f"G3-{i:03d}", "role": role, "split": split, "stage1_solvable": False, "prompt": f"[{role}] Emit JSON: {js}", "expected": js})
    return tasks


class TestGen3Suite512(unittest.TestCase):
    def test_512_tasks_splits_roles_and_reproducibility(self):
        s = build_512_suite()
        self.assertEqual(len(s), 512)
        self.assertEqual(sum(1 for t in s if t["split"] == "dev"), 320)
        self.assertEqual(sum(1 for t in s if t["split"] == "val"), 96)
        self.assertEqual(sum(1 for t in s if t["split"] == "held-out"), 96)
        self.assertEqual(len({t["role"] for t in s}), 16)
        self.assertEqual(sum(1 for t in s if t["stage1_solvable"]), 128)
        self.assertEqual(s, build_512_suite())


if __name__ == "__main__":
    unittest.main()
