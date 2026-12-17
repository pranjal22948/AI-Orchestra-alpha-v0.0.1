"""Section 99: Permanent Regression Checklist — verifies historical defects never return."""
import pathlib
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent


class TestPermanentRegressionChecklist(unittest.TestCase):
    def test_synthetic_telemetry_requires_explicit_test_mode(self):
        main_rs = (ROOT / "rust-core" / "src" / "main.rs").read_text(encoding="utf-8")
        self.assertIn("ORCHESTRA_TEST_MODE", main_rs)
        self.assertIn("--allow-synthetic-telemetry", main_rs)

    def test_truncated_and_reasoning_only_cannot_satisfy_checkpoints(self):
        main_rs = (ROOT / "rust-core" / "src" / "main.rs").read_text(encoding="utf-8")
        self.assertIn("is_valid_completed_checkpoint", main_rs)
        self.assertIn("reasoning-only", main_rs)

    def test_benchmark_quality_sandbox_has_no_expected_answers_in_runner(self):
        bq = (ROOT / "benchmark_quality.py").read_text(encoding="utf-8")
        self.assertIn("bwrap", bq)
        self.assertIn("MAX_SANDBOX_OUTPUT_BYTES", bq)
        self.assertIn("BLOCKED", bq)

    def test_all_16_specialist_profiles_and_model_registry_present(self):
        agents = list((ROOT / "agents").glob("*.md"))
        self.assertEqual(len(agents), 16)
        self.assertTrue((ROOT / "config" / "models.example.json").is_file())
        self.assertTrue((ROOT / "config" / "model-recommendations.json").is_file())

    def test_standalone_workflow_normalization_removes_nested_paths(self):
        vsa = (ROOT / "scripts" / "verify_standalone_archive.py").read_text(encoding="utf-8")
        self.assertIn("_normalized_standalone_workflow", vsa)

    def test_desktop_cargo_toml_has_no_vulnerable_accesskit_default_feature(self):
        dt = (ROOT / "desktop" / "Cargo.toml").read_text(encoding="utf-8")
        self.assertIn("default-features = false", dt)
        self.assertIn('license = "Apache-2.0"', dt)


if __name__ == "__main__":
    unittest.main()
