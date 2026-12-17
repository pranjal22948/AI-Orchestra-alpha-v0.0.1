"""Lifecycle, fault-tolerance, integration, and monitoring reliability tests."""
import json
import os
import pathlib
import sqlite3
import subprocess
import sys
import tempfile
import threading
import time
import unittest
import urllib.request
from contextlib import closing, contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from unittest.mock import patch

import adaptive
import monitor
import orchestra
from mock_inference import Handler
from runtime import run_lock


@contextmanager
def http_server(handler_cls):
    s = ThreadingHTTPServer(("127.0.0.1", 0), handler_cls)
    s.fail = False
    s.delay = 0
    s.calls = []
    s.rate_limit_calls = 0
    s.guard = threading.Lock()
    t = threading.Thread(target=s.serve_forever, daemon=True)
    t.start()
    try:
        yield s
    finally:
        s.shutdown()
        s.server_close()
        t.join()


class RateLimitHandler(Handler):
    def do_POST(self):
        with self.server.guard:
            self.server.calls.append(time.monotonic())
            n = len(self.server.calls)
        if n <= 2:
            self.send_response(429)
            self.send_header("Retry-After", "0")
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        super().do_POST()


class HealthHandler(BaseHTTPRequestHandler):
    def do_GET(self):
        code = 503 if getattr(self.server, "unhealthy", False) else 200
        body = b"ok" if code == 200 else b"fail"
        self.send_response(code)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *args):
        pass


class LifecycleAndFaultTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = pathlib.Path(self.tmp.name)
        self.repo = self.root / "repo"
        self.repo.mkdir()
        self.state = self.root / "state"
        subprocess.run(["git", "init", "-q", str(self.repo)], check=True)
        (self.repo / "unicode_sample.py").write_text(
            'msg = "héllo café 世界"\n', encoding="utf-8"
        )
        subprocess.run(
            ["git", "-C", str(self.repo), "add", "unicode_sample.py"], check=True
        )
        self.c = orchestra.settings()
        self.c.update(slots=2, context_pool=16384, timeout=2)
        self.c["profiles"]["balanced"] = 2
        self.telemetry = patch(
            "orchestra.telemetry",
            return_value=dict(total=32000, ram=24000, vram=8000, temp=50, psi=0),
        )
        self.telemetry.start()
        self.addCleanup(self.telemetry.stop)

    def test_run_lock_accepts_str_and_path(self):
        lock_dir = self.root / "lockdir"
        with run_lock(str(lock_dir)):
            with self.assertRaises(RuntimeError):
                with run_lock(lock_dir):
                    pass

    def test_unicode_snapshot_and_trailing_slash_endpoint(self):
        snap = orchestra.snapshot(str(self.repo), "café 世界", 6000)
        self.assertIn("héllo café 世界", snap)
        with http_server(Handler) as s:
            self.c["base_url"] = f"http://127.0.0.1:{s.server_port}/v1/"
            res = orchestra.run(
                self.repo, "review unicode", self.c, "balanced", self.state
            )
            self.assertEqual(len(res), len(orchestra.DAG))

    def test_http_429_retry_and_recovery(self):
        with http_server(RateLimitHandler) as s:
            self.c["base_url"] = f"http://127.0.0.1:{s.server_port}/v1"
            self.c["rate_limit_retries"] = 3
            res = orchestra.run(
                self.repo, "rate limit test", self.c, "balanced", self.state
            )
            self.assertEqual(len(res), len(orchestra.DAG))
            self.assertGreaterEqual(len(s.calls), len(orchestra.DAG) + 2)

    def test_corrupted_checkpoint_row_is_recovered(self):
        with http_server(Handler) as s:
            self.c["base_url"] = f"http://127.0.0.1:{s.server_port}/v1"
            res = orchestra.run(
                self.repo, "corrupt row", self.c, "balanced", self.state
            )
            self.assertEqual(len(res), len(orchestra.DAG))
        with closing(sqlite3.connect(self.state / "state.db")) as db:
            db.execute(
                "update results set payload=? where role=?",
                ("{not-valid-json", "docs"),
            )
            db.commit()
        with http_server(Handler) as s:
            self.c["base_url"] = f"http://127.0.0.1:{s.server_port}/v1"
            res = orchestra.run(
                self.repo, "corrupt row", self.c, "balanced", self.state, resume=True
            )
            self.assertEqual(len(res), len(orchestra.DAG))
            self.assertIn("MOCK ONLY", res["docs"]["text"])

    def test_gaming_profile_and_unavailable_gpu_fallback(self):
        with self.assertRaisesRegex(RuntimeError, "Gaming profile"):
            orchestra.run(self.repo, "gaming", self.c, "gaming", self.state)
        self.assertEqual(
            orchestra.limit(
                self.c,
                "balanced",
                dict(total=32000, ram=24000, vram=None, temp=None, psi=0),
            ),
            1,
        )
        self.assertEqual(
            orchestra.limit(
                self.c,
                "balanced",
                dict(total=32000, ram=24000, vram=8000, temp=self.c["max_temp"], psi=0),
            ),
            0,
        )

    def test_supervise_bounded_restart_and_loop_protection(self):
        # Disposable Python child exits with code 1 immediately; max_restarts=2 must stop loop.
        script = [sys.executable, "-c", "import sys; sys.exit(1)"]
        with patch("adaptive.memory", return_value=dict(total=32000, available=24000, swap_used=0, psi_full=0, swap_out=0)), \
             patch("host.physical_free_gib", return_value=20.0), \
             patch("orchestra.telemetry", return_value=dict(total=32000, ram=24000, vram=8000, temp=50, psi=0)), \
             patch("adaptive.ROOT", self.root):
            with self.assertRaisesRegex(RuntimeError, "restart loop"):
                adaptive.supervise(
                    script,
                    reserve=4096,
                    cpu=True,
                    max_restarts=2,
                    restart_window=30,
                    poll_interval=0.05,
                )

    def test_supervise_health_check_restarts_unhealthy_child(self):
        with http_server(HealthHandler) as h:
            h.unhealthy = False
            url = f"http://127.0.0.1:{h.server_port}/health"

            def flip_health():
                time.sleep(0.15)
                h.unhealthy = True

            t = threading.Thread(target=flip_health, daemon=True)
            t.start()
            script = [sys.executable, "-c", "import time; time.sleep(10)"]
            with patch("adaptive.memory", return_value=dict(total=32000, available=24000, swap_used=0, psi_full=0, swap_out=0)), \
                 patch("host.physical_free_gib", return_value=20.0), \
                 patch("orchestra.telemetry", return_value=dict(total=32000, ram=24000, vram=8000, temp=50, psi=0)), \
                 patch("adaptive.ROOT", self.root):
                with self.assertRaisesRegex(RuntimeError, "restart loop"):
                    adaptive.supervise(
                        script,
                        reserve=4096,
                        cpu=True,
                        health_url=url,
                        max_restarts=1,
                        restart_window=30,
                        poll_interval=0.05,
                        health_failures=2,
                        shutdown_timeout=2,
                        health_grace_polls=2,
                    )
            t.join(timeout=2)

    def test_monitor_freshness_corrupt_db_and_bounded_history(self):
        self.state.mkdir(parents=True, exist_ok=True)
        with closing(sqlite3.connect(self.state / "state.db")) as db:
            db.execute("create table results (run text, role text, payload text)")
            db.execute("insert into results values ('run1','architect','{bad_json')")
            db.execute(
                "insert into results values ('run1','planner',?)",
                (json.dumps({"seconds": 0.2, "usage": {}}),),
            )
            db.execute(
                "create table activity (run text, role text, status text, updated real)"
            )
            db.execute(
                "insert into activity values ('run1','planner','completed',?)",
                (time.time(),),
            )
            db.commit()
        parsed_tasks = monitor.tasks(self.state)
        self.assertEqual(len(parsed_tasks), 1)
        self.assertEqual(parsed_tasks[0]["role"], "planner")
        m = monitor.Monitor(self.state, 1)
        prev = monitor.cpu()
        with patch("monitor.host_live", return_value={}), \
             patch("monitor.gpu", return_value=[]), \
             patch("monitor.physical_free_gib", return_value=20.0):
            for _ in range(320):
                row, prev = monitor.sample(self.state, prev)
                m.history.append(row)
        self.assertEqual(len(m.history), 300)
        payload = m.payload()
        self.assertIn("telemetry_age_seconds", payload)
        self.assertIn("sampled_at", payload["history"][-1])
        self.assertEqual(payload["history"][-1]["scheduler_summary"].get("completed"), 1)


if __name__ == "__main__":
    unittest.main()
