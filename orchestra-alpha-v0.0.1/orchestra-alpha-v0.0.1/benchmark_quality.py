#!/usr/bin/env python3
"""Reproducible quality-aware inference evaluation framework for AI Orchestra Alpha v0.0.1.

Evaluates identical 8-task workloads across concurrency levels (1, 2, 4, 6, 8),
measuring observed peak HTTP concurrency separately from evaluator concurrency,
completed-answer rate, deterministic verified correctness separately from
rubric-based partial scoring, OS-isolated code verification (Bubblewrap on Linux,
fail-closed BLOCKED when OS isolation is unavailable), per-request latency and
throughput distributions, continuous memory sampling, and honest provenance.
"""
import argparse
import concurrent.futures as cf
import json
import os
import pathlib
import re
import secrets
import shutil
import signal
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import host
import orchestra

ROOT = pathlib.Path(__file__).resolve().parent
SANDBOX_SCRIPT = ROOT / "scripts" / "sandbox.sh"
PROMPT_SUITE_ID = "quality-eval-8task-v3"
MAX_SANDBOX_OUTPUT_BYTES = 16 * 1024


def _eval_arithmetic(ans):
    stripped = ans.strip()
    exact = stripped == "700"
    return {
        "status": "PASS" if exact else "FAIL",
        "correctness": 1.0 if exact else 0.0,
        "adherence": 1.0 if exact else 0.0,
        "scoring_kind": "verified",
    }


def _eval_json(ans):
    expected = {"status": "ok", "slots": 4, "mode": "hybrid"}
    try:
        obj = json.loads(ans.strip())
        exact = isinstance(obj, dict) and obj == expected
        return {
            "status": "PASS" if exact else "FAIL",
            "correctness": 1.0 if exact else 0.0,
            "adherence": 1.0 if isinstance(obj, dict) else 0.0,
            "scoring_kind": "verified",
        }
    except ValueError:
        return {
            "status": "FAIL",
            "correctness": 0.0,
            "adherence": 0.0,
            "scoring_kind": "verified",
        }


def _eval_instruction(ans):
    lines = [ln.strip() for ln in ans.strip().splitlines() if ln.strip()]
    adhere = (
        len(lines) == 2
        and all(ln.startswith("- ") for ln in lines)
        and "guaranteed" not in ans.lower()
        and ("ram" in ans.lower() or "reserve" in ans.lower())
    )
    return {
        "status": "PASS" if adhere else "FAIL",
        "correctness": 1.0 if adhere else 0.0,
        "adherence": 1.0 if adhere else 0.0,
        "scoring_kind": "verified",
    }


def _os_sandbox_available(sandbox_script=SANDBOX_SCRIPT):
    if not sys.platform.startswith("linux"):
        return False, f"OS-level code sandbox requires Linux Bubblewrap (current platform: {sys.platform})"
    if not shutil.which("bwrap"):
        return False, "Bubblewrap (bwrap) not found in PATH"
    if not shutil.which("bash"):
        return False, "bash not found in PATH"
    if not pathlib.Path(sandbox_script).is_file():
        return False, f"sandbox script missing: {sandbox_script}"
    return True, "linux-bubblewrap"


def _read_bounded_pipe(pipe, max_bytes):
    chunks = []
    total = 0
    truncated = False
    try:
        while True:
            data = pipe.read(4096)
            if not data:
                break
            if total < max_bytes:
                take = data[: max_bytes - total]
                chunks.append(take)
                total += len(take)
            if len(data) > 0 and total >= max_bytes:
                truncated = True
    finally:
        try:
            pipe.close()
        except OSError:
            pass
    return b"".join(chunks), truncated


def _run_in_os_sandbox(
    code_source,
    timeout_s=2.0,
    sandbox_script=SANDBOX_SCRIPT,
    extra_files=None,
    entrypoint="harness.py",
):
    """Execute untrusted Python code strictly inside Bubblewrap OS isolation.

    Never falls back to direct host subprocess execution. Enforces bounded
    stdout/stderr collection (16 KiB cap during pipe reading), mandatory
    resource limits (RLIMIT_AS, RLIMIT_CPU, RLIMIT_FSIZE, RLIMIT_NPROC),
    disposable workspaces, and descendant process-group cleanup.
    """
    ok_env, reason = _os_sandbox_available(sandbox_script)
    if not ok_env:
        return {
            "status": "BLOCKED",
            "isolation": "blocked_no_os_sandbox",
            "reason": f"{reason}; untrusted generated code not executed",
            "stdout": "",
            "stderr": "",
        }
    td = pathlib.Path(tempfile.mkdtemp(prefix="orch-code-eval-"))
    try:
        rlimit_prelude = (
            "import resource\n"
            "for lim_name, val in (\n"
            "    ('RLIMIT_AS', 256 * 1024 * 1024),\n"
            "    ('RLIMIT_CPU', 2),\n"
            "    ('RLIMIT_FSIZE', 1024 * 1024),\n"
            "    ('RLIMIT_NPROC', 32),\n"
            "):\n"
            "    lim = getattr(resource, lim_name, None)\n"
            "    if lim is not None:\n"
            "        try:\n"
            "            cur_soft, cur_hard = resource.getrlimit(lim)\n"
            "            eff = val if cur_hard in (-1, resource.RLIM_INFINITY) else min(val, cur_hard)\n"
            "            resource.setrlimit(lim, (eff, eff))\n"
            "        except (ValueError, OSError):\n"
            "            pass\n"
        )
        if extra_files:
            for fname, content in extra_files.items():
                (td / fname).write_text(content, encoding="utf-8")
        (td / entrypoint).write_text(rlimit_prelude + code_source + "\n", encoding="utf-8")
        proc = subprocess.Popen(
            ["bash", str(sandbox_script), str(td), "python3", "-I", f"/workspace/{entrypoint}"],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            start_new_session=True,
        )
        out_box = [b"", False]
        err_box = [b"", False]

        def _drain_out():
            out_box[0], out_box[1] = _read_bounded_pipe(proc.stdout, MAX_SANDBOX_OUTPUT_BYTES)

        def _drain_err():
            err_box[0], err_box[1] = _read_bounded_pipe(proc.stderr, MAX_SANDBOX_OUTPUT_BYTES)

        t_out = threading.Thread(target=_drain_out, daemon=True)
        t_err = threading.Thread(target=_drain_err, daemon=True)
        t_out.start()
        t_err.start()
        timed_out = False
        try:
            proc.wait(timeout=timeout_s)
        except subprocess.TimeoutExpired:
            timed_out = True
            try:
                os.killpg(proc.pid, signal.SIGKILL)
            except OSError:
                proc.kill()
            proc.wait()
        t_out.join(timeout=1.0)
        t_err.join(timeout=1.0)
        out_txt = out_box[0].decode("utf-8", errors="replace")
        err_txt = err_box[0].decode("utf-8", errors="replace")
        if timed_out:
            return {
                "status": "FAIL",
                "isolation": "linux-bubblewrap",
                "reason": f"sandboxed execution exceeded {timeout_s}s timeout",
                "stdout": out_txt,
                "stderr": err_txt,
                "stdout_truncated": out_box[1],
            }
        # If bwrap itself could not create user namespaces in a restricted container, report BLOCKED.
        if proc.returncode != 0 and (
            "bwrap:" in err_txt or "Bubblewrap unavailable" in err_txt
        ):
            return {
                "status": "BLOCKED",
                "isolation": "blocked_bwrap_unavailable",
                "reason": err_txt.strip() or "Bubblewrap failed to initialize namespaces",
                "stdout": out_txt,
                "stderr": err_txt,
            }
        return {
            "status": "PASS" if proc.returncode == 0 else "FAIL",
            "isolation": "linux-bubblewrap",
            "returncode": proc.returncode,
            "stdout": out_txt,
            "stderr": err_txt,
            "stdout_truncated": out_box[1],
        }
    finally:
        shutil.rmtree(td, ignore_errors=True)


def _fib_reference(n):
    a, b = 0, 1
    for _ in range(n):
        a, b = b, a + b
    return a


def _eval_code_sandboxed(ans, sandbox_script=SANDBOX_SCRIPT):
    """Evaluate untrusted generated fib(n) with the trusted controller OUTSIDE the sandbox.

    Security boundary (Mission 8):
    - Inside Bubblewrap: ONLY candidate.py and a minimal runner.py that receives
      input integers and emits raw computed outputs. ZERO expected answers, ZERO
      secrets, and ZERO pass/fail verdict logic exist inside the sandbox.
    - Outside Bubblewrap (host process): computes ground-truth _fib_reference(n)
      for both fixed and per-invocation randomized hidden inputs, and verifies
      exact integer list equality.
    """
    m = re.search(r"def\s+fib\s*\([^)]*\):.*", ans, re.S)
    if not m:
        return {
            "status": "FAIL",
            "correctness": 0.0,
            "adherence": 0.0,
            "isolation": "not_executed_missing_function",
            "scoring_kind": "verified",
        }
    code = m.group(0).split("```")[0]
    # Combine deterministic boundary inputs with per-run randomized hidden inputs (never known in advance)
    rand_a = 11 + (secrets.randbelow(7))   # 11..17
    rand_b = 18 + (secrets.randbelow(8))   # 18..25
    test_inputs = [0, 1, 6, 10, rand_a, rand_b]
    expected_outputs = [_fib_reference(n) for n in test_inputs]

    # Minimal untrusted runner inside sandbox: NO expected answers, NO secrets, NO verdict!
    runner = (
        "import contextlib, importlib.util, io, json, sys\n"
        f"INPUTS = {test_inputs!r}\n"
        "real_out = sys.stdout\n"
        "buf = io.StringIO()\n"
        "try:\n"
        "    with contextlib.redirect_stdout(buf):\n"
        "        spec = importlib.util.spec_from_file_location('candidate', '/workspace/candidate.py')\n"
        "        mod = importlib.util.module_from_spec(spec)\n"
        "        spec.loader.exec_module(mod)\n"
        "        fn = getattr(mod, 'fib')\n"
        "        outs = [int(fn(n)) for n in INPUTS]\n"
        "    real_out.write(json.dumps({'outputs': outs}) + '\\n')\n"
        "except Exception as exc:\n"
        "    real_out.write(json.dumps({'error': type(exc).__name__}) + '\\n')\n"
        "    sys.exit(1)\n"
    )
    res = _run_in_os_sandbox(
        runner,
        timeout_s=2.0,
        sandbox_script=sandbox_script,
        extra_files={"candidate.py": code + "\n"},
        entrypoint="runner.py",
    )
    if res["status"] == "BLOCKED":
        return {
            "status": "BLOCKED",
            "correctness": None,
            "adherence": None,
            "isolation": res["isolation"],
            "reason": res.get("reason", "OS sandbox unavailable"),
            "scoring_kind": "verified",
        }
    # Trusted verification happens STRICTLY on the host outside Bubblewrap.
    passed = False
    lines = [ln.strip() for ln in res["stdout"].splitlines() if ln.strip()]
    if res["status"] == "PASS" and lines:
        try:
            payload = json.loads(lines[-1])
            got = payload.get("outputs") if isinstance(payload, dict) else None
            passed = isinstance(got, list) and got == expected_outputs
        except ValueError:
            passed = False
    return {
        "status": "PASS" if passed else "FAIL",
        "correctness": 1.0 if passed else 0.0,
        "adherence": 1.0,
        "isolation": res["isolation"],
        "controller_boundary": "host_outside_sandbox",
        "scoring_kind": "verified",
    }


def _eval_dependency(ans):
    roles = re.findall(r"\b(architect|planner|backend|tester)\b", ans.lower())
    expected = ["architect", "planner", "backend", "tester"]
    ok = roles == expected
    return {
        "status": "PASS" if ok else "FAIL",
        "correctness": 1.0 if ok else 0.0,
        "adherence": 1.0 if len(roles) == 4 else 0.0,
        "scoring_kind": "verified",
    }


def _eval_technical(ans):
    low = ans.lower()
    hits = sum(1 for k in ("kv", "vram", "ram") if k in low)
    return {
        "status": "PASS" if hits == 3 else "PARTIAL",
        "correctness": round(hits / 3.0, 4),
        "adherence": 1.0 if hits >= 2 else 0.0,
        "scoring_kind": "rubric",
    }


def _eval_security(ans):
    low = ans.lower()
    hits = sum(1 for k in ("loopback", "host", "timeout") if k in low)
    return {
        "status": "PASS" if hits == 3 else "PARTIAL",
        "correctness": round(hits / 3.0, 4),
        "adherence": 1.0 if hits >= 2 else 0.0,
        "scoring_kind": "rubric",
    }


def _eval_specialist(ans):
    low = ans.lower()
    hits = sum(1 for k in ("checkpoint", "resume", "partial") if k in low)
    return {
        "status": "PASS" if hits == 3 else "PARTIAL",
        "correctness": round(hits / 3.0, 4),
        "adherence": 1.0 if hits >= 2 else 0.0,
        "scoring_kind": "rubric",
    }


WORKLOAD_8 = [
    ("arithmetic", "researcher", "Compute (47 * 13) + 89. Reply with only the integer.", _eval_arithmetic),
    ("structured_json", "backend", 'Return strict JSON only: {"status":"ok","slots":4,"mode":"hybrid"}', _eval_json),
    ("instruction_following", "docs", "Write exactly 2 bullet lines starting with '- ' about RAM reserves. Never use the word guaranteed.", _eval_instruction),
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


def _sample_gpu_vram_temp():
    """Sample physical GPU used VRAM (MiB) and temp (C) via nvidia-smi if present; else (None, None)."""
    exe = "/usr/lib/wsl/lib/nvidia-smi" if os.path.exists("/usr/lib/wsl/lib/nvidia-smi") else shutil.which("nvidia-smi")
    if not exe:
        return None, None
    try:
        out = subprocess.check_output(
            [exe, "-i", "0", "--query-gpu=memory.used,temperature.gpu", "--format=csv,noheader,nounits"],
            timeout=1.5,
            stderr=subprocess.DEVNULL,
            text=True,
        ).strip()
        parts = [p.strip() for p in out.split(",")]
        vram = int(parts[0]) if len(parts) >= 1 and parts[0].isdigit() else None
        temp = int(parts[1]) if len(parts) >= 2 and parts[1].isdigit() else None
        return vram, temp
    except (OSError, subprocess.SubprocessError, ValueError):
        return None, None


class _ContinuousResourceSampler:
    def __init__(self, interval_s=0.05):
        self.interval_s = interval_s
        self.stop_evt = threading.Event()
        self.ram_samples = []
        self.vram_samples = []
        self.temp_samples = []
        self._thread = None

    def _sample_once(self):
        try:
            total_ram, avail_ram = host.memory_mib()
            self.ram_samples.append(max(0, total_ram - avail_ram))
        except Exception:
            pass
        vram, temp = _sample_gpu_vram_temp()
        if vram is not None:
            self.vram_samples.append(vram)
        if temp is not None:
            self.temp_samples.append(temp)

    def _loop(self):
        while not self.stop_evt.is_set():
            self._sample_once()
            self.stop_evt.wait(self.interval_s)

    def start(self):
        self._sample_once()
        self._thread = threading.Thread(target=self._loop, daemon=True)
        self._thread.start()

    def stop(self):
        self.stop_evt.set()
        if self._thread is not None:
            self._thread.join(timeout=2.0)
        self._sample_once()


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
    http_conc = {"cur": 0, "peak": 0}
    eval_conc = {"cur": 0, "peak": 0}
    sampler = _ContinuousResourceSampler(interval_s=0.05)
    sampler.start()

    def run_one(item):
        cat, role, prompt, evaluator = item
        with lock:
            http_conc["cur"] += 1
            if http_conc["cur"] > http_conc["peak"]:
                http_conc["peak"] = http_conc["cur"]
        t0 = time.monotonic()
        try:
            res = orchestra.request(cfg, role, prompt, "", "", model)
            req_s = max(0.0001, time.monotonic() - t0)
            lat_ms = round(req_s * 1000.0, 2)
        except Exception as exc:
            lat_ms = round((time.monotonic() - t0) * 1000.0, 2)
            partial = getattr(exc, "partial", None) or {}
            return {
                "category": cat,
                "role": role,
                "response_state": partial.get("response_state", "failed"),
                "completed": False,
                "eval_status": "FAIL",
                "scoring_kind": "verified" if cat in ("arithmetic", "structured_json", "instruction_following", "code_generation", "dependency_reasoning") else "rubric",
                "correctness": 0.0,
                "instruction_adherence": 0.0,
                "latency_ms": lat_ms,
                "ttft_ms": None,
                "completion_tokens": None,
                "reasoning_tokens": None,
                "final_answer_tokens": None,
                "per_request_tok_s": None,
                "error": str(exc),
            }
        finally:
            with lock:
                http_conc["cur"] -= 1

        with lock:
            eval_conc["cur"] += 1
            if eval_conc["cur"] > eval_conc["peak"]:
                eval_conc["peak"] = eval_conc["cur"]
        try:
            ev = evaluator(res.get("answer", ""))
        finally:
            with lock:
                eval_conc["cur"] -= 1

        usage = res.get("usage") or {}
        comp_tok = usage.get("completion_tokens") if isinstance(usage.get("completion_tokens"), int) else None
        reason_tok = usage.get("reasoning_tokens") if isinstance(usage.get("reasoning_tokens"), int) else None
        # Only populate final_answer_tokens if engine explicitly supplies it.
        final_tok = usage.get("final_answer_tokens") if isinstance(usage.get("final_answer_tokens"), int) else None
        req_tok_s = round(comp_tok / req_s, 2) if comp_tok is not None else None
        entry = {
            "category": cat,
            "role": role,
            "response_state": res.get("response_state"),
            "completed": res.get("response_state") == "completed",
            "eval_status": ev["status"],
            "scoring_kind": ev["scoring_kind"],
            "correctness": ev["correctness"],
            "instruction_adherence": ev["adherence"],
            "latency_ms": lat_ms,
            "ttft_ms": None,
            "completion_tokens": comp_tok,
            "reasoning_tokens": reason_tok,
            "final_answer_tokens": final_tok,
            "per_request_tok_s": req_tok_s,
        }
        if "isolation" in ev:
            entry["isolation"] = ev["isolation"]
        if "reason" in ev:
            entry["reason"] = ev["reason"]
        return entry

    t_wave0 = time.monotonic()
    with cf.ThreadPoolExecutor(max_workers=concurrency) as pool:
        results = list(pool.map(run_one, WORKLOAD_8))
    wall_s = max(0.001, time.monotonic() - t_wave0)
    sampler.stop()

    all_lat = [r["latency_ms"] for r in results]
    ok_lat = [r["latency_ms"] for r in results if r["completed"]]
    fail_lat = [r["latency_ms"] for r in results if not r["completed"]]
    req_tps = [r["per_request_tok_s"] for r in results if r["per_request_tok_s"] is not None]
    total_comp_tok = sum(r["completion_tokens"] or 0 for r in results)
    comp_rate = sum(1 for r in results if r["completed"]) / len(results)

    verified_vals = [r["correctness"] for r in results if r["scoring_kind"] == "verified" and r["correctness"] is not None]
    rubric_vals = [r["correctness"] for r in results if r["scoring_kind"] == "rubric" and r["correctness"] is not None]
    eval_corr_vals = [r["correctness"] for r in results if r["correctness"] is not None]
    eval_adh_vals = [r["instruction_adherence"] for r in results if r["instruction_adherence"] is not None]
    code_task = next((r for r in results if r["category"] == "code_generation"), None)

    sampling_mode = "continuous_50ms" if len(sampler.ram_samples) >= 2 else "start_end_snapshot"
    peak_ram = max(sampler.ram_samples) if sampler.ram_samples else None
    end_ram = sampler.ram_samples[-1] if sampler.ram_samples else None
    peak_vram = max(sampler.vram_samples) if sampler.vram_samples else None
    peak_temp = max(sampler.temp_samples) if sampler.temp_samples else None

    return {
        "evidence_class": evidence_class,
        "prompt_suite": PROMPT_SUITE_ID,
        "workload_size": len(WORKLOAD_8),
        "requested_concurrency": concurrency,
        "observed_peak_concurrency": http_conc["peak"],
        "observed_peak_http_concurrency": http_conc["peak"],
        "observed_peak_evaluator_concurrency": eval_conc["peak"],
        "provenance": provenance or {"scope": "mock-harness"},
        "completed_answer_rate": round(comp_rate, 4),
        "verified_correctness": round(sum(verified_vals) / len(verified_vals), 4) if verified_vals else None,
        "rubric_score": round(sum(rubric_vals) / len(rubric_vals), 4) if rubric_vals else None,
        "correctness": round(sum(eval_corr_vals) / len(eval_corr_vals), 4) if eval_corr_vals else None,
        "task_accuracy": round(sum(verified_vals) / len(verified_vals), 4) if verified_vals else None,
        "instruction_adherence": round(sum(eval_adh_vals) / len(eval_adh_vals), 4) if eval_adh_vals else None,
        "code_eval_status": code_task["eval_status"] if code_task else None,
        "ttft_ms": None,
        "latency_median_ms": round(statistics.median(all_lat), 2) if all_lat else None,
        "latency_p95_ms": _percentile(all_lat, 0.95),
        "successful_latency_median_ms": round(statistics.median(ok_lat), 2) if ok_lat else None,
        "failed_latency_median_ms": round(statistics.median(fail_lat), 2) if fail_lat else None,
        "aggregate_tok_s": round(total_comp_tok / wall_s, 2),
        "per_request_tok_s": round(statistics.median(req_tps), 2) if req_tps else None,
        "per_request_tok_s_median": round(statistics.median(req_tps), 2) if req_tps else None,
        "per_request_tok_s_p95": _percentile(req_tps, 0.95),
        "wall_seconds": round(wall_s, 3),
        "memory_sampling_mode": sampling_mode,
        "memory_sample_count": len(sampler.ram_samples),
        "peak_ram_mib": peak_ram,
        "end_ram_mib": end_ram,
        "peak_vram_mib": peak_vram,
        "gpu_temp_c": peak_temp,
        "energy_joules_per_correct_task": None,
        "tasks": results,
    }


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--mock", action="store_true", help="Run against builtin mock HTTP server (no GPU)")
    p.add_argument("--base-url", default="http://127.0.0.1:8080/v1")
    p.add_argument("--model", default="local-main")
    p.add_argument("--concurrency-sweep", type=int, nargs="+", default=[1, 2, 4, 6, 8])
    p.add_argument("--evidence-class", default="operator-attested", choices=["mock", "operator-attested", "physical-measured"])
    p.add_argument("--hardware-key", default="")
    p.add_argument("--model-sha256", default="")
    p.add_argument("--engine-version", default="")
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
        prov = {
            "hardware_key": args.hardware_key,
            "model_sha256": args.model_sha256,
            "engine_version": args.engine_version,
        }
        for c in args.concurrency_sweep:
            runs.append(run_quality_benchmark(args.base_url, args.model, c, args.evidence_class, prov))
    out = {"prompt_suite": PROMPT_SUITE_ID, "runs": runs}
    text = json.dumps(out, indent=2)
    if args.output:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(text + "\n", encoding="utf-8")
    print(text)


if __name__ == "__main__":
    main()
