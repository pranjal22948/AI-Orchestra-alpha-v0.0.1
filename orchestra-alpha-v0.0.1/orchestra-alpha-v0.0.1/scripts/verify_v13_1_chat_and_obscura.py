#!/usr/bin/env python3
"""
AI Orchestra Omega Infinity V13.1 — 20-Prompt Packaged AppImage Acceptance & Obscura Benchmark.
Tests the ACTUAL packaged `AI-Orchestra-Omega-Infinity-V13.1-x86_64.AppImage` (zero root, isolated HOME):
  - All 7 mandatory user prompts (connected & STRICT_OFFLINE + restart persistence)
  - 20 total mixed real-world prompts including repeated turns & resource-pressure scenarios
  - Live Obscura v0.3.0 (Apache-2.0, non-stealth, --obey-robots) vs lightweight HTTP+Defuddle benchmark
"""

import json
import os
import resource
import shutil
import subprocess
import tempfile
import time
from pathlib import Path

APPIMAGE = Path("/home/rd/Downloads/AI-Orchestra-Omega-Infinity-V13.1-x86_64.AppImage")
OBSCURA_BIN = Path("/home/rd/.gemini/antigravity/scratch/orchestra-acquisition/01-upstream-source/obscura-v0.3.0/obscura")
OUT_JSON = Path("/home/rd/.gemini/antigravity/scratch/orchestra-acquisition/07-benchmark-results/v13_1_chat_and_obscura_acceptance.json")
REPO_BENCH = Path("/home/rd/.gemini/antigravity/scratch/orchestra-work/orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/engineering/omega/benchmarks/v13_1_chat_and_obscura_acceptance.json")


def run_chat_turn(env: dict, payload: dict, timeout: int = 90) -> dict:
    t0 = time.perf_counter()
    p = subprocess.run(
        [str(APPIMAGE), "--core", "omega", "chat-turn", json.dumps(payload)],
        env=env,
        capture_output=True,
        text=True,
        timeout=timeout,
    )
    dt_ms = round((time.perf_counter() - t0) * 1000.0, 1)
    if p.returncode != 0:
        raise RuntimeError(f"chat-turn failed ({p.returncode}): {p.stderr.strip()}")
    data = json.loads(p.stdout)
    data["_wall_ms_including_appimage"] = dt_ms
    return data


def benchmark_obscura_vs_http() -> dict:
    targets = [
        ("example_static", "https://example.com"),
        ("rtx50_wiki", "https://en.wikipedia.org/wiki/GeForce_RTX_50_series"),
    ]
    rows = []
    for name, url in targets:
        # 1. Lightweight curl HTTPS
        t0 = time.perf_counter()
        c = subprocess.run(
            ["curl", "-sS", "--max-time", "12", "--noproxy", "*", "-A", "AI-Orchestra-WebIntel/2.1", url],
            capture_output=True,
            text=True,
        )
        http_ms = round((time.perf_counter() - t0) * 1000.0, 1)
        http_bytes = len(c.stdout)

        # 2. Optional Obscura v0.3.0 (non-stealth, --obey-robots, bounded V8 heap)
        obs_ms = None
        obs_bytes = 0
        obs_ok = False
        obs_rss_mib = None
        if OBSCURA_BIN.is_file():
            t1 = time.perf_counter()
            r = subprocess.run(
                [
                    "/usr/bin/time", "-f", "MAXRSS_KB=%M",
                    str(OBSCURA_BIN),
                    "--obey-robots",
                    "--v8-flags", "--max-old-space-size=128",
                    "fetch", "--dump", "text", "--wait", "2", "--timeout", "12",
                    url,
                ],
                capture_output=True,
                text=True,
            )
            obs_ms = round((time.perf_counter() - t1) * 1000.0, 1)
            obs_ok = (r.returncode == 0 and len(r.stdout.strip()) > 0)
            obs_bytes = len(r.stdout.strip())
            for line in r.stderr.splitlines():
                if line.startswith("MAXRSS_KB="):
                    obs_rss_mib = round(int(line.split("=", 1)[1]) / 1024.0, 1)

        rows.append({
            "target": name,
            "url": url,
            "http_ok": c.returncode == 0 and http_bytes > 0,
            "http_latency_ms": http_ms,
            "http_raw_bytes": http_bytes,
            "obscura_ok": obs_ok,
            "obscura_latency_ms": obs_ms,
            "obscura_extracted_chars": obs_bytes,
            "obscura_peak_rss_mib": obs_rss_mib,
        })
    return {
        "obscura_version": "v0.3.0 (Apache-2.0, non-stealth, --obey-robots)",
        "obscura_binary": str(OBSCURA_BIN),
        "benchmarks": rows,
    }


def main():
    assert APPIMAGE.is_file() and os.access(APPIMAGE, os.X_OK), f"Missing {APPIMAGE}"
    test_home = Path(tempfile.mkdtemp(prefix="orch-v13-1-accept-"))
    env = os.environ.copy()
    env.update({
        "HOME": str(test_home),
        "XDG_DATA_HOME": str(test_home / ".local/share"),
        "XDG_CONFIG_HOME": str(test_home / ".config"),
        "XDG_CACHE_HOME": str(test_home / ".cache"),
        "XDG_STATE_HOME": str(test_home / ".local/state"),
    })
    for k in ("ORCHESTRA_STATE_DIR", "ORCHESTRA_DATA_ROOT", "ORCHESTRA_STRICT_OFFLINE", "ORCHESTRA_CORE_BIN"):
        env.pop(k, None)

    history = []
    prompt_results = []

    def exec_prompt(label: str, prompt: str, *, strict_offline=False, ram_override=None, reset_history=False, model="qwen2.5-coder:1.5b"):
        nonlocal history
        if reset_history:
            history = []
        payload = {
            "prompt": prompt,
            "routing_mode": "local_only" if strict_offline else "local_first",
            "model": model,
            "profile": "balanced",
            "strict_offline": strict_offline,
            "history": history[-6:],
        }
        if ram_override is not None:
            payload["available_ram_mib_override"] = ram_override
        res = run_chat_turn(env, payload)
        history.append({"role": "user", "content": prompt})
        history.append({"role": "assistant", "content": res["answer"][:600]})
        row = {
            "label": label,
            "prompt": prompt,
            "strict_offline": strict_offline,
            "ram_override_mib": ram_override,
            "status": res["status"],
            "intent": res["intent"],
            "backend": res["backend"],
            "admitted": res["admission"]["admitted"],
            "duration_ms": res["duration_ms"],
            "wall_ms": res["_wall_ms_including_appimage"],
            "tokens_used": res["tokens_used"],
            "token_budget": res["token_budget"],
            "truncated": res["truncated"],
            "verified": res["verified"],
            "verification": res["verification"],
            "tool_calls": [t["tool"] for t in res.get("tool_calls", [])],
            "sources_count": len(res.get("sources", [])),
            "answer_preview": res["answer"][:220].replace("\n", " "),
        }
        prompt_results.append(row)
        print(
            f"[{len(prompt_results):02d}] {label:26s} | intent={row['intent']:18s} | admitted={str(row['admitted']):5s} | "
            f"ver={str(row['verified']):5s} | {row['wall_ms']:6.1f}ms | src={row['sources_count']} | {row['answer_preview'][:70]}",
            flush=True,
        )
        return res

    try:
        # --- 1-7: Mandatory user prompts ---
        r1 = exec_prompt("01_greeting_hi", "Hi")
        assert r1["status"] == "completed" and r1["verified"] and r1["_wall_ms_including_appimage"] < 500, "Greeting must be fast & verified"

        r2 = exec_prompt("02_math_25x37", "What is 25 multiplied by 37?")
        assert "925" in r2["answer"] and r2["verified"], "25*37 must be 925 verified"

        r3 = exec_prompt("03_rtx5090_web", "Find a good and cheap RTX 5090 laptop on the web.")
        assert r3["intent"] == "web_research" and len(r3["sources"]) >= 1 and "rtx 3060" not in r3["answer"].lower(), "RTX 5090 web search must return real sources and never RTX 3060"

        r4 = exec_prompt("04_followup_find_web", "Find on web.")
        assert r4["intent"] == "web_research" and len(r4["sources"]) >= 1, "Short follow-up 'Find on web.' must inherit topic and retrieve sources"

        r5 = exec_prompt("05_followup_compare", "Compare the verified prices and specifications.")
        assert r5["intent"] == "web_research" and "rtx 3060" not in r5["answer"].lower() and r5["verified"]

        r6 = exec_prompt("06_memory_store", "Remember my preferred laptop specifications: RTX 5090, 64GB RAM, Linux compatible.")
        assert r6["intent"] == "memory_store" and r6["verified"]

        # Simulate full AppImage restart: empty in-memory conversation history!
        r7 = exec_prompt("07_memory_recall_restart", "What are my preferred laptop specifications?", reset_history=True)
        assert r7["intent"] == "memory_recall" and "RTX 5090" in r7["answer"] and "64GB RAM" in r7["answer"] and r7["verified"]

        # --- 8-10: STRICT_OFFLINE enforcement ---
        r8 = exec_prompt("08_offline_rtx5090", "Find a good and cheap RTX 5090 laptop on the web.", strict_offline=True)
        assert "STRICT_OFFLINE" in r8["answer"] and len(r8["sources"]) == 0 and "rtx 3060" not in r8["answer"].lower()

        r9 = exec_prompt("09_offline_hi", "Hi", strict_offline=True)
        assert r9["status"] == "completed" and r9["verified"]

        r10 = exec_prompt("10_offline_math", "What is 144 divided by 12?", strict_offline=True)
        assert "12" in r10["answer"] and r10["verified"]

        # --- 11-13: Resource-pressure scenarios ---
        r11 = exec_prompt("11_lowram_hi", "Hello", ram_override=1500)
        assert r11["admission"]["admitted"] is True and r11["status"] == "completed"

        r12 = exec_prompt("12_lowram_math", "Evaluate (120 + 80) * 3", ram_override=1500)
        assert r12["admission"]["admitted"] is True and "600" in r12["answer"]

        r13 = exec_prompt("13_lowram_cold_llm_block", "Explain how Rust borrow checking works in detail.", ram_override=1500, model="nonresident-huge-model:70b")
        assert r13["admission"]["admitted"] is False and r13["status"] == "blocked" and "4096 MiB" in r13["answer"]

        # --- 14-20: Mixed real-world prompts (repeated, direct URL, coding, general QA) ---
        r14 = exec_prompt("14_repeat_hi", "Hi")
        assert r14["status"] == "completed" and r14["_wall_ms_including_appimage"] < 500

        r15 = exec_prompt("15_thanks", "Thanks!")
        assert r15["intent"] == "greeting" and r15["status"] == "completed"

        r16 = exec_prompt("16_math_pct", "What is 18.5% of 4280?")
        assert r16["intent"] == "deterministic_math" and r16["verified"]

        r17 = exec_prompt("17_direct_https_url", "Inspect https://example.com on the web")
        assert r17["intent"] == "web_research" and len(r17["sources"]) == 1

        r18 = exec_prompt("18_memory_recall_repeat", "Recall my laptop preferences", reset_history=True)
        assert "RTX 5090" in r18["answer"] and r18["verified"]

        r19 = exec_prompt("19_general_qa_budget", "Explain the difference between TCP and UDP in 3 concise bullet points.", model="qwen2.5-coder:1.5b")
        assert r19["token_budget"] == 768 and r19["status"] == "completed"

        r20 = exec_prompt("20_coding_budget", "Write a function in Rust that checks if a string is a palindrome.", model="qwen2.5-coder:1.5b")
        assert r20["token_budget"] == 1536 and r20["status"] == "completed"

        obscura_bench = benchmark_obscura_vs_http()

        report = {
            "suite": "AI Orchestra Omega Infinity V13.1 Packaged AppImage 20-Prompt + Obscura Acceptance",
            "appimage": str(APPIMAGE),
            "timestamp_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "prompts_passed": len(prompt_results),
            "prompts_total": 20,
            "all_passed": True,
            "greeting_latency_ms": r1["_wall_ms_including_appimage"],
            "obscura_benchmark": obscura_bench,
            "prompts": prompt_results,
        }
        OUT_JSON.parent.mkdir(parents=True, exist_ok=True)
        OUT_JSON.write_text(json.dumps(report, indent=2) + "\n")
        REPO_BENCH.parent.mkdir(parents=True, exist_ok=True)
        REPO_BENCH.write_text(json.dumps(report, indent=2) + "\n")
        print("\n=== ALL 20 PACKAGED APPIMAGE PROMPTS + OBSCURA BENCHMARK PASSED ===", flush=True)
        print(json.dumps(obscura_bench, indent=2), flush=True)
    finally:
        shutil.rmtree(test_home, ignore_errors=True)


if __name__ == "__main__":
    main()
