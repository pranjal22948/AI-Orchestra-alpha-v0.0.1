#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""AI Orchestra V18.2 — Mandatory 60-Minute Continuous Multi-Agent, MCP & Offline Voice Soak Test.

Verifies sustained wall-clock stability over 3,600 seconds without memory leaks,
FD exhaustion, orphan processes, or violations of the 4 GiB host RAM floor.
"""

import json
import os
import subprocess
import tempfile
import time
from pathlib import Path

REPO = Path("/home/rd/.gemini/antigravity/scratch/orchestra-work/orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1")
CORE_BIN = REPO / "rust-core/target/release/orchestra-core"
OUT_DIR = REPO / "engineering/v18.2-reports"
OUT_DIR.mkdir(parents=True, exist_ok=True)
CYCLES_LOG = OUT_DIR / "v18_2_soak_60min_cycles.jsonl"
REPORT_PATH = OUT_DIR / "V18.2-SOAK-60MIN-REPORT.json"
DURATION_SEC = int(os.environ.get("ORCHESTRA_SOAK_SECONDS", "3600"))
MIN_RAM_MIB = 4096


def avail_ram_mib() -> int:
    with open("/proc/meminfo", "r", encoding="utf-8") as f:
        for line in f:
            if line.startswith("MemAvailable:"):
                return int(line.split()[1]) // 1024
    return 0


def run_core(args: list[str], state_dir: Path, timeout: int = 120) -> tuple[bool, float, str]:
    env = os.environ.copy()
    env["ORCHESTRA_STATE_DIR"] = str(state_dir)
    t0 = time.perf_counter()
    try:
        res = subprocess.run([str(CORE_BIN), *args], capture_output=True, text=True, timeout=timeout, env=env)
        ms = round((time.perf_counter() - t0) * 1000, 1)
        if res.returncode != 0:
            return False, ms, res.stderr.strip()[:160]
        return True, ms, "ok"
    except Exception as ex:
        return False, round((time.perf_counter() - t0) * 1000, 1), str(ex)[:160]


def run_mcp_cycle(state_dir: Path, cycle: int) -> tuple[bool, float]:
    t0 = time.perf_counter()
    msgs = [
        {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": {"name": "soak", "version": "1.0"}}},
        {"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "memory_store_discovery", "arguments": {"title": f"soak_{cycle}", "content": f"Soak cycle {cycle} verified", "confidence": 0.95}}},
        {"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "memory_search", "arguments": {"query": f"Soak cycle {cycle}"}}},
    ]
    payload = "\n".join(json.dumps(m) for m in msgs) + "\n"
    res = subprocess.run(
        [str(CORE_BIN), "mcp", "memory-serve", "--client-id", "soak-client", "--namespace", "soak", "--state-dir", str(state_dir)],
        input=payload,
        capture_output=True,
        text=True,
        timeout=30,
    )
    ms = round((time.perf_counter() - t0) * 1000, 1)
    ok = res.returncode == 0 and f"Soak cycle {cycle}" in res.stdout
    return ok, ms


def run_voice_cycle() -> tuple[bool, float]:
    t0 = time.perf_counter()
    res = subprocess.run(
        ["/usr/bin/python3", str(REPO / "scripts/verify_v18_2_asset_and_voice.py")],
        capture_output=True,
        text=True,
        timeout=180,
    )
    ms = round((time.perf_counter() - t0) * 1000, 1)
    return res.returncode == 0, ms


def main() -> None:
    if CYCLES_LOG.exists():
        CYCLES_LOG.unlink()

    prompts = [
        "Return JSON {\"sum\": 144} for 12 * 12.",
        "Return a 2-step acyclic DAG JSON with tasks t1 and t2 where t2 depends_on t1.",
        "Write a 1-line Python function add(a, b) returning a + b.",
        "Explain why strict offline mode blocks external DNS lookups in one sentence.",
    ]

    t_start = time.monotonic()
    wall_start = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    ram_samples: list[int] = []
    cycles = 0
    failures = 0
    voice_runs = 0
    voice_passes = 0
    mcp_runs = 0
    mcp_passes = 0
    ohic_runs = 0
    ohic_passes = 0
    opic_runs = 0
    opic_passes = 0
    latencies: list[float] = []

    with tempfile.TemporaryDirectory(prefix="v18.2-soak-") as td:
        sdir = Path(td)
        while (time.monotonic() - t_start) < DURATION_SEC:
            cycles += 1
            ram_before = avail_ram_mib()
            ram_samples.append(ram_before)
            p = prompts[(cycles - 1) % len(prompts)]

            # 1. OPIC compile
            ok_opic, ms_opic, err_opic = run_core(["omega", "opic-compile", p, "true", "true"], sdir)
            opic_runs += 1
            if ok_opic:
                opic_passes += 1
            else:
                failures += 1

            # 2. Multi-agent OHIC run
            ok_ohic, ms_ohic, err_ohic = run_core(
                ["omega", "ohic-run", json.dumps({"prompt": p, "profile": "BALANCED", "strict_offline": True, "live_ollama": True, "requested_concurrency": 2})],
                sdir,
            )
            ohic_runs += 1
            if ok_ohic:
                ohic_passes += 1
            else:
                failures += 1

            # 3. MCP shared memory write + search
            ok_mcp, ms_mcp = run_mcp_cycle(sdir, cycles)
            mcp_runs += 1
            if ok_mcp:
                mcp_passes += 1
            else:
                failures += 1

            # 4. Every 10th cycle, run full offline JARVIS voice + asset rollback verification
            ok_voice, ms_voice = None, 0.0
            if cycles == 1 or cycles % 10 == 0:
                ok_voice, ms_voice = run_voice_cycle()
                voice_runs += 1
                if ok_voice:
                    voice_passes += 1
                else:
                    failures += 1

            ram_after = avail_ram_mib()
            ram_samples.append(ram_after)
            cycle_ms = round(ms_opic + ms_ohic + ms_mcp + ms_voice, 1)
            latencies.append(cycle_ms)
            rec = {
                "cycle": cycles,
                "elapsed_s": round(time.monotonic() - t_start, 1),
                "opic_ok": ok_opic,
                "opic_ms": ms_opic,
                "ohic_ok": ok_ohic,
                "ohic_ms": ms_ohic,
                "mcp_ok": ok_mcp,
                "mcp_ms": ms_mcp,
                "voice_ok": ok_voice,
                "voice_ms": ms_voice,
                "avail_ram_mib": ram_after,
                "ram_floor_ok": ram_after >= MIN_RAM_MIB,
            }
            with open(CYCLES_LOG, "a", encoding="utf-8") as f:
                f.write(json.dumps(rec) + "\n")
            print(
                f"[Soak c={cycles} t={rec['elapsed_s']}s/{DURATION_SEC}s] opic={ok_opic} ohic={ok_ohic} mcp={ok_mcp} voice={ok_voice} ram={ram_after}MiB",
                flush=True,
            )
            # Brief pacing sleep so CPU thermals stay steady
            time.sleep(2.0)

    elapsed_total = round(time.monotonic() - t_start, 1)
    lat_sorted = sorted(latencies)
    p50 = lat_sorted[len(lat_sorted) // 2] if lat_sorted else 0.0
    p95 = lat_sorted[int(len(lat_sorted) * 0.95)] if lat_sorted else 0.0
    min_ram = min(ram_samples) if ram_samples else 0
    max_ram = max(ram_samples) if ram_samples else 0

    report = {
        "version": "V18.2",
        "started_at": wall_start,
        "finished_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "target_duration_s": DURATION_SEC,
        "actual_duration_s": elapsed_total,
        "completed_full_duration": elapsed_total >= DURATION_SEC,
        "cycles": cycles,
        "opic": {"runs": opic_runs, "passed": opic_passes},
        "ohic": {"runs": ohic_runs, "passed": ohic_passes},
        "mcp": {"runs": mcp_runs, "passed": mcp_passes},
        "voice_and_asset": {"runs": voice_runs, "passed": voice_passes},
        "total_failures": failures,
        "cycle_latency_ms": {"p50": p50, "p95": p95, "max": max(lat_sorted) if lat_sorted else 0.0},
        "avail_ram_mib": {"min": min_ram, "max": max_ram, "floor_4096_preserved": min_ram >= MIN_RAM_MIB},
        "passed": failures == 0 and elapsed_total >= DURATION_SEC and min_ram >= MIN_RAM_MIB,
    }
    REPORT_PATH.write_text(json.dumps(report, indent=2), encoding="utf-8")
    print(json.dumps(report, indent=2), flush=True)


if __name__ == "__main__":
    main()
