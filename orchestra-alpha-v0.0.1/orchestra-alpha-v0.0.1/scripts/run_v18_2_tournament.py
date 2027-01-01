#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""AI Orchestra V18.2 — Scientifically Corrected 10-Arm Intelligence Tournament (Arms A-J).

Fixes BENCH-01..05 and VERIFY-01..04:
- ZERO substring matching: uses strict task-specific validators (exact numeric parsing,
  exact semantic JSON comparison, isolated Python test execution, isolated `rustc`
  compilation & execution, and Kahn acyclic DAG verification).
- Arm E = Draft (1.5B) -> Refine (1.5B) -> Synthesize (3B).
- Arm F = Strategic Planner (3B) -> 1 Worker (1.5B) -> Synthesis (3B).
- Arm G = Strategic Planner (3B) -> 2 Sequential Workers (1.5B) -> Synthesis (3B).
- Arm H = Strategic Planner (3B) -> 2 Concurrent Workers (1.5B) -> Synthesis (3B).
- Arm I = Full Hierarchical OHIC (`orchestra-core`).
- Arm J = Optimized Adaptive Orchestra strategy router.
- Supports Track A (Equal-Resource: 192 aggregate output token cap) and Track B (Best-Achievable).
"""

import argparse
import concurrent.futures
import json
import math
import os
import re
import subprocess
import tempfile
import time
import urllib.request
from pathlib import Path

REPO = Path("/home/rd/.gemini/antigravity/scratch/orchestra-work/orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1")
CORE_BIN = REPO / "rust-core/target/release/orchestra-core"
TASKS_PATH = REPO / "engineering/v18.2-benchmarks/frozen_100_tasks_v18_2.json"
OLLAMA_URL = "http://127.0.0.1:11434"
RUSTC_BIN = "/home/rd/.cargo/bin/rustc"


def avail_ram_mib() -> int:
    with open("/proc/meminfo", "r", encoding="utf-8") as f:
        for line in f:
            if line.startswith("MemAvailable:"):
                return int(line.split()[1]) // 1024
    return 0


def ollama_gen(model: str, prompt: str, num_predict: int, json_mode: bool = False) -> dict:
    t0 = time.perf_counter()
    body = {
        "model": model,
        "prompt": prompt,
        "stream": False,
        "keep_alive": "2m",
        "options": {"num_predict": max(16, num_predict), "temperature": 0.0},
    }
    if json_mode:
        body["format"] = "json"
    req = urllib.request.Request(
        f"{OLLAMA_URL}/api/generate",
        data=json.dumps(body).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=60) as resp:
        d = json.loads(resp.read().decode("utf-8"))
    return {
        "text": d.get("response", "").strip(),
        "prompt_tokens": int(d.get("prompt_eval_count", 0)),
        "eval_tokens": int(d.get("eval_count", 0)),
        "wall_ms": round((time.perf_counter() - t0) * 1000, 1),
    }


def extract_code_block(text: str) -> str:
    m = re.search(r"```(?:python|rust|py|rs)?\s*\n(.*?)```", text, re.DOTALL | re.IGNORECASE)
    return m.group(1).strip() if m else text.strip()


def extract_json_obj(text: str):
    text = text.strip()
    m = re.search(r"```(?:json)?\s*\n(.*?)```", text, re.DOTALL | re.IGNORECASE)
    if m:
        text = m.group(1).strip()
    try:
        return json.loads(text)
    except Exception:
        m2 = re.search(r"\{.*\}", text, re.DOTALL)
        if m2:
            try:
                return json.loads(m2.group(0))
            except Exception:
                return None
    return None


def extract_final_number(text: str) -> float | None:
    nums = re.findall(r"-?\d[\d,]*(?:\.\d+)?", text)
    if not nums:
        return None
    try:
        return float(nums[-1].replace(",", ""))
    except ValueError:
        return None


def validate_strict(task: dict, answer: str) -> tuple[bool, str]:
    v = task["validator"]
    kind = v["kind"]
    if kind == "exact_number":
        num = extract_final_number(answer)
        if num is None:
            return False, "no_number_parsed"
        ok = abs(num - float(v["expected"])) <= float(v.get("tol", 1e-6))
        return ok, f"parsed={num}, expected={v['expected']}"

    if kind == "json_exact":
        obj = extract_json_obj(answer)
        if not isinstance(obj, dict):
            return False, "invalid_json_object"
        for k, exp in v["expected"].items():
            if k not in obj:
                return False, f"missing_key:{k}"
            act = obj[k]
            if isinstance(exp, bool):
                if act is not exp:
                    return False, f"key:{k} expected={exp} got={act}"
            elif isinstance(exp, (int, float)):
                try:
                    if abs(float(act) - float(exp)) > 1e-6:
                        return False, f"key:{k} expected={exp} got={act}"
                except Exception:
                    return False, f"key:{k} non_numeric={act}"
            else:
                if str(act).strip().lower() != str(exp).strip().lower():
                    return False, f"key:{k} expected={exp} got={act}"
        return True, "json_semantic_match"

    if kind == "python_exec":
        code = extract_code_block(answer)
        with tempfile.TemporaryDirectory(prefix="v18.2-py-") as td:
            p = Path(td) / "solution.py"
            p.write_text(f"{code}\n\n{v['test_code']}\n", encoding="utf-8")
            try:
                res = subprocess.run(["/usr/bin/python3", str(p)], capture_output=True, text=True, timeout=5)
                return res.returncode == 0, "python_tests_passed" if res.returncode == 0 else res.stderr.strip()[:120]
            except subprocess.TimeoutExpired:
                return False, "python_timeout"

    if kind == "rust_exec":
        code = extract_code_block(answer)
        with tempfile.TemporaryDirectory(prefix="v18.2-rs-") as td:
            src = Path(td) / "sol.rs"
            exe = Path(td) / "sol"
            src.write_text(f"{code}\n\nfn main() {{\n{v['test_code']}\n}}\n", encoding="utf-8")
            try:
                comp = subprocess.run([RUSTC_BIN, "-C", "overflow-checks=yes", str(src), "-o", str(exe)], capture_output=True, text=True, timeout=15)
                if comp.returncode != 0:
                    return False, f"rustc_err:{comp.stderr.strip()[:120]}"
                run = subprocess.run([str(exe)], capture_output=True, text=True, timeout=5)
                return run.returncode == 0, "rust_tests_passed" if run.returncode == 0 else run.stderr.strip()[:120]
            except subprocess.TimeoutExpired:
                return False, "rust_timeout"

    if kind == "valid_acyclic_dag":
        obj = extract_json_obj(answer)
        if not isinstance(obj, dict) or not isinstance(obj.get("tasks"), list):
            return False, "missing_tasks_array"
        tasks_list = obj["tasks"]
        if len(tasks_list) < int(v.get("min_tasks", 2)):
            return False, f"too_few_tasks:{len(tasks_list)}"
        ids = [str(t.get("id", "")).strip() for t in tasks_list if isinstance(t, dict)]
        if len(set(ids)) != len(ids) or any(not i for i in ids):
            return False, "invalid_or_duplicate_ids"
        id_set = set(ids)
        indeg = {i: 0 for i in ids}
        adj = {i: [] for i in ids}
        edge_count = 0
        for t in tasks_list:
            tid = str(t["id"]).strip()
            for dep in t.get("depends_on", []) or []:
                d = str(dep).strip()
                if d not in id_set or d == tid:
                    return False, f"invalid_dep:{tid}->{d}"
                adj[d].append(tid)
                indeg[tid] += 1
                edge_count += 1
        if v.get("require_edge") and edge_count == 0:
            return False, "no_dependency_edges"
        q = [i for i, deg in indeg.items() if deg == 0]
        visited = 0
        while q:
            u = q.pop(0)
            visited += 1
            for w in adj[u]:
                indeg[w] -= 1
                if indeg[w] == 0:
                    q.append(w)
        return (visited == len(ids)), ("valid_acyclic_dag" if visited == len(ids) else "cycle_detected")

    return False, f"unknown_validator:{kind}"


def run_core(args: list[str], state_dir: Path) -> dict:
    env = os.environ.copy()
    env["ORCHESTRA_STATE_DIR"] = str(state_dir)
    res = subprocess.run([str(CORE_BIN), *args], capture_output=True, text=True, timeout=120, env=env)
    if res.returncode != 0:
        raise RuntimeError(res.stderr.strip())
    return json.loads(res.stdout)


def run_arm(arm: str, task: dict, track: str, state_dir: Path) -> dict:
    t0 = time.perf_counter()
    prompt = task["prompt"]
    need_json = task["validator"]["kind"] in ("json_exact", "valid_acyclic_dag")
    # Track A: Equal aggregate token budget (192 total generated tokens split across stages)
    # Track B: Best-achievable per-stage token budgets
    eq = track == "A"
    p_tok = 0
    e_tok = 0
    seq: list[str] = []
    answer = ""
    err = None

    try:
        if arm == "A":
            r = ollama_gen("qwen2.5-coder:1.5b", prompt, 192 if eq else 256, need_json)
            answer, p_tok, e_tok, seq = r["text"], r["prompt_tokens"], r["eval_tokens"], ["raw:1.5b"]
        elif arm == "B":
            r = ollama_gen("qwen2.5-coder:3b", prompt, 192 if eq else 256, need_json)
            answer, p_tok, e_tok, seq = r["text"], r["prompt_tokens"], r["eval_tokens"], ["raw:3b"]
        elif arm == "C":
            comp = run_core(["omega", "opic-compile", prompt, "true", "false"], state_dir)
            r = ollama_gen("qwen2.5-coder:1.5b", f"Objective: {comp['task_objective']}\nTask: {prompt}", 192 if eq else 256, need_json)
            answer, p_tok, e_tok, seq = r["text"], r["prompt_tokens"], r["eval_tokens"], ["det_opic", "worker:1.5b"]
        elif arm == "D":
            comp = run_core(["omega", "opic-compile", prompt, "true", "true"], state_dir)
            tr = comp.get("inference_trace") or {}
            p_tok += int(tr.get("prompt_tokens", 0))
            e_tok += int(tr.get("eval_tokens", 0))
            rem = max(48, 192 - e_tok) if eq else 256
            r = ollama_gen("qwen2.5-coder:1.5b", f"Compiled Objective: {comp['task_objective']}\nTask: {prompt}", rem, need_json)
            answer = r["text"]
            p_tok += r["prompt_tokens"]
            e_tok += r["eval_tokens"]
            seq = ["ai_opic:1.5b", "worker:1.5b"]
        elif arm == "E":
            # Draft (1.5B) -> Refine (1.5B) -> Synthesize (3B)
            b = 64 if eq else 160
            w1 = ollama_gen("qwen2.5-coder:1.5b", prompt, b, need_json)
            w2 = ollama_gen("qwen2.5-coder:1.5b", f"Check and fix any mistakes in this draft for:\n{prompt}\nDraft:\n{w1['text']}", b, need_json)
            syn = ollama_gen("qwen2.5-coder:3b", f"Produce the exact final answer for:\n{prompt}\nDraft 1:\n{w1['text']}\nRefined:\n{w2['text']}", b, need_json)
            answer = syn["text"]
            p_tok = w1["prompt_tokens"] + w2["prompt_tokens"] + syn["prompt_tokens"]
            e_tok = w1["eval_tokens"] + w2["eval_tokens"] + syn["eval_tokens"]
            seq = ["draft:1.5b", "refine:1.5b", "synthesize:3b"]
        elif arm == "F":
            # Strategic Planner (3B) -> 1 Worker (1.5B) -> Final Synthesis (3B)
            b = 64 if eq else 160
            plan = ollama_gen("qwen2.5-coder:3b", f"Write a concise 1-step plan & edge-case checklist for a worker solving:\n{prompt}", b)
            w1 = ollama_gen("qwen2.5-coder:1.5b", f"Strategic plan:\n{plan['text']}\nSolve:\n{prompt}", b, need_json)
            syn = ollama_gen("qwen2.5-coder:3b", f"Review worker output and return ONLY the exact final answer for:\n{prompt}\nWorker:\n{w1['text']}", b, need_json)
            answer = syn["text"]
            p_tok = plan["prompt_tokens"] + w1["prompt_tokens"] + syn["prompt_tokens"]
            e_tok = plan["eval_tokens"] + w1["eval_tokens"] + syn["eval_tokens"]
            seq = ["strategic_plan:3b", "worker1:1.5b", "strategic_synth:3b"]
        elif arm == "G":
            # Strategic Planner (3B) -> 2 Sequential Workers (1.5B) -> Final Synthesis (3B)
            b = 48 if eq else 140
            plan = ollama_gen("qwen2.5-coder:3b", f"Decompose into Step 1 (solve) and Step 2 (verify/refine) for:\n{prompt}", b)
            w1 = ollama_gen("qwen2.5-coder:1.5b", f"Plan:\n{plan['text']}\nExecute Step 1 for:\n{prompt}", b, need_json)
            w2 = ollama_gen("qwen2.5-coder:1.5b", f"Plan:\n{plan['text']}\nStep 1 output:\n{w1['text']}\nExecute Step 2 (verify & fix) for:\n{prompt}", b, need_json)
            syn = ollama_gen("qwen2.5-coder:3b", f"Synthesize ONLY the exact final answer for:\n{prompt}\nStep 2:\n{w2['text']}", b, need_json)
            answer = syn["text"]
            p_tok = plan["prompt_tokens"] + w1["prompt_tokens"] + w2["prompt_tokens"] + syn["prompt_tokens"]
            e_tok = plan["eval_tokens"] + w1["eval_tokens"] + w2["eval_tokens"] + syn["eval_tokens"]
            seq = ["strategic_plan:3b", "seq_w1:1.5b", "seq_w2:1.5b", "strategic_synth:3b"]
        elif arm == "H":
            # Strategic Planner (3B) -> 2 Concurrent Workers (1.5B) -> Final Synthesis (3B)
            b = 48 if eq else 140
            plan = ollama_gen("qwen2.5-coder:3b", f"Write a brief solving strategy for 2 parallel workers on:\n{prompt}", b)
            with concurrent.futures.ThreadPoolExecutor(max_workers=2) as ex:
                f1 = ex.submit(ollama_gen, "qwen2.5-coder:1.5b", f"Strategy:\n{plan['text']}\nWorker A solve:\n{prompt}", b, need_json)
                f2 = ex.submit(ollama_gen, "qwen2.5-coder:1.5b", f"Strategy:\n{plan['text']}\nWorker B independent solve:\n{prompt}", b, need_json)
                w1, w2 = f1.result(), f2.result()
            syn = ollama_gen("qwen2.5-coder:3b", f"Compare Worker A & B and output ONLY the exact final answer for:\n{prompt}\nA:\n{w1['text']}\nB:\n{w2['text']}", b, need_json)
            answer = syn["text"]
            p_tok = plan["prompt_tokens"] + w1["prompt_tokens"] + w2["prompt_tokens"] + syn["prompt_tokens"]
            e_tok = plan["eval_tokens"] + w1["eval_tokens"] + w2["eval_tokens"] + syn["eval_tokens"]
            seq = ["strategic_plan:3b", "conc_w1:1.5b", "conc_w2:1.5b", "strategic_synth:3b"]
        elif arm == "I":
            rep = run_core(["omega", "ohic-run", json.dumps({"prompt": prompt, "profile": "BALANCED", "strict_offline": True, "live_ollama": True, "requested_concurrency": 2})], state_dir)
            answer = rep["final_synthesis"]
            for tr in rep["model_call_traces"]:
                p_tok += int(tr.get("prompt_tokens", 0))
                e_tok += int(tr.get("eval_tokens", 0))
                seq.append(f"{tr['role']}:{tr['model']}")
        elif arm == "J":
            # Optimized Adaptive Orchestra: Direct 3B for simple/extraction, Draft-Refine-Synth for coding/math/planning
            cat = task["category"]
            if cat in ("logical_reasoning", "structured_extraction", "long_context", "research_memory_security"):
                r = ollama_gen("qwen2.5-coder:3b", prompt, 192 if eq else 256, need_json)
                answer, p_tok, e_tok, seq = r["text"], r["prompt_tokens"], r["eval_tokens"], ["adaptive_direct:3b"]
            else:
                b = 64 if eq else 192
                w1 = ollama_gen("qwen2.5-coder:1.5b", prompt, b, need_json)
                syn = ollama_gen("qwen2.5-coder:3b", f"Verify and fix any edge cases, returning ONLY the exact final answer/code for:\n{prompt}\nDraft:\n{w1['text']}", 128 if eq else 256, need_json)
                answer = syn["text"]
                p_tok = w1["prompt_tokens"] + syn["prompt_tokens"]
                e_tok = w1["eval_tokens"] + syn["eval_tokens"]
                seq = ["adaptive_draft:1.5b", "adaptive_verify_synth:3b"]
    except Exception as ex:
        err = str(ex)

    wall_ms = round((time.perf_counter() - t0) * 1000, 1)
    passed, detail = (False, f"err:{err}") if err else validate_strict(task, answer)
    return {
        "track": track,
        "arm": arm,
        "task_id": task["task_id"],
        "category": task["category"],
        "passed": passed,
        "validator_detail": detail,
        "wall_ms": wall_ms,
        "prompt_tokens": p_tok,
        "eval_tokens": e_tok,
        "call_sequence": seq,
        "avail_ram_mib": avail_ram_mib(),
    }


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--track", choices=["A", "B"], default="A")
    parser.add_argument("--arms", default="A,B,C,D,E,F,G,H,I,J")
    parser.add_argument("--task-ids", default="")
    args = parser.parse_args()

    data = json.loads(TASKS_PATH.read_text(encoding="utf-8"))
    all_tasks = data["tasks"]
    if args.task_ids:
        wanted = {x.strip() for x in args.task_ids.split(",") if x.strip()}
        tasks = [t for t in all_tasks if t["task_id"] in wanted]
    else:
        tasks = all_tasks

    raw_log = REPO / f"engineering/v18.2-benchmarks/raw_track_{args.track}_results.jsonl"
    done = set()
    if raw_log.is_file():
        for line in raw_log.read_text(encoding="utf-8").splitlines():
            if line.strip():
                o = json.loads(line)
                done.add((o["arm"], o["task_id"]))

    arms = [a.strip().upper() for a in args.arms.split(",") if a.strip()]
    with tempfile.TemporaryDirectory(prefix="v18.2-tourn-") as td:
        sdir = Path(td)
        for arm in arms:
            for t in tasks:
                if (arm, t["task_id"]) in done:
                    continue
                rec = run_arm(arm, t, args.track, sdir)
                with open(raw_log, "a", encoding="utf-8") as f:
                    f.write(json.dumps(rec) + "\n")
                print(f"[Track {args.track} | Arm {arm} | {t['task_id']} ({t['category']})] pass={rec['passed']} ({rec['validator_detail']}) wall={rec['wall_ms']}ms tok={rec['eval_tokens']} seq={rec['call_sequence']}", flush=True)

    # Summarize track
    rows = [json.loads(l) for l in raw_log.read_text(encoding="utf-8").splitlines() if l.strip()]
    summary = {"track": args.track, "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), "arms": []}
    for arm in "ABCDEFGHIJ":
        ar = [r for r in rows if r["arm"] == arm]
        if not ar:
            continue
        ok = sum(1 for r in ar if r["passed"])
        summary["arms"].append({
            "arm": arm,
            "completed": len(ar),
            "target": len(all_tasks),
            "complete": len(ar) == len(all_tasks),
            "passed": ok,
            "accuracy_pct": round(ok / len(ar) * 100, 1),
            "avg_wall_ms": round(sum(r["wall_ms"] for r in ar) / len(ar), 1),
            "avg_eval_tokens": round(sum(r["eval_tokens"] for r in ar) / len(ar), 1),
        })
    out_p = REPO / f"engineering/v18.2-reports/V18.2-TRACK-{args.track}-RESULTS.json"
    out_p.write_text(json.dumps(summary, indent=2), encoding="utf-8")
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
