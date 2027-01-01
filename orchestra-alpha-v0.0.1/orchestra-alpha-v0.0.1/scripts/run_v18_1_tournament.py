#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""AI Orchestra V18.1 — Truly Independent 9-Arm Intelligence Tournament Runner.

Every arm A-I executes its own specified architecture independently against the frozen
100-task held-out dataset (`engineering/v18.1-benchmarks/frozen_100_tasks.json`).
- ZERO reused answers across arms.
- ZERO artificial timing constants.
- Raw per-task JSONL provenance saved immediately after every task.
- Separates pure_reasoning (50 tasks) from tool_and_system (50 tasks).
"""

import argparse
import concurrent.futures
import json
import math
import os
import subprocess
import tempfile
import time
import urllib.request
from pathlib import Path

REPO = Path("/home/rd/.gemini/antigravity/scratch/orchestra-work/orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1")
CORE_BIN = REPO / "rust-core/target/release/orchestra-core"
TASKS_PATH = REPO / "engineering/v18.1-benchmarks/frozen_100_tasks.json"
RAW_LOG = REPO / "engineering/v18.1-benchmarks/raw_arm_results.jsonl"
SUMMARY_OUT = REPO / "engineering/v18.1-reports/V18.1-NINE-ARM-TOURNAMENT-RESULTS.json"
OLLAMA_URL = "http://127.0.0.1:11434"

MODEL_DIGESTS = {
    "qwen2.5-coder:1.5b": "d7372fd828518a4d38b1eb196c673c31a85f2ed302b3d1e406c4c2d1b64a0668",
    "qwen2.5-coder:3b": "f72c60cabf6237b07f6e632b2c48d533cef25eda2efbd34bed21c5e9c01e6225",
}


def avail_ram_mib() -> int:
    with open("/proc/meminfo", "r", encoding="utf-8") as f:
        for line in f:
            if line.startswith("MemAvailable:"):
                return int(line.split()[1]) // 1024
    return 0


def ollama_gen(model: str, prompt: str, num_predict: int = 64, json_mode: bool = False) -> dict:
    t0 = time.perf_counter()
    body = {
        "model": model,
        "prompt": prompt,
        "stream": False,
        "keep_alive": "2m",
        "options": {"num_predict": num_predict, "temperature": 0.0},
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


def run_core(args: list[str], state_dir: Path) -> dict:
    env = os.environ.copy()
    env["ORCHESTRA_STATE_DIR"] = str(state_dir)
    res = subprocess.run([str(CORE_BIN), *args], capture_output=True, text=True, timeout=120, env=env)
    if res.returncode != 0:
        raise RuntimeError(res.stderr.strip())
    return json.loads(res.stdout)


def evaluate_answer(task: dict, text: str) -> bool:
    low = text.lower()
    exp = [e.lower() for e in task["expected"]]
    if task["eval_mode"] == "contains_all":
        return all(e in low for e in exp)
    return any(e in low for e in exp)


def wilson_ci(passed: int, total: int) -> list[float]:
    if total == 0:
        return [0.0, 0.0]
    z = 1.96
    p = passed / total
    denom = 1 + z * z / total
    center = (p + z * z / (2 * total)) / denom
    half = z * math.sqrt((p * (1 - p) + z * z / (4 * total)) / total) / denom
    return [round(max(0.0, center - half) * 100, 1), round(min(1.0, center + half) * 100, 1)]


def run_arm_on_task(arm: str, task: dict, state_dir: Path) -> dict:
    t0 = time.perf_counter()
    prompt = task["prompt"]
    model_calls = 0
    tool_calls = 0
    verif_calls = 0
    p_tok = 0
    e_tok = 0
    models_used = []
    answer = ""
    err = None

    try:
        if arm == "A":
            # Raw Qwen 1.5B
            r = ollama_gen("qwen2.5-coder:1.5b", prompt, 64)
            answer, p_tok, e_tok, model_calls, models_used = r["text"], r["prompt_tokens"], r["eval_tokens"], 1, ["qwen2.5-coder:1.5b"]
        elif arm == "B":
            # Raw Qwen 3B
            r = ollama_gen("qwen2.5-coder:3b", prompt, 64)
            answer, p_tok, e_tok, model_calls, models_used = r["text"], r["prompt_tokens"], r["eval_tokens"], 1, ["qwen2.5-coder:3b"]
        elif arm == "C":
            # Deterministic prompt compiler + 1.5B worker
            comp = run_core(["omega", "opic-compile", prompt, "true", "false"], state_dir)
            r = ollama_gen("qwen2.5-coder:1.5b", f"Objective: {comp['task_objective']}\nFormat: {comp['output_format']}\nRequest: {comp['sanitized_user_input']}", 64)
            answer, p_tok, e_tok, model_calls, models_used = r["text"], r["prompt_tokens"], r["eval_tokens"], 1, ["qwen2.5-coder:1.5b"]
        elif arm == "D":
            # Real AI prompt compiler (1.5B) + 1.5B worker
            comp = run_core(["omega", "opic-compile", prompt, "true", "true"], state_dir)
            tr = comp.get("inference_trace") or {}
            p_tok += int(tr.get("prompt_tokens", 0))
            e_tok += int(tr.get("eval_tokens", 0))
            model_calls += 1 if comp.get("ai_compiled") else 0
            r = ollama_gen("qwen2.5-coder:1.5b", f"Compiled Objective: {comp['task_objective']}\nConstraints: {'; '.join(comp['constraints'][:2])}\nQuestion: {comp['sanitized_user_input']}", 64)
            answer = r["text"]
            p_tok += r["prompt_tokens"]
            e_tok += r["eval_tokens"]
            model_calls += 1
            models_used = ["qwen2.5-coder:1.5b"]
        elif arm == "E":
            # Real Strategic Brain (3B) plan + 1 specialist worker (1.5B)
            plan = ollama_gen("qwen2.5-coder:3b", f"Give a 1-sentence instruction for a worker to accurately answer: {prompt}", 48)
            w = ollama_gen("qwen2.5-coder:1.5b", f"Strategic instruction: {plan['text']}\nUser question: {prompt}\nGive exact concise answer.", 64)
            answer = w["text"]
            p_tok = plan["prompt_tokens"] + w["prompt_tokens"]
            e_tok = plan["eval_tokens"] + w["eval_tokens"]
            model_calls = 2
            models_used = ["qwen2.5-coder:3b", "qwen2.5-coder:1.5b"]
        elif arm == "F":
            # Real Strategic Brain (3B) + 2 sequential specialist workers (1.5B)
            w1 = ollama_gen("qwen2.5-coder:1.5b", f"Draft exact answer: {prompt}", 48)
            w2 = ollama_gen("qwen2.5-coder:1.5b", f"Check and refine this draft for '{prompt}': {w1['text']}", 48)
            syn = ollama_gen("qwen2.5-coder:3b", f"Final verified answer for '{prompt}' given worker outputs:\n1: {w1['text']}\n2: {w2['text']}", 48)
            answer = syn["text"]
            p_tok = w1["prompt_tokens"] + w2["prompt_tokens"] + syn["prompt_tokens"]
            e_tok = w1["eval_tokens"] + w2["eval_tokens"] + syn["eval_tokens"]
            model_calls = 3
            models_used = ["qwen2.5-coder:3b", "qwen2.5-coder:1.5b"]
        elif arm == "G":
            # Real Strategic Brain (3B) + 2 concurrent/interleaved workers (1.5B)
            with concurrent.futures.ThreadPoolExecutor(max_workers=2) as ex:
                f1 = ex.submit(ollama_gen, "qwen2.5-coder:1.5b", f"Worker 1 (Direct Solver): {prompt}", 48)
                f2 = ex.submit(ollama_gen, "qwen2.5-coder:1.5b", f"Worker 2 (Independent Check): {prompt}", 48)
                w1, w2 = f1.result(), f2.result()
            syn = ollama_gen("qwen2.5-coder:3b", f"Synthesize the exact correct answer for '{prompt}' from:\nW1: {w1['text']}\nW2: {w2['text']}", 48)
            answer = syn["text"]
            p_tok = w1["prompt_tokens"] + w2["prompt_tokens"] + syn["prompt_tokens"]
            e_tok = w1["eval_tokens"] + w2["eval_tokens"] + syn["eval_tokens"]
            model_calls = 3
            models_used = ["qwen2.5-coder:3b", "qwen2.5-coder:1.5b"]
        elif arm == "H":
            # Hierarchical execution with collective memory + independent verification via orchestra-core OHIC (BALANCED)
            rep = run_core(["omega", "ohic-run", json.dumps({"prompt": prompt, "profile": "BALANCED", "strict_offline": True, "live_ollama": True, "requested_concurrency": 2})], state_dir)
            answer = rep["final_synthesis"]
            for tr in rep["model_call_traces"]:
                p_tok += int(tr.get("prompt_tokens", 0))
                e_tok += int(tr.get("eval_tokens", 0))
                model_calls += 1
            for n in rep["task_dag"]:
                tool_calls += len(n.get("tool_results", []))
            verif_calls = len(rep["task_dag"])
            models_used = sorted(list({tr["model"] for tr in rep["model_call_traces"]}))
        elif arm == "I":
            # Full adaptive V18.1 OMEGA architecture via orchestra-core OHIC (OMEGA)
            rep = run_core(["omega", "ohic-run", json.dumps({"prompt": prompt, "profile": "OMEGA", "strict_offline": True, "live_ollama": True, "requested_concurrency": 2})], state_dir)
            answer = rep["final_synthesis"]
            for tr in rep["model_call_traces"]:
                p_tok += int(tr.get("prompt_tokens", 0))
                e_tok += int(tr.get("eval_tokens", 0))
                model_calls += 1
            for n in rep["task_dag"]:
                tool_calls += len(n.get("tool_results", []))
            verif_calls = len(rep["task_dag"])
            models_used = sorted(list({tr["model"] for tr in rep["model_call_traces"]}))
    except Exception as ex:
        err = str(ex)

    wall_ms = round((time.perf_counter() - t0) * 1000, 1)
    passed = evaluate_answer(task, answer) if err is None else False
    return {
        "arm": arm,
        "task_id": task["task_id"],
        "category": task["category"],
        "track": task["track"],
        "passed": passed,
        "wall_ms": wall_ms,
        "prompt_tokens": p_tok,
        "eval_tokens": e_tok,
        "model_calls": model_calls,
        "tool_calls": tool_calls,
        "verification_calls": verif_calls,
        "models_used": models_used,
        "avail_ram_mib": avail_ram_mib(),
        "error": err,
        "answer_preview": answer[:180],
    }


def summarize_results(tasks: list[dict]) -> dict:
    records = []
    if RAW_LOG.is_file():
        for line in RAW_LOG.read_text(encoding="utf-8").splitlines():
            if line.strip():
                records.append(json.loads(line))
    by_arm: dict[str, list[dict]] = {a: [] for a in "ABCDEFGHI"}
    for r in records:
        if r["arm"] in by_arm:
            by_arm[r["arm"]].append(r)

    arms_summary = []
    for a in "ABCDEFGHI":
        rows = by_arm[a]
        pure = [r for r in rows if r["track"] == "pure_reasoning"]
        sys_t = [r for r in rows if r["track"] == "tool_and_system"]
        p_ok = sum(1 for r in pure if r["passed"])
        s_ok = sum(1 for r in sys_t if r["passed"])
        tot_ok = p_ok + s_ok
        tot = len(rows)
        arms_summary.append({
            "arm": a,
            "completed_tasks": tot,
            "target_tasks": len(tasks),
            "complete": tot == len(tasks),
            "pure_reasoning_passed": f"{p_ok}/{len(pure)}",
            "pure_reasoning_pct": round(p_ok / len(pure) * 100, 1) if pure else 0.0,
            "tool_and_system_passed": f"{s_ok}/{len(sys_t)}",
            "tool_and_system_pct": round(s_ok / len(sys_t) * 100, 1) if sys_t else 0.0,
            "total_passed": f"{tot_ok}/{tot}",
            "overall_pct": round(tot_ok / tot * 100, 1) if tot else 0.0,
            "wilson_95_ci_pct": wilson_ci(tot_ok, tot),
            "avg_wall_ms": round(sum(r["wall_ms"] for r in rows) / tot, 1) if tot else 0.0,
            "total_prompt_tokens": sum(r["prompt_tokens"] for r in rows),
            "total_eval_tokens": sum(r["eval_tokens"] for r in rows),
            "total_model_calls": sum(r["model_calls"] for r in rows),
        })

    all_complete = all(x["complete"] for x in arms_summary)
    summary = {
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "status": "COMPLETE" if all_complete else "PARTIAL_RESUMABLE_CHECKPOINT",
        "frozen_dataset": str(TASKS_PATH),
        "total_frozen_tasks": len(tasks),
        "model_digests": MODEL_DIGESTS,
        "arms": arms_summary,
    }
    SUMMARY_OUT.write_text(json.dumps(summary, indent=2), encoding="utf-8")
    return summary


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--arms", default="A,B,C,D,E,F,G,H,I")
    parser.add_argument("--max-tasks", type=int, default=100)
    args = parser.parse_args()

    data = json.loads(TASKS_PATH.read_text(encoding="utf-8"))
    tasks = data["tasks"][: args.max_tasks]
    done_keys: set[tuple[str, str]] = set()
    if RAW_LOG.is_file():
        for line in RAW_LOG.read_text(encoding="utf-8").splitlines():
            if line.strip():
                obj = json.loads(line)
                done_keys.add((obj["arm"], obj["task_id"]))

    arms = [a.strip().upper() for a in args.arms.split(",") if a.strip()]
    with tempfile.TemporaryDirectory(prefix="orch-v18.1-tourn-") as tmp:
        sdir = Path(tmp)
        for arm in arms:
            for t in tasks:
                if (arm, t["task_id"]) in done_keys:
                    continue
                rec = run_arm_on_task(arm, t, sdir)
                with open(RAW_LOG, "a", encoding="utf-8") as f:
                    f.write(json.dumps(rec) + "\n")
                print(f"[Arm {arm} | {t['task_id']}] pass={rec['passed']} wall={rec['wall_ms']}ms calls={rec['model_calls']}", flush=True)

    summary = summarize_results(data["tasks"])
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
