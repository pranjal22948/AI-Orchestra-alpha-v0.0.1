import json
import pathlib
import random
import socket
import sqlite3
import subprocess
import tempfile
import threading
import time
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from unittest import mock

import model_recommend
import orchestra


def _init_git_fixture(repo: pathlib.Path):
    repo.mkdir(parents=True, exist_ok=True)
    (repo / "app.py").write_text("def add(a, b): return a + b\n", encoding="utf-8")
    subprocess.run(["git", "init", "-q"], cwd=repo, check=True)
    subprocess.run(["git", "config", "user.email", "t@local"], cwd=repo, check=True)
    subprocess.run(["git", "config", "user.name", "T"], cwd=repo, check=True)
    subprocess.run(["git", "add", "."], cwd=repo, check=True)
    subprocess.run(["git", "commit", "-q", "-m", "init"], cwd=repo, check=True)


def _base_cfg(port: int):
    return {
        "base_url": f"http://127.0.0.1:{port}/v1",
        "main": "local-main",
        "deep": "local-main",
        "slots": 4,
        "context_pool": 16384,
        "context_chars": 2000,
        "output": 256,
        "min_ram_mib": 4096,
        "min_vram_mib": 512,
        "max_temp": 85,
        "timeout": 2,
        "rate_limit_retries": 1,
        "thinking_retries": 0,
        "profiles": {"eco": 1, "balanced": 2, "performance": 4, "gaming": 0},
    }


class FaultInjectionAndPropertyTests(unittest.TestCase):
    def test_fault_abrupt_server_crash_and_malformed_json(self):
        # 1. Abrupt socket close (server crash mid-request)
        sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        sock.bind(("127.0.0.1", 0))
        sock.listen(4)
        port = sock.getsockname()[1]

        def crash_accept():
            try:
                conn, _ = sock.accept()
                conn.recv(1024)
                conn.close()
            except OSError:
                pass

        th = threading.Thread(target=crash_accept, daemon=True)
        th.start()
        try:
            with self.assertRaises(Exception):
                orchestra.request(_base_cfg(port), "architect", "Review", "ctx", "", "local-main")
        finally:
            sock.close()
            th.join(timeout=2)

        # 2. Malformed JSON response body
        class BadJsonHandler(BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def do_POST(self):
                self.rfile.read(int(self.headers.get("Content-Length", "0")))
                body = b"{not-valid-json"
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

        srv = ThreadingHTTPServer(("127.0.0.1", 0), BadJsonHandler)
        th2 = threading.Thread(target=srv.serve_forever, daemon=True)
        th2.start()
        try:
            with self.assertRaises(Exception):
                orchestra.request(_base_cfg(srv.server_port), "architect", "Review", "ctx", "", "local-main")
        finally:
            srv.shutdown()
            srv.server_close()
            th2.join()

    def test_fault_sudden_ram_pressure_and_thermal_fluctuations(self):
        cfg = _base_cfg(8080)
        # Rapid thermal oscillation: safe -> critical -> safe -> critical
        seq = [
            {"ram": 32000, "vram": 8000, "temp": 60, "total": 64000, "psi": 0.0},
            {"ram": 32000, "vram": 8000, "temp": 86, "total": 64000, "psi": 0.0},
            {"ram": 2048, "vram": 8000, "temp": 60, "total": 64000, "psi": 0.0},
            {"ram": 32000, "vram": 256, "temp": 60, "total": 64000, "psi": 0.0},
            {"ram": 32000, "vram": 8000, "temp": 60, "total": 64000, "psi": 12.0},
        ]
        self.assertEqual(orchestra.limit(cfg, "performance", seq[0]), 4)
        self.assertEqual(orchestra.limit(cfg, "performance", seq[1]), 0)
        self.assertEqual(orchestra.limit(cfg, "performance", seq[2]), 0)
        self.assertLessEqual(orchestra.limit(cfg, "performance", seq[3]), 1)
        self.assertEqual(orchestra.limit(cfg, "performance", seq[4]), 0)

    def test_fault_concurrent_orchestration_lock_prevents_overlap(self):
        with tempfile.TemporaryDirectory() as td:
            st = pathlib.Path(td) / "state"
            st.mkdir()
            with orchestra.run_lock(st):
                with self.assertRaises(RuntimeError):
                    with orchestra.run_lock(st):
                        pass

    def test_fault_storage_exhaustion_blocks_model_download(self):
        hw = model_recommend.scenario("legion-32")
        hw["disk_free_gib"] = 2.0
        rec = model_recommend.recommend(hw)
        for cand in rec["candidates"]:
            self.assertFalse(cand["new_download_storage_ok"])

    def test_fault_sqlite_corrupted_checkpoint_never_satisfies_dag(self):
        with tempfile.TemporaryDirectory() as td:
            tdp = pathlib.Path(td)
            repo = tdp / "repo"
            st = tdp / "state"
            st.mkdir()
            _init_git_fixture(repo)
            db = sqlite3.connect(st / "state.db")
            db.execute("create table results(run text, role text, payload text, primary key(run, role))")
            db.execute("insert into results values ('fake', 'architect', '{broken-json')")
            db.commit()
            db.close()
            # Ensure corrupted/incomplete payload is never accepted as completed
            self.assertFalse(orchestra.is_valid_completed_checkpoint({"response_state": "truncated", "answer": "x"}))
            self.assertFalse(orchestra.is_valid_completed_checkpoint({"response_state": "reasoning-only", "reasoning": "x"}))
            self.assertFalse(orchestra.is_valid_completed_checkpoint({"response_state": "cancelled"}))
            self.assertTrue(orchestra.is_valid_completed_checkpoint({"response_state": "completed", "answer": "ok"}))

    def test_property_seeded_resource_limits_and_response_classification(self):
        rng = random.Random(20261216)
        cfg = _base_cfg(8080)
        for _ in range(200):
            total = rng.randint(4096, 131072)
            ram = rng.randint(0, total)
            vram = None if rng.random() < 0.25 else rng.randint(0, 24576)
            temp = None if vram is None else rng.randint(30, 105)
            psi = round(rng.uniform(0.0, 15.0), 2)
            tel = {"ram": ram, "vram": vram, "temp": temp, "total": total, "psi": psi}
            lim = orchestra.limit(cfg, "performance", tel)
            self.assertGreaterEqual(lim, 0)
            self.assertLessEqual(lim, cfg["slots"])
            if ram < cfg["min_ram_mib"] or psi > 5.0:
                self.assertEqual(lim, 0)
            if temp is not None and temp >= cfg["max_temp"]:
                self.assertEqual(lim, 0)
            if vram is not None and vram < cfg["min_vram_mib"]:
                self.assertLessEqual(lim, 1)

        # Unknown/missing responses must never classify as completed
        for bad in (
            {},
            {"choices": []},
            {"choices": [{"finish_reason": "length", "message": {"content": "partial"}}]},
            {"choices": [{"finish_reason": "length", "message": {"content": "", "reasoning_content": "thought"}}]},
            {"choices": [{"finish_reason": "stop", "message": {"content": "   "}}]},
            {"choices": [{"finish_reason": "cancelled", "message": {"content": "ok"}}]},
        ):
            self.assertNotEqual(orchestra.classify_response(bad)["state"], "completed")


if __name__ == "__main__":
    unittest.main()
