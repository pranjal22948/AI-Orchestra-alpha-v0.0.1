import json
import pathlib
import subprocess
import sys
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent


class TestV002Features(unittest.TestCase):
    def test_rtx5080_target_profiles_valid(self):
        expected = [
            "a100-40g-constrained-to-rtx5080.json",
            "l4-24g-constrained-to-rtx5080-14_5g.json",
            "rtx5080-laptop-physical.json",
            "rtx5080-linux-headless.json",
            "rtx5080-windows-native.json",
        ]
        for name in expected:
            p = ROOT / "config" / "hardware-profiles" / name
            self.assertTrue(p.is_file(), f"Missing profile {name}")
            d = json.loads(p.read_text(encoding="utf-8"))
            self.assertEqual(d["total_vram_mib"], 16384)
            self.assertLessEqual(d["usable_vram_budget_mib"], 14848)
            self.assertEqual(
                d["usable_vram_budget_mib"] + d["gpu_safety_reserve_mib"],
                d["total_vram_mib"],
            )
            self.assertEqual(
                d["orchestration_ram_budget_mib"] + d["os_ram_reserve_mib"],
                d["total_ram_mib"],
            )

    def test_install_ps1_dry_run_and_uninstall_dry_run(self):
        if sys.platform != "win32":
            self.skipTest("Windows PowerShell installer check")
        r1 = subprocess.run(
            ["powershell", "-ExecutionPolicy", "Bypass", "-File", str(ROOT / "install.ps1"), "-DryRun", "-Mode", "prebuilt"],
            capture_output=True,
            text=True,
            check=True,
        )
        self.assertIn("No large models downloaded without authorization", r1.stdout)
        r2 = subprocess.run(
            ["powershell", "-ExecutionPolicy", "Bypass", "-File", str(ROOT / "install.ps1"), "-Uninstall", "-DryRun"],
            capture_output=True,
            text=True,
            check=True,
        )
        self.assertIn("[dry-run]", r2.stdout)

    def test_integrations_doc_present_and_local_first(self):
        doc = (ROOT / "INTEGRATIONS.md").read_text(encoding="utf-8")
        for kw in ("llama-swap", "OpenCode", "127.0.0.1", "local-first"):
            self.assertIn(kw, doc)


if __name__ == "__main__":
    unittest.main()
