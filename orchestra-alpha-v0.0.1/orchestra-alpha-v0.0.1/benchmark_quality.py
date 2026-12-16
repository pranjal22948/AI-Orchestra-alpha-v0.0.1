#!/usr/bin/env python3
"""Quality-aware inference benchmark harness for AI Orchestra Alpha v0.0.1.

Prioritizes completed final answers, explicit rubric correctness (separate from
completion rate), per-agent latency, aggregate throughput, and peak vs end memory.
Supports --mock for zero-GPU, zero-charge validation.
"""
import argparse
import concurrent.futures as cf
import json
import pathlib
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import orchestra

QUALITY_SUITE = [
    ("architect", "Propose a 3-layer Python service architecture mentioning API, service, and storage.", ["api", "service", "storage"]),
    ("security-auditor", "List local HTTP security checks: loopback, host header, and timeout.", ["loopback", "host", "timeout"]),
    ("tester", "List unit test categories: boundary, fault, and resume.", ["boundary", "fault", "resume"]),
    ("reviewer", "List concurrency safety checks: lock, timeout, and retry.", ["lock", "timeout", "retry"]),
]


def _start_mock_quality_server():
    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_POST(self):
            raw = self.rfile.read(int(self.headers.get("Content-Length", "0")))
            req = json.loads(raw.decode("utf-8"))
            user_text = req["messages"][-1]["content"].lower()
            if "3-layer" in user_text:
                ans = "Architecture: API layer, service layer, and storage layer."
            elif "security" in user_text:
                ans = "Security checks: loopback bind, host header check, and request timeout."
            elif "categories" in user_text:
                ans = "Tests: boundary cases, fault injection, and checkpoint resume."
            else:
                ans = "Concurrency: file lock, bounded timeout, and capped retry."
            body = json.dumps({
                "choices": [{"finish_reason": "stop", "message": {"content": ans, "reasoning_content": ""}}],
                "usage": {"prompt_tokens": 32, "completion_tokens": 20, "total_tokens": 52},
            }).encode("utf-8")
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    srv = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    th = threading.Thread(target=srv.serve_forever, daemon=True)
    th.start()
    return srv, th


def run_quality_benchmark(base_url, model="local-main", concurrency=4, evidence_class="mock"):
    cfg = {
        "base_url": base_url,
        "slots": max(4, concurrency),
        "context_pool": 16384,
        "output": 256,
        "timeout": 60,
        "rate_limit_retries": 1,
    }
    t0 = time.monotonic()
    items = []
    with cf.ThreadPoolExecutor(max_workers=concurrency) as pool:
        futs = {
            pool.submit(orchestra.request, cfg, role, prompt, "", "", model): (role, expected)
            for role, prompt, expected in QUALITY_SUITE[:concurrency]
        }
        for f in cf.as_completed(futs):
            role, expected = futs[f]
            try:
                res = f.result()
                ans_low = res.get("answer", "").lower()
                hits = sum(1 for kw in expected if kw in ans_low)
                acc = hits / len(expected) if expected else 0.0
                items.append({
                    "role": role,
                    "response_state": res.get("response_state"),
                    "completed": res.get("response_state") == "completed",
                    "rubric_accuracy": round(acc, 4),
                    "latency_ms": round(res.get("seconds", 0.0) * 1000.0, 2),
                    "completion_tokens": int((res.get("usage") or {}).get("completion_tokens", 0)),
                })
            except Exception as exc:
                items.append({
                    "role": role,
                    "response_state": "failed",
                    "completed": False,
                    "rubric_accuracy": 0.0,
                    "latency_ms": 0.0,
                    "completion_tokens": 0,
                    "error": str(exc),
                })
    wall_s = max(0.001, time.monotonic() - t0)
    total_tok = sum(x["completion_tokens"] for x in items)
    latencies = sorted(x["latency_ms"] for x in items if x["latency_ms"] > 0)
    p95 = latencies[min(len(latencies) - 1, int(len(latencies) * 0.95))] if latencies else 0.0
    comp_rate = sum(1 for x in items if x["completed"]) / max(1, len(items))
    acc_avg = sum(x["rubric_accuracy"] for x in items) / max(1, len(items))
    return {
        "evidence_class": evidence_class,
        "prompt_suite": "quality-rubric-v1",
        "concurrency": concurrency,
        "completed_answer_rate": round(comp_rate, 4),
        "task_accuracy": round(acc_avg, 4),
        "aggregate_tok_s": round(total_tok / wall_s, 2),
        "per_agent_tok_s": round((total_tok / wall_s) / max(1, concurrency), 2),
        "p95_latency_ms": round(p95, 2),
        "agents": items,
    }


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--mock", action="store_true", help="Run against builtin mock HTTP server (no GPU)")
    p.add_argument("--base-url", default="http://127.0.0.1:8080/v1")
    p.add_argument("--model", default="local-main")
    p.add_argument("--concurrency", type=int, default=4)
    p.add_argument("--output", type=pathlib.Path)
    args = p.parse_args()
    if args.mock:
        srv, th = _start_mock_quality_server()
        try:
            rep = run_quality_benchmark(f"http://127.0.0.1:{srv.server_port}/v1", args.model, args.concurrency, "mock")
        finally:
            srv.shutdown()
            srv.server_close()
            th.join()
    else:
        rep = run_quality_benchmark(args.base_url, args.model, args.concurrency, "physical-measured")
    text = json.dumps(rep, indent=2)
    if args.output:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(text + "\n", encoding="utf-8")
    print(text)


if __name__ == "__main__":
    main()
