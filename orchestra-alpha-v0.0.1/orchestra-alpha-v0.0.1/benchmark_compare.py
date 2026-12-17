#!/usr/bin/env python3
"""Reproducible CPU-only / loopback-mock comparative benchmark: Rust vs Python.

Scope: CPU-only, SQLite, JSON, SHA-256, memory copy, startup latency, and
loopback mock HTTP DAG orchestration. Never claims GPU inference speedups.
"""
import argparse
import hashlib
import json
import os
import pathlib
import platform
import socket
import sqlite3
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from contextlib import closing
from http.server import ThreadingHTTPServer

import orchestra
from mock_inference import Handler

ROOT = pathlib.Path(__file__).resolve().parent


def process_rss_mib(pid):
    """Best-effort RSS measurement in MiB for an active PID."""
    try:
        if os.name == "nt":
            out = subprocess.check_output(
                [
                    "powershell.exe",
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    f"(Get-Process -Id {int(pid)}).WorkingSet64",
                ],
                text=True,
                stderr=subprocess.DEVNULL,
                timeout=5,
            ).strip()
            return round(int(out) / 1048576.0, 2)
        status = pathlib.Path(f"/proc/{int(pid)}/status").read_text(encoding="utf-8")
        for line in status.splitlines():
            if line.startswith("VmRSS:"):
                return round(int(line.split()[1]) / 1024.0, 2)
    except (OSError, ValueError, subprocess.SubprocessError):
        return None
    return None


def measure_peak_rss_cmd(cmd, cwd=None):
    """Run cmd and sample RSS / peak working set."""
    proc = subprocess.Popen(
        cmd, cwd=cwd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
    )
    peak = None
    while proc.poll() is None:
        rss = process_rss_mib(proc.pid)
        if rss is not None:
            peak = rss if peak is None else max(peak, rss)
        time.sleep(0.01)
    proc.wait()
    return peak


def stats(samples):
    s = sorted(samples)
    n = len(s)
    p95_idx = min(n - 1, int(0.95 * (n - 1) + 0.5))
    return {
        "trials": n,
        "median": round(statistics.median(s), 4),
        "p95": round(s[p95_idx], 4),
        "min": round(s[0], 4),
        "max": round(s[-1], 4),
        "stdev": round(statistics.stdev(s), 4) if n > 1 else 0.0,
    }


def find_rust_core():
    exe = "orchestra-core.exe" if os.name == "nt" else "orchestra-core"
    candidates = [
        pathlib.Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "rust-target")) / p / exe
        for p in ("release", "debug")
    ] + [ROOT / "rust-core" / "target" / p / exe for p in ("release", "debug")]
    return next((p.resolve() for p in candidates if p.is_file()), None)


def measure_trials(fn, warmup=1, trials=5):
    for _ in range(warmup):
        fn()
    out = []
    for _ in range(trials):
        t0 = time.perf_counter()
        fn()
        out.append((time.perf_counter() - t0) * 1000.0)
    return out


def bench_python_dag(repo, cfg, state, resume=False):
    # Patch telemetry only for deterministic CPU/mock comparison
    orig = orchestra.telemetry
    orchestra.telemetry = lambda: dict(
        total=32000, ram=24000, vram=8000, temp=50, psi=0
    )
    try:
        return orchestra.run(repo, "benchmark review", cfg, "balanced", state, resume)
    finally:
        orchestra.telemetry = orig


def run_suite(trials=5):
    rust_exe = find_rust_core()
    report = {
        "scope": "CPU-only and loopback mock HTTP comparison; no GPU inference or hardware certification",
        "runner": {
            "os": platform.platform(),
            "python": platform.python_version(),
            "cpu_count": os.cpu_count(),
            "rust_core": str(rust_exe) if rust_exe else None,
        },
        "benchmarks": {},
    }

    # 1. Startup / CLI telemetry latency
    py_startup = measure_trials(
        lambda: subprocess.run(
            [sys.executable, "-c", "import orchestra; orchestra.settings()"],
            cwd=ROOT,
            check=True,
            stdout=subprocess.DEVNULL,
        ),
        warmup=1,
        trials=trials,
    )
    entry = {"python_ms": stats(py_startup)}
    if rust_exe:
        rs_startup = measure_trials(
            lambda: subprocess.run(
                [str(rust_exe), "telemetry"], check=True, stdout=subprocess.DEVNULL
            ),
            warmup=1,
            trials=trials,
        )
        entry["rust_ms"] = stats(rs_startup)
    report["benchmarks"]["startup_latency"] = entry

    # 2. Scheduler / DAG topological traversal overhead (1000 iterations in Python)
    def py_dag_walk():
        for _ in range(1000):
            done = set()
            while len(done) < len(orchestra.DAG):
                ready = [
                    r
                    for r, d in orchestra.DAG.items()
                    if r not in done and all(x in done for x in d)
                ]
                done.update(ready)

    report["benchmarks"]["scheduler_1000x_dag"] = {
        "python_ms": stats(measure_trials(py_dag_walk, warmup=1, trials=trials))
    }

    # 3. JSON serialization roundtrip (1000x settings payload)
    cfg = orchestra.settings()
    report["benchmarks"]["json_roundtrip_1000x"] = {
        "python_ms": stats(
            measure_trials(
                lambda: [json.loads(json.dumps(cfg)) for _ in range(1000)],
                warmup=1,
                trials=trials,
            )
        )
    }

    # 4. SQLite 200-event write+read roundtrip
    with tempfile.TemporaryDirectory() as td:
        db_path = pathlib.Path(td) / "bench.db"

        def py_sqlite():
            with closing(sqlite3.connect(db_path)) as db:
                db.execute(
                    "create table if not exists activity (run text, role text, status text, updated real, primary key(run,role))"
                )
                for i in range(200):
                    db.execute(
                        "insert or replace into activity values (?,?,?,?)",
                        ("bench", f"r{i}", "completed", float(i)),
                    )
                db.commit()
                db.execute("select count(*) from activity").fetchone()

        report["benchmarks"]["sqlite_200_ops"] = {
            "python_ms": stats(measure_trials(py_sqlite, warmup=1, trials=trials))
        }

    # 5. SHA-256 and cached memory copy proxy
    from short_benchmark import run as py_short

    try:
        py_cpu_trials = [py_short() for _ in range(max(3, min(trials, 5)))]
        cpu_entry = {
            "python_sha256_mib_s": stats([r["sha256_mib_s"] for r in py_cpu_trials]),
            "python_copy_mib_s": stats([r["cached_copy_mib_s"] for r in py_cpu_trials]),
        }
    except RuntimeError as e:
        cpu_entry = {"python_blocked": str(e)}
    if rust_exe:
        rs_cpu_trials = [
            json.loads(subprocess.check_output([str(rust_exe), "bench"], timeout=30))
            for _ in range(max(3, min(trials, 5)))
        ]
        if all("memory_copy_mib_s" in r for r in rs_cpu_trials):
            cpu_entry["rust_sha256_ops_s"] = stats(
                [r["sha256_operations_per_second"] for r in rs_cpu_trials]
            )
            cpu_entry["rust_copy_mib_s"] = stats(
                [r["memory_copy_mib_s"] for r in rs_cpu_trials]
            )
        else:
            cpu_entry["rust_blocked"] = rs_cpu_trials[0].get("error", "blocked")
    report["benchmarks"]["sha256_and_memcpy"] = cpu_entry

    # 6. Mock HTTP 10-role DAG throughput & resume recovery latency
    with tempfile.TemporaryDirectory() as td:
        troot = pathlib.Path(td)
        repo = troot / "repo"
        repo.mkdir()
        (troot / "config").mkdir()
        subprocess.run(["git", "init", "-q", str(repo)], check=True)
        (repo / "sample.py").write_text("print('bench')\n", encoding="utf-8")
        subprocess.run(["git", "-C", str(repo), "add", "sample.py"], check=True)
        srv = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        srv.fail = False
        srv.delay = 0.0
        th = threading.Thread(target=srv.serve_forever, daemon=True)
        th.start()
        try:
            bcfg = orchestra.settings()
            bcfg["base_url"] = f"http://127.0.0.1:{srv.server_port}/v1"
            bcfg["timeout"] = 5
            (troot / "config" / "settings.json").write_text(
                json.dumps(bcfg), encoding="utf-8"
            )
            py_dag_ms = measure_trials(
                lambda: bench_python_dag(
                    repo, bcfg, troot / "py_state", resume=False
                ),
                warmup=1,
                trials=trials,
            )
            py_resume_inproc_ms = measure_trials(
                lambda: bench_python_dag(
                    repo, bcfg, troot / "py_state", resume=True
                ),
                warmup=1,
                trials=trials,
            )
            py_resume_cli_cmd = [
                sys.executable,
                "-c",
                "import orchestra, pathlib; c=orchestra.settings(); c['base_url']="
                + repr(bcfg["base_url"])
                + "; c['timeout']=5; orchestra.telemetry=lambda: dict(total=32000,ram=24000,vram=8000,temp=50,psi=0); "
                + f"orchestra.run(pathlib.Path({str(repo)!r}), 'benchmark review', c, 'balanced', pathlib.Path({str(troot/'py_state')!r}), True)",
            ]
            py_resume_cli_ms = measure_trials(
                lambda: subprocess.run(
                    py_resume_cli_cmd, cwd=ROOT, check=True, stdout=subprocess.DEVNULL
                ),
                warmup=1,
                trials=trials,
            )
            dag_entry = {"python_full_dag_ms": stats(py_dag_ms)}
            resume_entry = {
                "python_resume_inproc_ms": stats(py_resume_inproc_ms),
                "python_resume_cli_ms": stats(py_resume_cli_ms),
            }
            if rust_exe:
                cmd = [
                    str(rust_exe),
                    "run",
                    str(troot),
                    str(repo),
                    "benchmark review",
                    "eco",
                ]
                # Only run rust-core DAG benchmark if RAM reserve allows it
                hw = json.loads(
                    subprocess.check_output([str(rust_exe), "hardware"], timeout=15)
                )
                if hw.get("available", 0) >= bcfg["min_ram_mib"]:
                    rs_dag_ms = measure_trials(
                        lambda: subprocess.run(
                            cmd, check=True, stdout=subprocess.DEVNULL
                        ),
                        warmup=1,
                        trials=trials,
                    )
                    rs_resume_ms = measure_trials(
                        lambda: subprocess.run(
                            cmd + ["--resume"], check=True, stdout=subprocess.DEVNULL
                        ),
                        warmup=1,
                        trials=trials,
                    )
                    dag_entry["rust_full_dag_ms"] = stats(rs_dag_ms)
                    resume_entry["rust_resume_ms"] = stats(rs_resume_ms)
                else:
                    dag_entry["rust_full_dag_ms"] = "BLOCKED: host RAM below min_ram_mib"
                    resume_entry["rust_resume_ms"] = "BLOCKED: host RAM below min_ram_mib"
            report["benchmarks"]["mock_http_10_role_dag"] = dag_entry
            report["benchmarks"]["task_recovery_resume"] = resume_entry

            # 7. Peak process memory (MiB) for Python vs Rust CLI
            py_peak = measure_peak_rss_cmd(
                [
                    sys.executable,
                    "-c",
                    "import orchestra, pathlib; c=orchestra.settings(); c['base_url']="
                    + repr(bcfg["base_url"])
                    + "; orchestra.telemetry=lambda: dict(total=32000,ram=24000,vram=8000,temp=50,psi=0); "
                    + f"orchestra.run(pathlib.Path({str(repo)!r}), 'peak mem', c, 'balanced', pathlib.Path({str(troot/'py_peak_state')!r}))",
                ],
                cwd=ROOT,
            )
            mem_entry = {"python_dag_peak_rss_mib": py_peak}
            if rust_exe:
                hw = json.loads(
                    subprocess.check_output([str(rust_exe), "hardware"], timeout=15)
                )
                if hw.get("available", 0) >= bcfg["min_ram_mib"]:
                    mem_entry["rust_dag_peak_rss_mib"] = measure_peak_rss_cmd(
                        [
                            str(rust_exe),
                            "run",
                            str(troot),
                            str(repo),
                            "peak mem",
                            "eco",
                        ]
                    )
            report["benchmarks"]["peak_process_memory"] = mem_entry
        finally:
            srv.shutdown()
            srv.server_close()
            th.join()

    # 8. Idle monitor resource consumption (MiB RSS after 1.5s idle)
    idle_entry = {}
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        py_port = sock.getsockname()[1]
    py_mon = subprocess.Popen(
        [sys.executable, "monitor.py", "--port", str(py_port)],
        cwd=ROOT,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    try:
        time.sleep(1.5)
        idle_entry["python_monitor_idle_rss_mib"] = process_rss_mib(py_mon.pid)
    finally:
        py_mon.terminate()
        py_mon.wait(timeout=5)
    if rust_exe:
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            rs_port = sock.getsockname()[1]
        rs_mon = subprocess.Popen(
            [str(rust_exe), "monitor", str(rs_port)],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        try:
            time.sleep(1.5)
            idle_entry["rust_monitor_idle_rss_mib"] = process_rss_mib(rs_mon.pid)
        finally:
            rs_mon.terminate()
            rs_mon.wait(timeout=5)
    report["benchmarks"]["idle_monitor_memory"] = idle_entry

    return report


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--trials", type=int, default=5)
    p.add_argument("--output", type=pathlib.Path)
    a = p.parse_args()
    rep = run_suite(max(3, a.trials))
    text = json.dumps(rep, indent=2)
    if a.output:
        a.output.write_text(text + "\n", encoding="utf-8")
    print(text)


if __name__ == "__main__":
    main()
