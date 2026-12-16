#!/usr/bin/env python3
"""Reproducible quality-aware inference evaluation framework for AI Orchestra Alpha v0.0.1.

Evaluates identical 8-task workloads across concurrency levels (1, 2, 4, 6, 8),
measuring observed peak concurrency, completed-answer rate, deterministic rubric
correctness (including sandboxed code verification), instruction adherence,
latency distributions (median/p95, success vs failure), throughput, and honest
hardware telemetry (never fabricating unavailable sensors).
"""
import argparse
import concurrent.futures as cf
import json
import pathlib
import re
import statistics
import subprocess
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import host
import orchestra

PROMPT_SUITE_ID = "quality-eval-8task-v2"


def _eval_arithmetic(ans):
    ok = bool(re.search(r"\b700\b", ans))
    return (1.0 if ok else 0.0), (1.0 if len(ans.strip().splitlines()) <= 2 else 0.0)


def _eval_json(ans):
    try:
        obj = json.loads(ans.strip())
        ok = (
            isinstance(obj, dict)
            and obj.get("status") == "ok"
            and isinstance(obj.get("slots"), int)
            and isinstance(obj.get("mode"), str)
        )
        return (1.0 if ok else 0.0), 1.0
    except ValueError:
        return 0.0, 0.0


def _eval_instruction(ans):
    lines = [l for l in ans.strip().splitlines() if l.strip()]
    adhere = len(lines) == 2 and all(l.lstrip().startswith("-") for l in lines) and "guaranteed" not in ans.lower()
    return (1.0 if adhere else 0.0), (1.0 if adhere else 0.0)


def _eval_code_sandboxed(ans):
    m = re.search(r"def\s+fib\s*\([^)]*\):.*", ans, re.S)
    if not m:
        return 0.0, 0.0
    code = m.group(0).split("```")[0]
    harness = (
        code
        + "\nassert fib(0) == 0 and fib(1) == 1 and fib(6) == 8 and fib(10) == 55\nprint('PASS')\n"
    )
    try:
        r = subprocess.run(
            [sys.executable, "-I", "-S", "-c", harness],
            capture_output=True,
            text=True,
            timeout=2,
            env={},
        )
        ok = r.returncode == 0 and r.stdout.strip() == "PASS"
        return (1.0 if ok else 0.0), 1.0
    except (OSError, subprocess.SubprocessError):
        return 0.0, 0.0


def _eval_dependency(ans):
    low = ans.lower()
    pos = [low.find(x) for x in ("architect", "planner", "backend", "tester")]
    ok = all(p >= 0 for p in pos) and pos == sorted(pos)
    return (1.0 if ok else 0.0), 1.0


def _eval_technical(ans):
    low = ans.lower()
    hits = sum(1 for k in ("kv", "vram", "ram") if k in low)
    return round(hits / 3.0, 4), (1.0 if hits >= 2 else 0.0)


def _eval_security(ans):
    low = ans.lower()
    hits = sum(1 for k in ("loopback", "host", "timeout") if k in low)
    return round(hits / 3.0, 4), (1.0 if hits >= 2 else 0.0)


def _eval_specialist(ans):
    low = ans.lower()
    hits = sum(1 for k in ("checkpoint", "resume", "partial") if k in low)
    return round(hits / 3.0, 4), (1.0 if hits >= 2 else 0.0)


WORKLOAD_8 = [
    ("arithmetic", "researcher", "Compute (47 * 13) + 89. Reply with only the integer.", _eval_arithmetic),
    ("structured_json", "backend", 'Return strict JSON only: {"status":"ok","slots":4,"mode":"hybrid"}', _eval_json),
    ("instruction_following", "docs", "Write exactly 2 bullet lines starting with '-' about RAM reserves. Never use the word guaranteed.", _eval_instruction),
    ("code_generation", "backend", "Write a pure Python function def fib(n): returning the nth Fibonacci number.", _eval_code_sandboxed),
    ("dependency_reasoning", "planner", "Order these dependent roles from first to last: tester, architect, backend, planner.", _eval_dependency),
    ("technical_analysis", "performance", "Explain in 2 sentences how KV cache interacts with hybrid VRAM and RAM offload.", _eval_technical),
    ("specialist_security", "security-auditor", "List 3 local HTTP API checks: loopback bind, host header validation, and timeout.", _eval_security),
    ("specialist_recovery", "reviewer", "Explain how checkpoint, partial results, and resume preserve DAG safety.", _eval_specialist),
]


def _start_mock_eval_server(delay_s=0.02, fail_category=None):
    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_POST(self):
            raw = self.rfile.read(int(self.headers.get("Content-Length", "0")))
            req = json.loads(raw.decode("utf-8"))
            u = req["messages"][-1]["content"]
            if delay_s > 0:
                time.sleep(delay_s)
            if fail_category and fail_category in u.lower():
                body = json.dumps({
                    "choices": [{"finish_reason": "length", "message": {"content": "", "reasoning_content": "Thinking only..."}}],
                    "usage": {"prompt_tokens": 24, "completion_tokens": 64, "reasoning_tokens": 64, "total_tokens": 88},
                }).encode("utf-8")
            elif "47 * 13" in u:
                body = _ok_resp("700", 8)
            elif "strict JSON" in u:
                body = _ok_resp('{"status":"ok","slots":4,"mode":"hybrid"}', 16)
            elif "exactly 2 bullet" in u:
                body = _ok_resp("- Keep OS RAM reserve protected.\n- Scale down before swap pressure rises.", 18)
            elif "def fib(n)" in u:
                body = _ok_resp("def fib(n):\n    a, b = 0, 1\n    for _ in range(n):\n        a, b = b, a + b\n    return a", 28)
            elif "dependent roles" in u:
                body = _ok_resp("architect -> planner -> backend -> tester", 10)
            elif "KV cache" in u:
                body = _ok_resp("KV cache stays in VRAM while routed experts spill to RAM.", 16)
            elif "local HTTP API" in u:
                body = _ok_resp("Check loopback binding, strict host header validation, and request timeout.", 16)
            else:
                body = _ok_resp("Completed tasks save to checkpoint results, incomplete stay in partial results for resume.", 18)
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    srv = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    th = threading.Thread(target=srv.serve_forever, daemon=True)
    th.start()
    return srv, th


def _ok_resp(text, comp_tok):
    return json.dumps({
        "choices": [{"finish_reason": "stop", "message": {"content": text, "reasoning_content": ""}}],
        "usage": {"prompt_tokens": 24, "completion_tokens": comp_tok, "total_tokens": 24 + comp_tok},
    }).encode("utf-8")


def _percentile(vals, pct):
    if not vals:
        return None
    s = sorted(vals)
    idx = min(len(s) - 1, max(0, int(round((len(s) - 1) * pct))))
    return round(s[idx], 2)


def validate_provenance(evidence_class, provenance):
    if evidence_class == "physical-measured":
        for k in ("hardware_key", "model_sha256", "engine_version"):
            v = (provenance or {}).get(k, "")
            if not isinstance(v, str) or not v.strip() or v.strip().lower() in ("unknown", "unspecified"):
                raise ValueError(f"physical-measured benchmark requires explicit provenance field: {k}")
        sha = provenance["model_sha256"].strip()
        if len(sha) != 64 or not all(c in "0123456789abcdefABCDEF" for c in sha):
            raise ValueError("physical-measured benchmark requires valid 64-hex model_sha256")


def run_quality_benchmark(base_url, model="local-main", concurrency=4, evidence_class="mock", provenance=None):
    validate_provenance(evidence_class, provenance)
    cfg = {
        "base_url": base_url,
        "slots": max(8, concurrency),
        "context_pool": 32768,
        "output": 256,
        "timeout": 60,
        "rate_limit_retries": 1,
        "thinking_retries": 0,
    }
    lock = threading.Lock()
    active = {"cur": 0, "peak": 0}
    total_ram, avail_start = host.memory_mib()
    peak_ram_used = max(0, total_ram - avail_start)

    def run_one(item):
        cat, role, prompt, evaluator = item
        with lock:
            active["cur"] += 1
            if active["cur"] > active["peak"]:
                active["peak"] = active["cur"]
        t0 = time.monotonic()
        try:
            res = orchestra.request(cfg, role, prompt, "", "", model)
            lat_ms = round((time.monotonic() - t0) * 1000.0, 2)
            corr, adh = evaluator(res.get("answer", ""))
            usage = res.get("usage") or {}
            comp_tok = usage.get("completion_tokens")
            reason_tok = usage.get("reasoning_tokens")
            return {
                "category": cat,
                "role": role,
                "response_state": res.get("response_state"),
                "completed": res.get("response_state") == "completed",
                "correctness": corr,
                "instruction_adherence": adh,
                "latency_ms": lat_ms,
                "ttft_ms": None,
                "reasoning_tokens": reason_tok if isinstance(reason_tok, int) else None,
                "final_answer_tokens": comp_tok if isinstance(comp_tok, int) else None,
            }
        except Exception as exc:
            lat_ms = round((time.monotonic() - t0) * 1000.0, 2)
            partial = getattr(exc, "partial", None) or {}
            return {
                "category": cat,
                "role": role,
                "response_state": partial.get("response_state", "failed"),
                "completed": False,
                "correctness": 0.0,
                "instruction_adherence": 0.0,
                "latency_ms": lat_ms,
                "ttft_ms": None,
                "reasoning_tokens": None,
                "final_answer_tokens": None,
                "error": str(exc),
            }
        finally:
            with lock:
                active["cur"] -= 1

    t_wave0 = time.monotonic()
    with cf.ThreadPoolExecutor(max_workers=concurrency) as pool:
        results = list(pool.map(run_one, WORKLOAD_8))
    wall_s = max(0.001, time.monotonic() - t_wave0)
    _, avail_end = host.memory_mib()
    end_ram_used = max(0, total_ram - avail_end)
    peak_ram_used = max(peak_ram_used, end_ram_used)

    all_lat = [r["latency_ms"] for r in results]
    ok_lat = [r["latency_ms"] for r in results if r["completed"]]
    fail_lat = [r["latency_ms"] for r in results if not r["completed"]]
    total_final_tok = sum(r["final_answer_tokens"] or 0 for r in results)
    comp_rate = sum(1 for r in results if r["completed"]) / len(results)
    corr_avg = sum(r["correctness"] for r in results) / len(results)
    adh_avg = sum(r["instruction_adherence"] for r in results) / len(results)

    return {
        "evidence_class": evidence_class,
        "prompt_suite": PROMPT_SUITE_ID,
        "workload_size": len(WORKLOAD_8),
        "requested_concurrency": concurrency,
        "observed_peak_concurrency": active["peak"],
        "provenance": provenance or {"scope": "mock-harness"},
        "completed_answer_rate": round(comp_rate, 4),
        "correctness": round(corr_avg, 4),
        "task_accuracy": round(corr_avg, 4),
        "instruction_adherence": round(adh_avg, 4),
        "ttft_ms": None,
        "latency_median_ms": round(statistics.median(all_lat), 2) if all_lat else None,
        "latency_p95_ms": _percentile(all_lat, 0.95),
        "successful_latency_median_ms": round(statistics.median(ok_lat), 2) if ok_lat else None,
        "failed_latency_median_ms": round(statistics.median(fail_lat), 2) if fail_lat else None,
        "aggregate_tok_s": round(total_final_tok / wall_s, 2),
        "per_request_tok_s": round((total_final_tok / wall_s) / max(1, active["peak"]), 2),
        "wall_seconds": round(wall_s, 3),
        "peak_ram_mib": peak_ram_used,
        "end_ram_mib": end_ram_used,
        "peak_vram_mib": None,
        "gpu_temp_c": None,
        "energy_joules_per_correct_task": None,
        "tasks": results,
    }


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--mock", action="store_true", help="Run against builtin mock HTTP server (no GPU)")
    p.add_argument("--base-url", default="http://127.0.0.1:8080/v1")
    p.add_argument("--model", default="local-main")
    p.add_argument("--concurrency-sweep", type=int, nargs="+", default=[1, 2, 4, 6, 8])
    p.add_argument("--output", type=pathlib.Path)
    args = p.parse_args()
    runs = []
    if args.mock:
        srv, th = _start_mock_eval_server(delay_s=0.02)
        try:
            for c in args.concurrency_sweep:
                runs.append(run_quality_benchmark(f"http://127.0.0.1:{srv.server_port}/v1", args.model, c, "mock"))
        finally:
            srv.shutdown()
            srv.server_close()
            th.join()
    else:
        for c in args.concurrency_sweep:
            runs.append(run_quality_benchmark(args.base_url, args.model, c, "operator-attested"))
    out = {"prompt_suite": PROMPT_SUITE_ID, "runs": runs}
    text = json.dumps(out, indent=2)
    if args.output:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(text + "\n", encoding="utf-8")
    print(text)


if __name__ == "__main__":
    main()
