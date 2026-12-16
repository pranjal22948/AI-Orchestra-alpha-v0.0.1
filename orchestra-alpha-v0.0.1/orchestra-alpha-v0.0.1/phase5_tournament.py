#!/usr/bin/env python3
"""Phase 5 Inference Tournament Harness (64 reproducible tasks across all 16 specialist roles).

Prepares fair, reproducible experiment definitions and mock-only validation across:
- Single-agent vs multi-agent shared-model execution (First Ideology)
- Concurrency levels 1, 2, 4, 6, 8
- Q4, Q8, FP16 KV-cache configurations
- Context and output token budgets
- Thinking vs non-thinking execution
- Hybrid GPU/RAM MoE expert offload configurations

Does NOT download models or launch physical inference automatically.
"""
import argparse
import concurrent.futures as cf
import json
import pathlib
import re
import statistics
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import benchmark_quality
import orchestra

SUITE_ID = "phase5-tournament-64task-v1"

SPECIALIST_ROLES_16 = (
    "architect",
    "backend",
    "database",
    "debugger",
    "devops",
    "docs",
    "frontend",
    "integration",
    "performance",
    "planner",
    "refactor",
    "researcher",
    "reviewer",
    "security-auditor",
    "security-lab",
    "tester",
)

EXPERIMENT_MATRIX = {
    "suite_id": SUITE_ID,
    "first_ideology": "Agents are not models; all 16 specialist roles share one loaded inference model.",
    "single_vs_multi_agent": ["single-agent-sequential", "multi-agent-shared-model"],
    "concurrency_levels": [1, 2, 4, 6, 8],
    "kv_cache_configs": ["q4_0", "q8_0", "f16"],
    "context_output_budgets": [
        {"context_tokens": 8192, "max_output_tokens": 512},
        {"context_tokens": 16384, "max_output_tokens": 1024},
        {"context_tokens": 32768, "max_output_tokens": 2048},
    ],
    "thinking_modes": ["thinking-enabled", "non-thinking"],
    "hybrid_offload_profiles": [
        {"name": "vram-max-safe", "gpu_headroom_mib": 600},
        {"name": "balanced-hybrid", "gpu_headroom_mib": 1536},
        {"name": "ram-conservative", "gpu_headroom_mib": 3072},
    ],
}


def _exact_int(expected: str):
    def _ev(ans: str):
        ok = ans.strip() == expected
        return {"status": "PASS" if ok else "FAIL", "correctness": 1.0 if ok else 0.0, "scoring_kind": "verified"}
    return _ev


def _exact_json(expected: dict):
    def _ev(ans: str):
        try:
            ok = json.loads(ans.strip()) == expected
        except ValueError:
            ok = False
        return {"status": "PASS" if ok else "FAIL", "correctness": 1.0 if ok else 0.0, "scoring_kind": "verified"}
    return _ev


def _exact_order(tokens: list):
    pat = re.compile(r"\b(" + "|".join(re.escape(t) for t in tokens) + r")\b")
    def _ev(ans: str):
        found = pat.findall(ans.lower())
        ok = found == [t.lower() for t in tokens]
        return {"status": "PASS" if ok else "FAIL", "correctness": 1.0 if ok else 0.0, "scoring_kind": "verified"}
    return _ev


def _strict_bullets(n_lines: int, forbidden: str, required: str):
    def _ev(ans: str):
        lines = [ln.strip() for ln in ans.strip().splitlines() if ln.strip()]
        ok = (
            len(lines) == n_lines
            and all(ln.startswith("- ") for ln in lines)
            and forbidden.lower() not in ans.lower()
            and required.lower() in ans.lower()
        )
        return {"status": "PASS" if ok else "FAIL", "correctness": 1.0 if ok else 0.0, "scoring_kind": "verified"}
    return _ev


def _rubric_keywords(keywords: tuple):
    def _ev(ans: str):
        low = ans.lower()
        hits = sum(1 for k in keywords if k in low)
        return {
            "status": "PASS" if hits == len(keywords) else "PARTIAL",
            "correctness": round(hits / len(keywords), 4),
            "scoring_kind": "rubric",
        }
    return _ev


def _build_suite_64():
    """Construct 64 reproducible tasks (4 per each of the 16 specialist roles)."""
    tasks = []
    # Deterministic per-role domain matrix (4 tasks * 16 roles = 64 tasks)
    role_specs = [
        ("architect", "planning", ["ingest", "schedule", "infer", "checkpoint"], ("shared", "model", "slots"), 101, {"role": "architect", "shared_model": True}),
        ("backend", "coding", ["validate", "enqueue", "execute", "persist"], ("loopback", "timeout", "retry"), 102, {"role": "backend", "status": "ok"}),
        ("database", "technical_reasoning", ["begin", "insert", "commit", "vacuum"], ("wal", "sqlite", "busy_timeout"), 103, {"role": "database", "journal": "WAL"}),
        ("debugger", "debugging", ["reproduce", "isolate", "patch", "verify"], ("trace", "panic", "overflow"), 104, {"role": "debugger", "reproduced": True}),
        ("devops", "structured_output", ["fmt", "clippy", "test", "package"], ("locked", "manifest", "sha256"), 105, {"role": "devops", "locked": True}),
        ("docs", "documentation", ["overview", "install", "limits", "audit"], ("alpha", "blocked", "honest"), 106, {"role": "docs", "version": "0.0.1"}),
        ("frontend", "instruction_following", ["poll", "render", "throttle", "idle"], ("readonly", "advisory", "frame"), 107, {"role": "frontend", "read_only": True}),
        ("integration", "planning", ["probe", "select", "verify", "fallback"], ("contract", "parity", "schema"), 108, {"role": "integration", "parity": True}),
        ("performance", "mathematics", ["measure", "profile", "optimize", "rebench"], ("median", "p95", "rss"), 109, {"role": "performance", "metric": "p95"}),
        ("planner", "planning", ["architect", "planner", "backend", "tester"], ("dag", "dependency", "wave"), 110, {"role": "planner", "ordered": True}),
        ("refactor", "coding", ["audit", "extract", "simplify", "test"], ("dedup", "invariant", "clean"), 111, {"role": "refactor", "safe": True}),
        ("researcher", "mathematics", ["hypothesize", "measure", "compare", "report"], ("provenance", "evidence", "suite"), 112, {"role": "researcher", "cited": True}),
        ("reviewer", "debugging", ["inspect", "diff", "check", "approve"], ("regression", "checkpoint", "partial"), 113, {"role": "reviewer", "approved": True}),
        ("security-auditor", "security_review", ["bind", "validate", "isolate", "audit"], ("loopback", "host", "sandbox"), 114, {"role": "security-auditor", "fail_closed": True}),
        ("security-lab", "security_review", ["unshare", "drop", "bound", "cleanup"], ("bwrap", "rlimit", "blocked"), 115, {"role": "security-lab", "isolated": True}),
        ("tester", "debugging", ["seed", "fuzz", "inject", "assert"], ("property", "invariant", "fault"), 116, {"role": "tester", "deterministic": True}),
    ]
    for idx, (role, primary_domain, order_seq, rubric_kw, math_seed, json_obj) in enumerate(role_specs, start=1):
        a, b, c = math_seed, 7, idx * 3
        expected_val = str(a * b + c)
        # Task 1: Exact mathematics
        tasks.append({
            "id": f"T{idx:02d}-1-{role}-math",
            "role": role,
            "domain": "mathematics",
            "prompt": f"Compute ({a} * {b}) + {c}. Reply with only the integer.",
            "mock_answer": expected_val,
            "evaluator": _exact_int(expected_val),
        })
        # Task 2: Exact structured JSON
        json_str = json.dumps(json_obj, separators=(",", ":"))
        tasks.append({
            "id": f"T{idx:02d}-2-{role}-json",
            "role": role,
            "domain": "structured_output",
            "prompt": f"Return strict JSON only: {json_str}",
            "mock_answer": json_str,
            "evaluator": _exact_json(json_obj),
        })
        # Task 3: Exact ordering / instruction following
        if idx % 2 == 1:
            tasks.append({
                "id": f"T{idx:02d}-3-{role}-order",
                "role": role,
                "domain": primary_domain,
                "prompt": f"Order these stages from first to last: {', '.join(reversed(order_seq))}.",
                "mock_answer": " -> ".join(order_seq),
                "evaluator": _exact_order(order_seq),
            })
        else:
            req_word = rubric_kw[0]
            tasks.append({
                "id": f"T{idx:02d}-3-{role}-instr",
                "role": role,
                "domain": "instruction_following",
                "prompt": f"Write exactly 2 bullet lines starting with '- ' mentioning {req_word}. Never use the word guaranteed.",
                "mock_answer": f"- Enforce {req_word} discipline for {role}.\n- Preserve safety reserves before scaling.",
                "evaluator": _strict_bullets(2, "guaranteed", req_word),
            })
        # Task 4: Domain rubric / security / technical reasoning
        tasks.append({
            "id": f"T{idx:02d}-4-{role}-rubric",
            "role": role,
            "domain": primary_domain,
            "prompt": f"As {role}, briefly explain how {', '.join(rubric_kw)} protect AI Orchestra.",
            "mock_answer": f"For {role}: {rubric_kw[0]}, {rubric_kw[1]}, and {rubric_kw[2]} enforce safe operation.",
            "evaluator": _rubric_keywords(rubric_kw),
        })
    return tasks


SUITE_64 = _build_suite_64()


def _start_mock_tournament_server(delay_s=0.005):
    answer_map = {t["prompt"]: t["mock_answer"] for t in SUITE_64}

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_POST(self):
            raw = self.rfile.read(int(self.headers.get("Content-Length", "0")))
            req = json.loads(raw.decode("utf-8"))
            prompt_line = req["messages"][-1]["content"].splitlines()[0]
            if delay_s > 0:
                time.sleep(delay_s)
            ans = answer_map.get(prompt_line, "Mock fallback.")
            body = json.dumps({
                "choices": [{"finish_reason": "stop", "message": {"content": ans, "reasoning_content": ""}}],
                "usage": {"prompt_tokens": 32, "completion_tokens": 16, "total_tokens": 48},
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


def run_tournament(base_url, model="local-main", concurrency=4, evidence_class="mock", provenance=None):
    benchmark_quality.validate_provenance(evidence_class, provenance)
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
    http_conc = {"cur": 0, "peak": 0}

    def run_one(task):
        with lock:
            http_conc["cur"] += 1
            if http_conc["cur"] > http_conc["peak"]:
                http_conc["peak"] = http_conc["cur"]
        t0 = time.monotonic()
        try:
            res = orchestra.request(cfg, task["role"], task["prompt"], "", "", model)
            lat_ms = round((time.monotonic() - t0) * 1000.0, 2)
        except Exception as exc:
            return {
                "id": task["id"],
                "role": task["role"],
                "domain": task["domain"],
                "completed": False,
                "scoring_kind": "verified",
                "correctness": 0.0,
                "latency_ms": round((time.monotonic() - t0) * 1000.0, 2),
                "error": str(exc),
            }
        finally:
            with lock:
                http_conc["cur"] -= 1
        ev = task["evaluator"](res.get("answer", ""))
        return {
            "id": task["id"],
            "role": task["role"],
            "domain": task["domain"],
            "completed": res.get("response_state") == "completed",
            "scoring_kind": ev["scoring_kind"],
            "correctness": ev["correctness"],
            "latency_ms": lat_ms,
        }

    t0 = time.monotonic()
    with cf.ThreadPoolExecutor(max_workers=concurrency) as pool:
        results = list(pool.map(run_one, SUITE_64))
    wall_s = max(0.001, time.monotonic() - t0)

    verified = [r["correctness"] for r in results if r["scoring_kind"] == "verified"]
    rubric = [r["correctness"] for r in results if r["scoring_kind"] == "rubric"]
    lats = [r["latency_ms"] for r in results]
    roles_covered = sorted({r["role"] for r in results})

    return {
        "suite_id": SUITE_ID,
        "evidence_class": evidence_class,
        "workload_size": len(SUITE_64),
        "roles_covered": len(roles_covered),
        "requested_concurrency": concurrency,
        "observed_peak_http_concurrency": http_conc["peak"],
        "completed_answer_rate": round(sum(1 for r in results if r["completed"]) / len(results), 4),
        "verified_correctness": round(sum(verified) / len(verified), 4) if verified else None,
        "rubric_score": round(sum(rubric) / len(rubric), 4) if rubric else None,
        "latency_median_ms": round(statistics.median(lats), 2) if lats else None,
        "wall_seconds": round(wall_s, 3),
        "experiment_matrix": EXPERIMENT_MATRIX,
    }


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--mock", action="store_true", help="Run 64-task suite against builtin mock server")
    p.add_argument("--concurrency", type=int, default=4)
    p.add_argument("--output", type=pathlib.Path)
    args = p.parse_args()
    if not args.mock:
        raise SystemExit("Phase 5 physical inference requires explicit user approval; use --mock for harness validation.")
    srv, th = _start_mock_tournament_server()
    try:
        report = run_tournament(f"http://127.0.0.1:{srv.server_port}/v1", concurrency=args.concurrency, evidence_class="mock")
    finally:
        srv.shutdown()
        srv.server_close()
        th.join()
    txt = json.dumps(report, indent=2)
    if args.output:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(txt + "\n", encoding="utf-8")
    print(txt)


if __name__ == "__main__":
    main()
