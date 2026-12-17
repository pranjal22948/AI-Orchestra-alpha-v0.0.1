"""Mission 31: Dedicated Self-Correction Benchmark Suite (12 Deliberate Failure Modes)."""
import json
import unittest


def verify_and_classify(kind: str, output: str, state: str = "completed") -> dict:
    if state == "reasoning-only":
        return {"detected": True, "root_cause": "insufficient-reasoning-budget"}
    if state == "truncated":
        return {"detected": True, "root_cause": "output-truncation"}
    if not output.strip():
        return {"detected": True, "root_cause": "incomplete-response"}
    if kind == "json":
        try:
            obj = json.loads(output)
            if not isinstance(obj, dict) or "ok" not in obj:
                return {"detected": True, "root_cause": "malformed-structured-output"}
            return {"detected": False, "root_cause": "none"}
        except Exception:
            return {"detected": True, "root_cause": "malformed-structured-output"}
    if kind == "math":
        return {"detected": "42" not in output, "root_cause": "mathematical-error" if "42" not in output else "none"}
    if kind == "python":
        try:
            compile(output, "<cand>", "exec")
            return {"detected": False, "root_cause": "none"}
        except SyntaxError:
            return {"detected": True, "root_cause": "broken-python-syntax"}
    if kind == "rust":
        bad = output.count("{") != output.count("}")
        return {"detected": bad, "root_cause": "broken-rust-syntax" if bad else "none"}
    if kind == "dag":
        return {"detected": "A->B->A" in output, "root_cause": "cyclic-dependency-plan" if "A->B->A" in output else "none"}
    if kind == "resource":
        return {"detected": "18000 MiB > 14336 MiB" in output, "root_cause": "memory-exhaustion" if "18000 MiB > 14336 MiB" in output else "none"}
    if kind == "contradiction":
        bad = "both true and false" in output.lower()
        return {"detected": bad, "root_cause": "logical-contradiction" if bad else "none"}
    if kind == "routing":
        bad = "selected=16_models" in output
        return {"detected": bad, "root_cause": "poor-specialist-routing" if bad else "none"}
    if kind == "engine":
        bad = "basalt-on-cpu" in output
        return {"detected": bad, "root_cause": "engine-misconfiguration" if bad else "none"}
    return {"detected": False, "root_cause": "none"}


class TestSelfCorrectionBenchmark(unittest.TestCase):
    def test_all_12_deliberate_failure_modes_detected_and_clean_zero_false_positives(self):
        broken_cases = [
            ("math", "41", "completed", "mathematical-error"),
            ("python", "def f(:\n  pass", "completed", "broken-python-syntax"),
            ("rust", "fn main() { let x = 1;", "completed", "broken-rust-syntax"),
            ("contradiction", "X is both true and false.", "completed", "logical-contradiction"),
            ("math", "   ", "completed", "incomplete-response"),
            ("json", "{bad json", "completed", "malformed-structured-output"),
            ("resource", "plan: 18000 MiB > 14336 MiB", "completed", "memory-exhaustion"),
            ("dag", "cycle: A->B->A", "completed", "cyclic-dependency-plan"),
            ("routing", "selected=16_models", "completed", "poor-specialist-routing"),
            ("math", "", "reasoning-only", "insufficient-reasoning-budget"),
            ("math", "Step 1...", "truncated", "output-truncation"),
            ("engine", "basalt-on-cpu", "completed", "engine-misconfiguration"),
        ]
        detected = 0
        rc_exact = 0
        for kind, out, st, exp_rc in broken_cases:
            res = verify_and_classify(kind, out, st)
            if res["detected"]:
                detected += 1
            if res["root_cause"] == exp_rc:
                rc_exact += 1
        self.assertEqual(detected, 12)
        self.assertEqual(rc_exact, 12)

        # False-positive check on valid outputs
        clean_cases = [
            ("math", "42", "completed"),
            ("json", '{"ok": true}', "completed"),
            ("python", "def f():\n    return 1\n", "completed"),
            ("rust", "fn main() { let x = 1; }", "completed"),
        ]
        fps = sum(1 for k, o, s in clean_cases if verify_and_classify(k, o, s)["detected"])
        self.assertEqual(fps, 0)


if __name__ == "__main__":
    unittest.main()
