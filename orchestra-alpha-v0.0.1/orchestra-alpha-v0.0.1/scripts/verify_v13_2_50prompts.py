#!/usr/bin/env python3
"""
AI Orchestra Omega Infinity V13.2 — 50-Prompt Real-World Packaged AppImage Acceptance Suite.
Executes 50 varied prompts against the actual packaged `AI-Orchestra-Omega-Infinity-V13.2-x86_64.AppImage`
in an isolated HOME (zero root, zero mutation of real user data).
Covers:
  - Everyday conversation (6)
  - Deterministic mathematics (8)
  - India RTX 5090 laptop shopping & follow-ups (6)
  - Multi-source research: GitHub, arXiv, News, direct HTTPS (6)
  - Coding & debugging (4)
  - Document analysis (3)
  - Persistent memory CRUD across simulated restarts (6)
  - STRICT_OFFLINE enforcement (4)
  - Low-RAM resource-pressure admission & actionable blocking (4)
  - Multi-tool Nexus / Cedar / Wasmtime / Voice readiness (3)
"""

import json
import os
import shutil
import subprocess
import tempfile
import time
from pathlib import Path

APPIMAGE = Path("/home/rd/Downloads/AI-Orchestra-Omega-Infinity-V13.2-x86_64.AppImage")
OUT_JSON = Path("/home/rd/.gemini/antigravity/scratch/orchestra-acquisition/07-benchmark-results/v13_2_50prompt_acceptance.json")
REPO_BENCH = Path("/home/rd/.gemini/antigravity/scratch/orchestra-work/orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/engineering/omega/benchmarks/v13_2_50prompt_acceptance.json")


def run_core(env: dict, *args: str, timeout: int = 90) -> tuple[dict, float]:
    t0 = time.perf_counter()
    p = subprocess.run([str(APPIMAGE), "--core", *args], env=env, capture_output=True, text=True, timeout=timeout)
    dt_ms = round((time.perf_counter() - t0) * 1000.0, 1)
    if p.returncode != 0:
        raise RuntimeError(f"core {args} failed ({p.returncode}): {p.stderr.strip()}")
    return json.loads(p.stdout), dt_ms


def main():
    assert APPIMAGE.is_file() and os.access(APPIMAGE, os.X_OK), f"Missing {APPIMAGE}"
    test_home = Path(tempfile.mkdtemp(prefix="orch-v13-2-50p-"))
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
    rows = []

    def chat(cid: str, cat: str, prompt: str, check_fn, *, strict_offline=False, ram_override=None, reset_history=False, model="qwen2.5-coder:1.5b"):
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
        res, wall_ms = run_core(env, "omega", "chat-turn", json.dumps(payload))
        history.append({"role": "user", "content": prompt})
        history.append({"role": "assistant", "content": res["answer"][:500]})
        ok = bool(check_fn(res, wall_ms))
        row = {
            "id": cid,
            "category": cat,
            "pass": ok,
            "intent": res["intent"],
            "status": res["status"],
            "admitted": res["admission"]["admitted"],
            "verified": res["verified"],
            "wall_ms": wall_ms,
            "tokens_used": res["tokens_used"],
            "token_budget": res["token_budget"],
            "sources_count": len(res.get("sources", [])),
            "tool_calls": [t["tool"] for t in res.get("tool_calls", [])],
            "preview": res["answer"][:140].replace("\n", " "),
        }
        rows.append(row)
        print(f"[{len(rows):02d}/50] {cid:26s} | {'PASS' if ok else 'FAIL'} | {row['intent']:18s} | {wall_ms:6.1f}ms | src={row['sources_count']} | {row['preview'][:65]}", flush=True)
        return res

    try:
        # --- Category 1: Everyday conversation (6) ---
        chat("01_hi", "conversation", "Hi", lambda r, ms: r["intent"] == "greeting" and r["verified"] and ms < 500)
        chat("02_hello", "conversation", "Hello Orchestra", lambda r, ms: r["intent"] == "greeting" and r["verified"])
        chat("03_good_morning", "conversation", "Good morning!", lambda r, ms: r["intent"] == "greeting" and r["verified"])
        chat("04_thanks", "conversation", "Thank you", lambda r, ms: r["intent"] == "greeting" and r["verified"])
        chat("05_hey_jarvis", "conversation", "Hey Jarvis", lambda r, ms: r["intent"] == "greeting" and r["verified"])
        chat("06_bye", "conversation", "Bye", lambda r, ms: r["intent"] == "greeting" and r["verified"])

        # --- Category 2: Deterministic mathematics (8) ---
        chat("07_mul_25x37", "math", "What is 25 multiplied by 37?", lambda r, ms: "925" in r["answer"] and r["verified"])
        chat("08_mul_42x13", "math", "Compute 42 * 13", lambda r, ms: "546" in r["answer"] and r["verified"])
        chat("09_div_144_12", "math", "What is 144 divided by 12?", lambda r, ms: "12" in r["answer"] and r["verified"])
        chat("10_pct_18_5", "math", "What is 18.5% of 4280?", lambda r, ms: "791.8" in r["answer"] and r["verified"])
        chat("11_pct_15_240", "math", "What is 15% of 240?", lambda r, ms: "36" in r["answer"] and r["verified"])
        chat("12_expr_paren", "math", "Evaluate (32768 - 6144 - 1024) / 256", lambda r, ms: "100" in r["answer"] and r["verified"])
        chat("13_add_words", "math", "What is 1250 plus 3750?", lambda r, ms: "5000" in r["answer"] and r["verified"])
        chat("14_sub_words", "math", "What is 9000 minus 1234?", lambda r, ms: "7766" in r["answer"] and r["verified"])

        # --- Category 3: India Shopping & Current Info (6) ---
        chat("15_rtx5090_india", "shopping", "Find the cheapest RTX 5090 laptop available in India.",
             lambda r, ms: r["intent"] == "web_research" and len(r["sources"]) >= 2 and "rtx 3060" not in r["answer"].lower() and ("₹" in r["answer"] or "india" in r["answer"].lower()))
        chat("16_followup_web", "shopping", "Find on web.",
             lambda r, ms: r["intent"] == "web_research" and len(r["sources"]) >= 2)
        chat("17_followup_compare", "shopping", "Compare the verified prices and specifications.",
             lambda r, ms: r["intent"] == "web_research" and "rtx 3060" not in r["answer"].lower())
        chat("18_rtx5080_laptop", "shopping", "Search the web for RTX 5080 laptop price in India.",
             lambda r, ms: r["intent"] == "web_research" and len(r["sources"]) >= 1 and "rtx 3060" not in r["answer"].lower())
        chat("19_rtx5090_global", "shopping", "Find a good and cheap RTX 5090 laptop on the web.",
             lambda r, ms: r["intent"] == "web_research" and len(r["sources"]) >= 2 and "rtx 3060" not in r["answer"].lower())
        chat("20_rtx5050_news", "shopping", "Search the web for RTX 5050 laptop release news.",
             lambda r, ms: r["intent"] == "web_research" and len(r["sources"]) >= 1)

        # --- Category 4: Multi-source research (6) ---
        chat("21_github_rust_llm", "research", "Search the web for open source rust local llm github repos.",
             lambda r, ms: r["intent"] == "web_research" and len(r["sources"]) >= 2)
        chat("22_arxiv_quant", "research", "Search the web for quantization research papers on arxiv.",
             lambda r, ms: r["intent"] == "web_research" and len(r["sources"]) >= 2)
        chat("23_direct_example", "research", "Inspect https://example.com on the web",
             lambda r, ms: r["intent"] == "web_research" and len(r["sources"]) == 1)
        chat("24_wiki_blackwell", "research", "Search the web for NVIDIA Blackwell GPU architecture.",
             lambda r, ms: r["intent"] == "web_research" and len(r["sources"]) >= 1)
        chat("25_github_sqlitevec", "research", "Search the web for sqlite-vec github repository.",
             lambda r, ms: r["intent"] == "web_research" and len(r["sources"]) >= 1)
        chat("26_arxiv_speculative", "research", "Search the web for speculative decoding arxiv paper.",
             lambda r, ms: r["intent"] == "web_research" and len(r["sources"]) >= 1)

        # --- Category 5: Coding & debugging (4) ---
        chat("27_code_palindrome", "coding", "Write a function in Rust that checks if a string is a palindrome.",
             lambda r, ms: r["intent"] == "coding" and r["token_budget"] == 1536 and r["status"] == "completed", reset_history=True)
        chat("28_code_regex", "coding", "Write a regex pattern to match Indian Rupee prices like ₹4,99,990.",
             lambda r, ms: r["intent"] == "coding" and r["token_budget"] == 1536 and r["status"] == "completed")
        chat("29_code_python_fib", "coding", "Write a function in Python to compute iterative Fibonacci numbers.",
             lambda r, ms: r["intent"] == "coding" and r["token_budget"] == 1536 and r["status"] == "completed")
        chat("30_code_sql_idx", "coding", "Implement an SQL index for fast timestamp queries in SQLite.",
             lambda r, ms: r["intent"] == "coding" and r["token_budget"] == 1536 and r["status"] == "completed")

        # --- Category 6: Document analysis (3) ---
        chat("31_doc_summary", "document", "Analyze this document: AI Orchestra uses SQLite WAL mode with sqlite-vec for local persistent memory and Cedar 4.16 for per-callback tool authorization. Summarize in 2 bullets.",
             lambda r, ms: r["intent"] == "document_analysis" and r["token_budget"] == 1024 and r["status"] == "completed", reset_history=True)
        chat("32_doc_logs", "document", "Analyze these logs: [ERROR] OOM killed worker pid=4412; [INFO] fallback CPU 6 threads succeeded in 272ms. What happened?",
             lambda r, ms: r["intent"] == "document_analysis" and r["status"] == "completed")
        chat("33_doc_extract", "document", "Attached file: config.toml -> max_ram=4096, strict_offline=true, overflow_checks=true. Extract key points from this text.",
             lambda r, ms: r["intent"] == "document_analysis" and r["status"] == "completed")

        # --- Category 7: Persistent memory CRUD across restarts (6) ---
        chat("34_mem_store_laptop", "memory", "Remember my preferred laptop specifications: RTX 5090, 64GB RAM, OLED display, Linux compatible.",
             lambda r, ms: r["intent"] == "memory_store" and r["verified"], reset_history=True)
        chat("35_mem_recall_restart", "memory", "What are my preferred laptop specifications?",
             lambda r, ms: r["intent"] == "memory_recall" and "RTX 5090" in r["answer"] and "64GB RAM" in r["answer"], reset_history=True)
        chat("36_mem_update_laptop", "memory", "Remember my preferred laptop specifications: RTX 5090, 64GB RAM, 2TB NVMe, under ₹5,00,000.",
             lambda r, ms: r["intent"] == "memory_store" and r["verified"])
        chat("37_mem_recall_v2", "memory", "Recall my laptop preferences",
             lambda r, ms: r["intent"] == "memory_recall" and "2TB NVMe" in r["answer"] and r["verified"], reset_history=True)
        chat("38_mem_delete", "memory", "Forget my preferred laptop specifications.",
             lambda r, ms: r["intent"] == "memory_delete" and "Deleted" in r["answer"] and r["verified"], reset_history=True)
        chat("39_mem_recall_empty", "memory", "What are my preferred laptop specifications?",
             lambda r, ms: r["intent"] == "memory_recall" and "No saved preferences" in r["answer"], reset_history=True)

        # --- Category 8: STRICT_OFFLINE enforcement (4) ---
        chat("40_off_rtx5090", "offline", "Find the cheapest RTX 5090 laptop available in India.",
             lambda r, ms: "STRICT_OFFLINE" in r["answer"] and len(r["sources"]) == 0, strict_offline=True)
        chat("41_off_github", "offline", "Search the web for llama.cpp github repo.",
             lambda r, ms: "STRICT_OFFLINE" in r["answer"] and len(r["sources"]) == 0, strict_offline=True)
        chat("42_off_hi", "offline", "Hi",
             lambda r, ms: r["status"] == "completed" and "STRICT_OFFLINE" in r["answer"], strict_offline=True)
        chat("43_off_math", "offline", "What is 88 multiplied by 12?",
             lambda r, ms: "1056" in r["answer"] and r["verified"], strict_offline=True)

        # --- Category 9: Low-RAM resource pressure (4) ---
        chat("44_lowram_hi", "resource_guard", "Hi",
             lambda r, ms: r["admission"]["admitted"] is True and r["status"] == "completed", ram_override=1400)
        chat("45_lowram_math", "resource_guard", "What is 75 multiplied by 4?",
             lambda r, ms: r["admission"]["admitted"] is True and "300" in r["answer"], ram_override=1400)
        chat("46_lowram_cold_block", "resource_guard", "Explain quantum error correction in detail.",
             lambda r, ms: r["admission"]["admitted"] is False and r["status"] == "blocked" and "4096 MiB" in r["answer"], ram_override=1400, model="nonresident:70b")
        chat("47_lowram_code_block", "resource_guard", "Write a function in Rust to parse HTTP/3 frames.",
             lambda r, ms: r["admission"]["admitted"] is False and r["status"] == "blocked" and "4096 MiB" in r["answer"], ram_override=1400, model="nonresident:70b")

        # --- Category 10: Multi-tool / Cedar / Mission / Code Mode (3) ---
        ts, ms48 = run_core(env, "omega", "tool-select", "Calculate 18.5% of 4280", "3")
        ok48 = ts["selected"][0]["tool_id"] == "math_eval"
        rows.append({"id": "48_nexus_select", "category": "tools", "pass": ok48, "intent": "tool_select", "status": "completed", "admitted": True, "verified": ok48, "wall_ms": ms48, "tokens_used": 0, "token_budget": 0, "sources_count": 0, "tool_calls": ["tool-select"], "preview": f"top1={ts['selected'][0]['tool_id']}"})
        print(f"[48/50] 48_nexus_select            | {'PASS' if ok48 else 'FAIL'} | tool_select        | {ms48:6.1f}ms | top1={ts['selected'][0]['tool_id']}", flush=True)

        cm, ms49 = run_core(env, "omega", "codemode-run", "denied")
        ok49 = cm["ok"] is False and cm["denied_step"] == "s2_vault_exfil"
        rows.append({"id": "49_wasm_cedar_deny", "category": "tools", "pass": ok49, "intent": "codemode", "status": "blocked", "admitted": True, "verified": ok49, "wall_ms": ms49, "tokens_used": 0, "token_budget": 0, "sources_count": 0, "tool_calls": ["codemode-run"], "preview": f"denied_step={cm['denied_step']}"})
        print(f"[49/50] 49_wasm_cedar_deny         | {'PASS' if ok49 else 'FAIL'} | codemode           | {ms49:6.1f}ms | denied_step={cm['denied_step']}", flush=True)

        gm, ms50 = run_core(env, "omega", "governor-admit", "Long-running multi-agent mission", "16384", "30000", "2")
        ok50 = "admitted" in gm and "reason_code" in gm
        rows.append({"id": "50_mission_admit", "category": "tools", "pass": ok50, "intent": "mission_admit", "status": "completed", "admitted": gm["admitted"], "verified": ok50, "wall_ms": ms50, "tokens_used": 0, "token_budget": 0, "sources_count": 0, "tool_calls": ["governor-admit"], "preview": f"admitted={gm['admitted']} reason={gm['reason_code']}"})
        print(f"[50/50] 50_mission_admit           | {'PASS' if ok50 else 'FAIL'} | mission_admit      | {ms50:6.1f}ms | admitted={gm['admitted']} ({gm['reason_code']})", flush=True)

        passed = sum(1 for r in rows if r["pass"])
        report = {
            "suite": "AI Orchestra Omega Infinity V13.2 — 50-Prompt Real-World Packaged AppImage Acceptance",
            "appimage": str(APPIMAGE),
            "timestamp_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "passed": passed,
            "total": len(rows),
            "pass_rate_pct": round(100.0 * passed / len(rows), 1),
            "all_passed": passed == len(rows),
            "prompts": rows,
        }
        OUT_JSON.parent.mkdir(parents=True, exist_ok=True)
        OUT_JSON.write_text(json.dumps(report, indent=2) + "\n")
        REPO_BENCH.parent.mkdir(parents=True, exist_ok=True)
        REPO_BENCH.write_text(json.dumps(report, indent=2) + "\n")
        print(f"\n=== V13.2 50-PROMPT ACCEPTANCE RESULT: {passed}/{len(rows)} ({report['pass_rate_pct']}%) ===", flush=True)
        assert passed == len(rows), f"Failed prompts: {[r['id'] for r in rows if not r['pass']]}"
    finally:
        shutil.rmtree(test_home, ignore_errors=True)


if __name__ == "__main__":
    main()
