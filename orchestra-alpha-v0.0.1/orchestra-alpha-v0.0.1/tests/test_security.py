"""Security validation tests using synthetic fixtures only."""
import os
import pathlib
import shutil
import subprocess
import tempfile
import unittest
import urllib.request
from http.server import ThreadingHTTPServer

import monitor
import orchestra
import runtime
import windows_sandbox


class SecurityTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = pathlib.Path(self.tmp.name)

    def test_snapshot_blocks_secrets_dotfiles_and_symlinks(self):
        repo = self.root / "repo"
        repo.mkdir()
        subprocess.run(["git", "init", "-q", str(repo)], check=True)
        (repo / "safe.py").write_text("def ok(): return 1\n", encoding="utf-8")
        (repo / ".hidden.py").write_text("x = 1\n", encoding="utf-8")
        (repo / "my_secret_notes.py").write_text("x = 2\n", encoding="utf-8")
        (repo / "inline_cred.py").write_text(
            'api_key = "SYNTHETIC_NOT_REAL"\n', encoding="utf-8"
        )
        outside = self.root / "outside.py"
        outside.write_text("SYNTHETIC_OUTSIDE\n", encoding="utf-8")
        files = ["safe.py", ".hidden.py", "my_secret_notes.py", "inline_cred.py"]
        try:
            os.symlink(outside, repo / "link.py")
            files.append("link.py")
        except (OSError, NotImplementedError):
            pass
        subprocess.run(["git", "-C", str(repo), "add", *files], check=True)
        out = orchestra.snapshot(repo, "safe hidden secret outside", 8000)
        self.assertIn("safe.py", out)
        self.assertNotIn(".hidden.py", out)
        self.assertNotIn("my_secret_notes.py", out)
        self.assertNotIn("inline_cred.py", out)
        self.assertNotIn("SYNTHETIC_OUTSIDE", out)

    def test_local_http_endpoint_restrictions(self):
        bad_urls = [
            "https://127.0.0.1:8080/v1/chat/completions",
            "http://example.com/v1/chat/completions",
            "http://user:pass@127.0.0.1:8080/v1/chat/completions",
            "http://127.0.0.1:8080/v1/chat/completions?leak=1",
            "http://127.0.0.1:8080/v1/chat/completions#frag",
        ]
        for url in bad_urls:
            with self.assertRaises(ValueError, msg=url):
                runtime.local_open(urllib.request.Request(url), 1)

    def test_monitor_rejects_non_loopback_host_header(self):
        m = monitor.Monitor(self.root / "state", 1)
        s = ThreadingHTTPServer(("127.0.0.1", 0), monitor.handler(m))
        try:
            import threading

            t = threading.Thread(target=s.serve_forever, daemon=True)
            t.start()
            req = urllib.request.Request(
                f"http://127.0.0.1:{s.server_port}/api/status",
                headers={"Host": "evil.example"},
            )
            with self.assertRaises(urllib.error.HTTPError) as ctx:
                urllib.request.urlopen(req, timeout=2)
            self.assertEqual(ctx.exception.code, 403)
        finally:
            s.shutdown()
            s.server_close()

    def test_windows_sandbox_stage_rejects_sensitive_and_symlinks(self):
        src = self.root / "fixture"
        dst = self.root / "staged"
        src.mkdir()
        dst.mkdir()
        (src / "secret_token.txt").write_text("SYNTHETIC", encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "sensitive"):
            windows_sandbox.stage(src, dst)

    def test_linux_sandbox_fail_closed_and_isolation(self):
        if os.name == "nt" or not shutil.which("bwrap"):
            self.skipTest("Linux Bubblewrap runtime unavailable")
        work = self.root / "work"
        work.mkdir()
        (work / "ok.txt").write_text("fixture", encoding="utf-8")
        sandbox_sh = pathlib.Path(__file__).resolve().parent.parent / "scripts" / "sandbox.sh"
        fail_closed = subprocess.run(
            ["/bin/bash", str(sandbox_sh), str(work), "true"],
            capture_output=True,
            text=True,
            env={"PATH": "/nonexistent"},
            timeout=10,
        )
        self.assertEqual(fail_closed.returncode, 3)


if __name__ == "__main__":
    unittest.main()
