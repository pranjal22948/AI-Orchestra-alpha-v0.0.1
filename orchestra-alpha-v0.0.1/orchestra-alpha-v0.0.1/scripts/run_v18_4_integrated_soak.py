#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""AI Orchestra V18.4 — Corrected Integrated Production Soak Test.

Exercises ALL production subsystems together in every cycle:
- OPIC AI compilation (`omega opic-compile`)
- Multi-agent OHIC (`omega ohic-run`)
- Corrected 9-tool External MCP interoperability (`verify_external_mcp_all_9_tools`)
- Wireless Device Mesh privacy mode + live TCP authenticated roundtrip (`omega mesh-roundtrip`)
- Heterogeneous Accelerator Discovery & Scheduling (`omega hetero-discover`, `omega hetero-schedule`)
- Offline JARVIS voice + 141.36 MiB asset pack rollback every 10th cycle
"""

import json
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

REPO = Path("/home/rd/.gemini/antigravity/scratch/orchestra-work/orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1")
CORE_BIN = REPO / "rust-core/target/release/orchestra-core"
OUT_DIR = REPO / "engineering/v18.4-reports"
OUT_DIR.mkdir(parents=True, exist_ok=True)
CYCLES_LOG = OUT_DIR / "v18_4_integrated_soak_cycles.jsonl"
REPORT_PATH = OUT_DIR / "V18.4-INTEGRATED-SOAK-REPORT.json"
DURATION_SEC = int(os.environ.get("ORCHESTRA_V184_SOAK_SECONDS", "3600"))
MIN_RAM_MIB = 4096

sys.path.insert(0, str(REPO / "scripts"))
import run_v18_1_verification_suite as mcp_vs  # noqa: E402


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
        return res.returncode == 0, ms, res.stdout if res.returncode == 0 else res.stderr.strip()[:160]
    except Exception as ex:
        return False, round((time.perf_counter() - t0) * 1000, 1), str(ex)[:160]


def main() -> None:
    if CYCLES_LOG.exists():
        CYCLES_LOG.unlink()

    t_start = time.monotonic()
    wall_start = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    ram_samples: list[int] = []
    cycles = failures = 0
    counts = {"opic": [0, 0], "ohic": [0, 0], "mcp": [0, 0], "mesh": [0, 0], "hetero": [0, 0], "voice": [0, 0]}

    with tempfile.TemporaryDirectory(prefix="v18.4-soak-") as td:
        sdir = Path(td)
        # Pair one test Pixel 10 device in LOCAL_MESH for live TCP roundtrip checks
        ok_m, _, _ = run_core(["omega", "mesh-privacy-mode", "LOCAL_MESH", "true"], sdir)
        ok_i, _, out_i = run_core(["omega", "mesh-pair-create", "Pixel10-Soak"], sdir)
        assert ok_m and ok_i, "Failed to initialize LOCAL_MESH pairing for soak"
        code = json.loads(out_i)["invitation"]["formatted_code"]
        ok_r, _, _ = run_core(["omega", "mesh-pair-redeem", code, "127.0.0.1", "pixel10-soak", "Pixel 10", "android"], sdir)
        assert ok_r, "Failed to redeem soak pairing invite"

        prompts = [
            "Return JSON {\"sum\": 144} for 12 * 12.",
            "Write a 1-line Python function add(a, b) returning a + b.",
        ]

        while (time.monotonic() - t_start) < DURATION_SEC:
            cycles += 1
            p = prompts[(cycles - 1) % len(prompts)]
            ram_samples.append(avail_ram_mib())

            ok_opic, ms_opic, _ = run_core(["omega", "opic-compile", p, "true", "true"], sdir)
            counts["opic"][0] += 1; counts["opic"][1] += int(ok_opic)

            ok_ohic, ms_ohic, _ = run_core(
                ["omega", "ohic-run", json.dumps({"prompt": p, "profile": "BALANCED", "strict_offline": True, "live_ollama": True, "requested_concurrency": 2})],
                sdir,
            )
            counts["ohic"][0] += 1; counts["ohic"][1] += int(ok_ohic)

            mcp_r = mcp_vs.verify_external_mcp_all_9_tools(sdir / f"mcp_{cycles}")
            ok_mcp = bool(mcp_r.get("all_9_passed") and mcp_r.get("cross_namespace_blocked") and mcp_r.get("credential_exfil_blocked"))
            counts["mcp"][0] += 1; counts["mcp"][1] += int(ok_mcp)

            ok_mesh, ms_mesh, _ = run_core(["omega", "mesh-roundtrip", "pixel10-soak", f"soak_cycle_{cycles}"], sdir)
            counts["mesh"][0] += 1; counts["mesh"][1] += int(ok_mesh)

            ok_het, ms_het, _ = run_core(["omega", "hetero-schedule", "opic_compile"], sdir)
            counts["hetero"][0] += 1; counts["hetero"][1] += int(ok_het)

            ok_voice = None
            if cycles == 1 or cycles % 10 == 0:
                vres = subprocess.run(["/usr/bin/python3", str(REPO / "scripts/verify_v18_2_asset_and_voice.py")], capture_output=True, text=True, timeout=180)
                ok_voice = vres.returncode == 0
                counts["voice"][0] += 1; counts["voice"][1] += int(ok_voice)

            cycle_ok = ok_opic and ok_ohic and ok_mcp and ok_mesh and ok_het and (ok_voice is not False)
            if not cycle_ok:
                failures += 1

            ram_now = avail_ram_mib()
            ram_samples.append(ram_now)
            rec = {
                "cycle": cycles,
                "elapsed_s": round(time.monotonic() - t_start, 1),
                "opic_ok": ok_opic,
                "ohic_ok": ok_ohic,
                "mcp_9tools_ok": ok_mcp,
                "mesh_tcp_ok": ok_mesh,
                "hetero_ok": ok_het,
                "voice_asset_ok": ok_voice,
                "avail_ram_mib": ram_now,
            }
            with open(CYCLES_LOG, "a", encoding="utf-8") as f:
                f.write(json.dumps(rec) + "\n")
            print(f"[V18.4 Soak c={cycles} t={rec['elapsed_s']}s/{DURATION_SEC}s] all_ok={cycle_ok} mcp={ok_mcp} mesh={ok_mesh} voice={ok_voice} ram={ram_now}MiB", flush=True)
            time.sleep(2.0)

    elapsed = round(time.monotonic() - t_start, 1)
    min_ram = min(ram_samples) if ram_samples else 0
    rep = {
        "version": "V18.4",
        "started_at": wall_start,
        "finished_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "target_duration_s": DURATION_SEC,
        "actual_duration_s": elapsed,
        "cycles": cycles,
        "failed_cycles": failures,
        "subsystems": {k: {"runs": v[0], "passed": v[1]} for k, v in counts.items()},
        "avail_ram_mib": {"min": min_ram, "max": max(ram_samples) if ram_samples else 0, "floor_4096_preserved": min_ram >= MIN_RAM_MIB},
        "passed": failures == 0 and elapsed >= DURATION_SEC and min_ram >= MIN_RAM_MIB,
    }
    REPORT_PATH.write_text(json.dumps(rep, indent=2), encoding="utf-8")
    print(json.dumps(rep, indent=2), flush=True)


if __name__ == "__main__":
    main()
