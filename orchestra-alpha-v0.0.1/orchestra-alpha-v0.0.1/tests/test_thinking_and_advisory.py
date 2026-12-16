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


if __name__ == "__main__":
    unittest.main()
