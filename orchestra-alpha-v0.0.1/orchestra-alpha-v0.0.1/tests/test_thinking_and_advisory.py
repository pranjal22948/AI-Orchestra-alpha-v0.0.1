import json
import pathlib
import tempfile
import threading
import unittest
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import monitor
import orchestra


def _start_mock_server(responses):
    state = {"calls": 0, "payloads": []}

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_POST(self):
            length = int(self.headers.get("Content-Length", "0"))
            raw = self.rfile.read(length)
            state["payloads"].append(json.loads(raw.decode("utf-8")))
            idx = min(state["calls"], len(responses) - 1)
            state["calls"] += 1
            body = json.dumps(responses[idx]).encode("utf-8")
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    srv = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    th = threading.Thread(target=srv.serve_forever, daemon=True)
    th.start()
    return srv, th, state


class ThinkingAndAdvisoryTests(unittest.TestCase):
    def test_classify_response_all_states(self):
        self.assertEqual(
            orchestra.classify_response(
                {"choices": [{"finish_reason": "stop", "message": {"content": "Done.", "reasoning_content": "Step 1"}}]}
            )["state"],
            "completed",
        )
        self.assertEqual(
            orchestra.classify_response(
                {"choices": [{"finish_reason": "length", "message": {"content": "Partial", "reasoning_content": ""}}]}
            )["state"],
            "truncated",
        )
        self.assertEqual(
            orchestra.classify_response(
                {"choices": [{"finish_reason": "length", "message": {"content": "", "reasoning_content": "Thinking..."}}]}
            )["state"],
            "reasoning-only",
        )
        self.assertEqual(
            orchestra.classify_response(
                {"choices": [{"finish_reason": "stop", "message": {"content": "   \n\t ", "reasoning_content": ""}}]}
            )["state"],
            "empty",
        )
        self.assertEqual(
            orchestra.classify_response({"choices": [{"finish_reason": "stop", "message": {}}]})["state"],
            "failed",
        )
        self.assertEqual(
            orchestra.classify_response(
                {"choices": [{"finish_reason": "cancelled", "message": {"content": ""}}]}
            )["state"],
            "cancelled",
        )

    def test_thinking_only_retries_once_and_recovers(self):
        srv, th, state = _start_mock_server(
            [
                {"choices": [{"finish_reason": "length", "message": {"content": "", "reasoning_content": "Thinking only"}}], "usage": {}},
                {"choices": [{"finish_reason": "stop", "message": {"content": "Final answer.", "reasoning_content": "Short thought"}}], "usage": {}},
            ]
        )
        try:
            cfg = {
                "base_url": f"http://127.0.0.1:{srv.server_port}/v1",
                "slots": 4,
                "context_pool": 16384,
                "output": 256,
                "timeout": 10,
                "supports_reasoning_budget": False,
                "reasoning_budget": 128,
            }
            res = orchestra.request(cfg, "architect", "Review", "ctx", "", "local-main")
            self.assertEqual(res["response_state"], "completed")
            self.assertEqual(res["answer"], "Final answer.")
            self.assertEqual(res["reasoning"], "Short thought")
            self.assertEqual(res["retries"], 1)
            self.assertEqual(state["calls"], 2)
            self.assertNotIn("reasoning_budget", state["payloads"][0])
            self.assertEqual(state["payloads"][1]["max_tokens"], 512)
        finally:
            srv.shutdown()
            srv.server_close()
            th.join()

    def test_thinking_retry_exhaustion_and_whitespace_fail_honestly(self):
        srv, th, _ = _start_mock_server(
            [
                {"choices": [{"finish_reason": "length", "message": {"content": "", "reasoning_content": "Still thinking"}}]},
                {"choices": [{"finish_reason": "length", "message": {"content": "   ", "reasoning_content": "Still thinking"}}]},
            ]
        )
        try:
            cfg = {
                "base_url": f"http://127.0.0.1:{srv.server_port}/v1",
                "slots": 4,
                "context_pool": 16384,
                "output": 256,
                "timeout": 10,
                "supports_reasoning_budget": True,
                "reasoning_budget": 128,
            }
            with self.assertRaises(ValueError) as ctx:
                orchestra.request(cfg, "architect", "Review", "ctx", "", "local-main")
            self.assertIn("reasoning-only", str(ctx.exception))
        finally:
            srv.shutdown()
            srv.server_close()
            th.join()

    def test_monitor_advisory_endpoint_and_fields(self):
        with tempfile.TemporaryDirectory() as td:
            m = monitor.Monitor(pathlib.Path(td), 10)
            row = {
                "time": 1000.0,
                "sampled_at": 1000.0,
                "cpu": 10.0,
                "ram_used": 4000,
                "ram_total": 32768,
                "disk_free": 100.0,
                "host": {},
                "gpus": [],
                "temperatures": [],
                "power": [],
                "memory_pressure": {},
                "tasks": [],
                "activity": [{"run": "r1", "role": "architect", "status": "waiting", "updated": 1000.0}],
                "scheduler_summary": {"waiting": 1},
            }
            m.history.append(row)
            srv = ThreadingHTTPServer(("127.0.0.1", 0), monitor.handler(m))
            th = threading.Thread(target=srv.serve_forever, daemon=True)
            th.start()
            try:
                with urllib.request.urlopen(f"http://127.0.0.1:{srv.server_port}/api/advisory", timeout=5) as r:
                    adv = json.load(r)
                self.assertTrue(adv["read_only"])
                self.assertEqual(adv["hardware_mode"], "physical")
                self.assertIn("memory_budgets", adv)
                self.assertIn("kv_context_estimate", adv)
                self.assertIn("optimizer_recommendation", adv)
                self.assertIn("safety_warnings", adv)
            finally:
                srv.shutdown()
                srv.server_close()
                th.join()

    def test_truncated_response_blocks_downstream_dag_and_stores_partial(self):
        import sqlite3
        import subprocess
        from unittest import mock

        srv, th, state = _start_mock_server(
            [
                {"choices": [{"finish_reason": "length", "message": {"content": "Cut off answer", "reasoning_content": ""}}], "usage": {}},
                {"choices": [{"finish_reason": "length", "message": {"content": "Still cut off", "reasoning_content": ""}}], "usage": {}},
            ]
        )
        try:
            with tempfile.TemporaryDirectory() as td:
                tdp = pathlib.Path(td)
                repo = tdp / "repo"
                st = tdp / "state"
                repo.mkdir()
                (repo / "app.py").write_text("x = 1\n", encoding="utf-8")
                subprocess.run(["git", "init", "-q"], cwd=repo, check=True)
                subprocess.run(["git", "config", "user.email", "t@local"], cwd=repo, check=True)
                subprocess.run(["git", "config", "user.name", "T"], cwd=repo, check=True)
                subprocess.run(["git", "add", "."], cwd=repo, check=True)
                subprocess.run(["git", "commit", "-q", "-m", "init"], cwd=repo, check=True)
                cfg = {
                    "base_url": f"http://127.0.0.1:{srv.server_port}/v1",
                    "main": "local-main",
                    "deep": "local-main",
                    "slots": 4,
                    "context_pool": 16384,
                    "context_chars": 2000,
                    "output": 256,
                    "min_ram_mib": 1024,
                    "min_vram_mib": 512,
                    "max_temp": 85,
                    "timeout": 10,
                    "profiles": {"eco": 1, "gaming": 0},
                }
                fake_tel = {"ram": 32000, "vram": 8000, "temp": 55, "total": 32000, "psi": 0.0}
                with mock.patch.object(orchestra, "telemetry", return_value=fake_tel):
                    with self.assertRaises(RuntimeError):
                        orchestra.run(repo, "Review app", cfg, "eco", st)
                # Architect retried once (2 calls total); planner (downstream) was NEVER invoked!
                self.assertEqual(state["calls"], 2)
                db = sqlite3.connect(st / "state.db")
                try:
                    done_rows = db.execute("select role from results").fetchall()
                    partial_rows = db.execute("select role, payload from partial_results").fetchall()
                finally:
                    db.close()
                self.assertEqual(done_rows, [])
                self.assertEqual(len(partial_rows), 1)
                self.assertEqual(partial_rows[0][0], "architect")
                self.assertEqual(json.loads(partial_rows[0][1])["response_state"], "truncated")
        finally:
            srv.shutdown()
            srv.server_close()
            th.join()

    def test_quality_benchmark_mock(self):
        import benchmark_quality

        srv, th = benchmark_quality._start_mock_eval_server(delay_s=0.03)
        try:
            r1 = benchmark_quality.run_quality_benchmark(
                f"http://127.0.0.1:{srv.server_port}/v1", "local-main", 1, "mock"
            )
            r4 = benchmark_quality.run_quality_benchmark(
                f"http://127.0.0.1:{srv.server_port}/v1", "local-main", 4, "mock"
            )
            self.assertEqual(r1["workload_size"], 8)
            self.assertEqual(r4["workload_size"], 8)
            self.assertEqual(r1["observed_peak_concurrency"], 1)
            self.assertGreaterEqual(r4["observed_peak_concurrency"], 2)
            self.assertEqual(r4["completed_answer_rate"], 1.0)
            self.assertEqual(r4["correctness"], 1.0)
            self.assertIsNone(r4["peak_vram_mib"])
            self.assertIsNone(r4["energy_joules_per_correct_task"])
            with self.assertRaises(ValueError):
                benchmark_quality.run_quality_benchmark(
                    f"http://127.0.0.1:{srv.server_port}/v1", "local-main", 1, "physical-measured", {}
                )
        finally:
            srv.shutdown()
            srv.server_close()
            th.join()

        # Negative control: reasoning-only failure recorded honestly
        srv2, th2 = benchmark_quality._start_mock_eval_server(delay_s=0.0, fail_category="47 * 13")
        try:
            rf = benchmark_quality.run_quality_benchmark(
                f"http://127.0.0.1:{srv2.server_port}/v1", "local-main", 2, "mock"
            )
            self.assertLess(rf["completed_answer_rate"], 1.0)
            self.assertIsNotNone(rf["failed_latency_median_ms"])
        finally:
            srv2.shutdown()
            srv2.server_close()
            th2.join()


if __name__ == "__main__":
    unittest.main()
