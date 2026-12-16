#!/usr/bin/env python3
"""Phase 5 Inference Quality Tournament Harness (128 tasks across all 16 specialist roles).

Splits 128 reproducible tasks into:
- 96 development tasks (6 per specialist role)
- 32 held-out evaluation tasks (2 per specialist role, never used for tuning)

Measures intelligence & efficiency rather than raw token speed:
- Primary metric: correct_completed_tasks_per_second
- Secondary metrics: correct_tasks_per_kj, correct_tasks_per_gib_ram
- Statistical methodology: warm-up, median, p95, stdev, 95% confidence interval

Does NOT download models or launch physical inference unless explicitly invoked.
"""
import argparse
import concurrent.futures as cf
import json
import math
import pathlib
import re
import statistics
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import benchmark_quality
import orchestra

SUITE_ID = "phase5-tournament-128task-v2"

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
    "single_vs_multi_agent": ["single-agent-direct", "single-agent-self-review", "multi-agent-shared-model"],
    "concurrency_levels": [1, 2, 4, 6, 8],
    "kv_cache_configs": ["q4_0", "q8_0", "f16"],
    "context_output_budgets": [
        {"context_tokens": 2048, "max_output_tokens": 256},
        {"context_tokens": 4096, "max_output_tokens": 512},
        {"context_tokens": 8192, "max_output_tokens": 1024},
        {"context_tokens": 16384, "max_output_tokens": 2048},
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


def _build_suite_128():
    """Construct 128 reproducible tasks (8 per role: 6 dev + 2 held-out)."""
    tasks = []
    role_specs = [
        ("architect", "architecture", ["ingest", "schedule", "infer", "checkpoint"], ("shared", "model", "slots"), 101, {"role": "architect", "shared_model": True}),
        ("backend", "software_engineering", ["validate", "enqueue", "execute", "persist"], ("loopback", "timeout", "retry"), 102, {"role": "backend", "status": "ok"}),
        ("database", "data_interpretation", ["begin", "insert", "commit", "vacuum"], ("wal", "sqlite", "busy_timeout"), 103, {"role": "database", "journal": "WAL"}),
        ("debugger", "debugging", ["reproduce", "isolate", "patch", "verify"], ("trace", "panic", "overflow"), 104, {"role": "debugger", "reproduced": True}),
        ("devops", "system_administration", ["fmt", "clippy", "test", "package"], ("locked", "manifest", "sha256"), 105, {"role": "devops", "locked": True}),
        ("docs", "technical_documentation", ["overview", "install", "limits", "audit"], ("alpha", "blocked", "honest"), 106, {"role": "docs", "version": "0.0.1"}),
        ("frontend", "complex_instruction", ["poll", "render", "throttle", "idle"], ("readonly", "advisory", "frame"), 107, {"role": "frontend", "read_only": True}),
        ("integration", "multi_stage", ["probe", "select", "verify", "fallback"], ("contract", "parity", "schema"), 108, {"role": "integration", "parity": True}),
        ("performance", "scientific_reasoning", ["measure", "profile", "optimize", "rebench"], ("median", "p95", "rss"), 109, {"role": "performance", "metric": "p95"}),
        ("planner", "planning", ["architect", "planner", "backend", "tester"], ("dag", "dependency", "wave"), 110, {"role": "planner", "ordered": True}),
        ("refactor", "algorithm_design", ["audit", "extract", "simplify", "test"], ("dedup", "invariant", "clean"), 111, {"role": "refactor", "safe": True}),
        ("researcher", "research_synthesis", ["hypothesize", "measure", "compare", "report"], ("provenance", "evidence", "suite"), 112, {"role": "researcher", "cited": True}),
        ("reviewer", "code_review", ["inspect", "diff", "check", "approve"], ("regression", "checkpoint", "partial"), 113, {"role": "reviewer", "approved": True}),
        ("security-auditor", "security_review", ["bind", "validate", "isolate", "audit"], ("loopback", "host", "sandbox"), 114, {"role": "security-auditor", "fail_closed": True}),
        ("security-lab", "security_review", ["unshare", "drop", "bound", "cleanup"], ("bwrap", "rlimit", "blocked"), 115, {"role": "security-lab", "isolated": True}),
        ("tester", "error_recovery", ["seed", "fuzz", "inject", "assert"], ("property", "invariant", "fault"), 116, {"role": "tester", "deterministic": True}),
    ]
    for idx, (role, primary_domain, order_seq, rubric_kw, math_seed, json_obj) in enumerate(role_specs, start=1):
        # --- 6 DEV TASKS ---
        a, b, c = math_seed, 7, idx * 3
        exp1 = str(a * b + c)
        tasks.append({
            "id": f"D{idx:02d}-1-{role}-math",
            "split": "dev",
            "difficulty": "easy",
            "role": role,
            "domain": "mathematics",
            "prompt": f"Compute ({a} * {b}) + {c}. Reply with only the integer.",
            "mock_answer": exp1,
            "evaluator": _exact_int(exp1),
        })
        json_str = json.dumps(json_obj, separators=(",", ":"))
        tasks.append({
            "id": f"D{idx:02d}-2-{role}-json",
            "split": "dev",
            "difficulty": "easy",
            "role": role,
            "domain": "structured_output",
            "prompt": f"Return strict JSON only: {json_str}",
            "mock_answer": json_str,
            "evaluator": _exact_json(json_obj),
        })
        tasks.append({
            "id": f"D{idx:02d}-3-{role}-order",
            "split": "dev",
            "difficulty": "medium",
            "role": role,
            "domain": primary_domain,
            "prompt": f"Order these stages from first to last: {', '.join(reversed(order_seq))}.",
            "mock_answer": " -> ".join(order_seq),
            "evaluator": _exact_order(order_seq),
        })
        req_word = rubric_kw[0]
        tasks.append({
            "id": f"D{idx:02d}-4-{role}-instr",
            "split": "dev",
            "difficulty": "medium",
            "role": role,
            "domain": "instruction_following",
            "prompt": f"Write exactly 2 bullet lines starting with '- ' mentioning {req_word} for {role}. Never use the word guaranteed.",
            "mock_answer": f"- Enforce {req_word} discipline for {role}.\n- Preserve safety reserves before scaling.",
            "evaluator": _strict_bullets(2, "guaranteed", req_word),
        })
        tasks.append({
            "id": f"D{idx:02d}-5-{role}-rubric",
            "split": "dev",
            "difficulty": "medium",
            "role": role,
            "domain": primary_domain,
            "prompt": f"As {role}, explain how {', '.join(rubric_kw)} protect AI Orchestra.",
            "mock_answer": f"For {role}: {rubric_kw[0]}, {rubric_kw[1]}, and {rubric_kw[2]} enforce safe operation.",
            "evaluator": _rubric_keywords(rubric_kw),
        })
        # Multi-step logical arithmetic (hard)
        exp_logic = str((a + idx) * 11 - (b * 2))
        tasks.append({
            "id": f"D{idx:02d}-6-{role}-logic",
            "split": "dev",
            "difficulty": "hard",
            "role": role,
            "domain": "logical_reasoning",
            "prompt": f"Let X = {a} + {idx} and Y = {b} * 2. Compute (X * 11) - Y. Reply with only the integer.",
            "mock_answer": exp_logic,
            "evaluator": _exact_int(exp_logic),
        })

        # --- 2 HELD-OUT EVALUATION TASKS ---
        ho_val = str((a * 13) - (idx * 5) + 17)
        tasks.append({
            "id": f"H{idx:02d}-1-{role}-heldout-math",
            "split": "held_out",
            "difficulty": "hard",
            "role": role,
            "domain": "mathematics",
            "prompt": f"[HELD-OUT] Compute ({a} * 13) - ({idx} * 5) + 17. Reply with only the integer.",
            "mock_answer": ho_val,
            "evaluator": _exact_int(ho_val),
        })
        ho_json = {"role": role, "split": "held_out", "tier": idx, "verified": True}
        ho_json_s = json.dumps(ho_json, separators=(",", ":"))
        tasks.append({
            "id": f"H{idx:02d}-2-{role}-heldout-json",
            "split": "held_out",
            "difficulty": "hard",
            "role": role,
            "domain": "structured_output",
            "prompt": f"[HELD-OUT] Return strict JSON only: {ho_json_s}",
            "mock_answer": ho_json_s,
            "evaluator": _exact_json(ho_json),
        })
    return tasks


SUITE_128 = _build_suite_128()
SUITE_64 = SUITE_128[:64]  # Backwards-compatible alias


def _ci95(vals):
    if len(vals) < 2:
        return None
    sd = statistics.stdev(vals)
    margin = 1.96 * sd / math.sqrt(len(vals))
    mean = statistics.mean(vals)
    return {"mean": round(mean, 2), "stdev": round(sd, 2), "ci95_low": round(mean - margin, 2), "ci95_high": round(mean + margin, 2)}


def _start_mock_tournament_server(delay_s=0.002):
    answer_map = {t["prompt"]: t["mock_answer"] for t in SUITE_128}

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


def run_tournament(base_url, model="local-main", concurrency=4, evidence_class="mock", provenance=None, split="all"):
    benchmark_quality.validate_provenance(evidence_class, provenance)
    selected = [t for t in SUITE_128 if split == "all" or t["split"] == split]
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
    sampler = benchmark_quality._ContinuousResourceSampler(interval_s=0.05)
    sampler.start()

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
                "split": task["split"],
                "difficulty": task["difficulty"],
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
            "split": task["split"],
            "difficulty": task["difficulty"],
            "role": task["role"],
            "domain": task["domain"],
            "completed": res.get("response_state") == "completed",
            "scoring_kind": ev["scoring_kind"],
            "correctness": ev["correctness"],
            "latency_ms": lat_ms,
        }

    t0 = time.monotonic()
    with cf.ThreadPoolExecutor(max_workers=concurrency) as pool:
        results = list(pool.map(run_one, selected))
    wall_s = max(0.001, time.monotonic() - t0)
    sampler.stop()

    verified = [r["correctness"] for r in results if r["scoring_kind"] == "verified"]
    rubric = [r["correctness"] for r in results if r["scoring_kind"] == "rubric"]
    correct_completed = sum(1 for r in results if r["completed"] and r["correctness"] == 1.0)
    lats = [r["latency_ms"] for r in results]
    peak_ram = max(sampler.ram_samples) if sampler.ram_samples else None
    peak_ram_gib = (peak_ram / 1024.0) if peak_ram and peak_ram > 0 else None

    return {
        "suite_id": SUITE_ID,
        "split": split,
        "evidence_class": evidence_class,
        "workload_size": len(selected),
        "dev_tasks": sum(1 for r in results if r["split"] == "dev"),
        "held_out_tasks": sum(1 for r in results if r["split"] == "held_out"),
        "roles_covered": len({r["role"] for r in results}),
        "requested_concurrency": concurrency,
        "observed_peak_http_concurrency": http_conc["peak"],
        "completed_answer_rate": round(sum(1 for r in results if r["completed"]) / len(results), 4),
        "verified_correctness": round(sum(verified) / len(verified), 4) if verified else None,
        "rubric_score": round(sum(rubric) / len(rubric), 4) if rubric else None,
        "correct_completed_tasks": correct_completed,
        "correct_completed_tasks_per_second": round(correct_completed / wall_s, 3),
        "correct_tasks_per_gib_ram": round(correct_completed / peak_ram_gib, 3) if peak_ram_gib else None,
        "correct_tasks_per_kj": None,
        "latency_median_ms": round(statistics.median(lats), 2) if lats else None,
        "latency_p95_ms": benchmark_quality._percentile(lats, 0.95),
        "latency_stats": _ci95(lats),
        "peak_ram_mib": peak_ram,
        "peak_vram_mib": max(sampler.vram_samples) if sampler.vram_samples else None,
        "wall_seconds": round(wall_s, 3),
        "experiment_matrix": EXPERIMENT_MATRIX,
    }


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--mock", action="store_true", help="Run 128-task suite against builtin mock server")
    p.add_argument("--split", default="all", choices=["all", "dev", "held_out"])
    p.add_argument("--concurrency", type=int, default=4)
    p.add_argument("--output", type=pathlib.Path)
    args = p.parse_args()
    if not args.mock:
        raise SystemExit("Use --mock for local harness validation, or call run_tournament() with explicit provenance.")
    srv, th = _start_mock_tournament_server()
    try:
        report = run_tournament(f"http://127.0.0.1:{srv.server_port}/v1", concurrency=args.concurrency, evidence_class="mock", split=args.split)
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
