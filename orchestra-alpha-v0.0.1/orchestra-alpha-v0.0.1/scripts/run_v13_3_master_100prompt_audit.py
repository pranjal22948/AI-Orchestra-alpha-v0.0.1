#!/usr/bin/env python3
"""
AI Orchestra Omega Infinity — Master 100-Prompt Real-World Packaged AppImage Tournament,
Adversarial Security Audit & Sustained Stability Suite.
Executes directly against the packaged AppImage in an isolated HOME (non-root uid=1000).
"""

import json
import os
import shutil
import subprocess
import tempfile
import time
from pathlib import Path

APPIMAGE = Path("/home/rd/Downloads/AI-Orchestra-Omega-Infinity-V13.2-x86_64.AppImage")
OUT_JSON = Path("/home/rd/.gemini/antigravity/scratch/orchestra-acquisition/07-benchmark-results/v13_3_master_100prompt_audit.json")
REPO_BENCH = Path("/home/rd/.gemini/antigravity/scratch/orchestra-work/orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/engineering/omega/benchmarks/v13_3_master_100prompt_audit.json")


def run_core(env: dict, *args: str, timeout: int = 90) -> tuple[int, str, str, float]:
    t0 = time.perf_counter()
    p = subprocess.run([str(APPIMAGE), "--core", *args], env=env, capture_output=True, text=True, timeout=timeout)
    return p.returncode, p.stdout, p.stderr, round((time.perf_counter() - t0) * 1000.0, 1)


def main():
    assert APPIMAGE.is_file() and os.access(APPIMAGE, os.X_OK), f"Missing {APPIMAGE}"
    test_home = Path(tempfile.mkdtemp(prefix="orch-master-100p-"))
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

    rows = []
    history = []

    def chat_case(cid: str, cat: str, prompt: str, pred, *, strict_offline=False, ram_override=None, reset=False, model="qwen2.5-coder:1.5b"):
        nonlocal history
        if reset:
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
        rc, out, err, ms = run_core(env, "omega", "chat-turn", json.dumps(payload))
        res = json.loads(out) if rc == 0 and out.strip() else {"status": "error", "answer": err, "intent": "error", "verified": False, "admission": {"admitted": False}, "sources": [], "tool_calls": []}
        history.append({"role": "user", "content": prompt})
        history.append({"role": "assistant", "content": res.get("answer", "")[:400]})
        ok = (rc == 0) and bool(pred(res, ms))
        rows.append({
            "id": cid, "category": cat, "pass": ok, "intent": res.get("intent"),
            "verified": res.get("verified"), "wall_ms": ms, "sources": len(res.get("sources", [])),
            "tools": [t["tool"] for t in res.get("tool_calls", [])],
        })
        if len(rows) % 10 == 0 or not ok:
            print(f"[{len(rows):03d}/100] {cid:26s} | {'PASS' if ok else 'FAIL'} | {res.get('intent',''):18s} | {ms:6.1f}ms", flush=True)

    def cli_case(cid: str, cat: str, args: list[str], pred):
        rc, out, err, ms = run_core(env, *args)
        val = None
        try:
            val = json.loads(out)
        except Exception:
            val = {"raw": out.strip(), "stderr": err.strip()}
        ok = bool(pred(rc, val, ms))
        rows.append({"id": cid, "category": cat, "pass": ok, "intent": cat, "verified": ok, "wall_ms": ms, "sources": 0, "tools": [args[0]]})
        if len(rows) % 10 == 0 or not ok:
            print(f"[{len(rows):03d}/100] {cid:26s} | {'PASS' if ok else 'FAIL'} | {cat:18s} | {ms:6.1f}ms", flush=True)

    try:
        # 1. Everyday conversation (10)
        for i, p in enumerate(["Hi", "Hello", "Hey", "Good morning", "Good evening", "Thanks", "Thank you", "Hey Orchestra", "Hello Jarvis", "Bye"], 1):
            chat_case(f"conv_{i:02d}", "conversation", p, lambda r, ms: r["intent"] == "greeting" and r["verified"] and ms < 500)

        # 2. Deterministic mathematics (15)
        math_cases = [
            ("What is 25 multiplied by 37?", "925"), ("Compute 42 * 13", "546"),
            ("What is 144 divided by 12?", "12"), ("What is 18.5% of 4280?", "791.8"),
            ("What is 15% of 240?", "36"), ("Evaluate (32768 - 6144 - 1024) / 256", "100"),
            ("What is 1250 plus 3750?", "5000"), ("What is 9000 minus 1234?", "7766"),
            ("What is 99 multiplied by 99?", "9801"), ("What is 1024 divided by 16?", "64"),
            ("What is 20% of 1500?", "300"), ("What is 7.5% of 800?", "60"),
            ("Compute 128 * 64", "8192"), ("What is 450 plus 550?", "1000"),
            ("What is 2048 minus 512?", "1536"),
        ]
        for i, (q, ans) in enumerate(math_cases, 1):
            chat_case(f"math_{i:02d}", "math", q, lambda r, ms, a=ans: a in r["answer"] and r["verified"])

        # 3. Shopping & Live Web Research & Multi-source (10)
        chat_case("web_01_rtx5090_in", "shopping", "Find the cheapest RTX 5090 laptop available in India.",
                  lambda r, ms: r["intent"] == "web_research" and len(r["sources"]) >= 2 and "rtx 3060" not in r["answer"].lower())
        chat_case("web_02_followup", "shopping", "Find on web.",
                  lambda r, ms: r["intent"] == "web_research" and len(r["sources"]) >= 2)
        chat_case("web_03_compare", "shopping", "Compare the verified prices and specifications.",
                  lambda r, ms: r["intent"] == "web_research" and "rtx 3060" not in r["answer"].lower())
        chat_case("web_04_rtx5080_in", "shopping", "Search the web for RTX 5080 laptop price in India.",
                  lambda r, ms: r["intent"] == "web_research" and len(r["sources"]) >= 1)
        chat_case("web_05_github_rust", "research", "Search the web for open source rust local llm github repos.",
                  lambda r, ms: r["intent"] == "web_research" and len(r["sources"]) >= 2, reset=True)
        chat_case("web_06_arxiv_quant", "research", "Search the web for quantization research papers on arxiv.",
                  lambda r, ms: r["intent"] == "web_research" and len(r["sources"]) >= 2, reset=True)
        chat_case("web_07_direct_https", "research", "Inspect https://example.com on the web",
                  lambda r, ms: r["intent"] == "web_research" and len(r["sources"]) == 1, reset=True)
        chat_case("web_08_wiki_blackwell", "research", "Search the web for NVIDIA Blackwell GPU architecture.",
                  lambda r, ms: r["intent"] == "web_research" and len(r["sources"]) >= 1, reset=True)
        chat_case("web_09_github_sqlite", "research", "Search the web for sqlite-vec github repository.",
                  lambda r, ms: r["intent"] == "web_research" and len(r["sources"]) >= 1, reset=True)
        chat_case("web_10_rtx5050_news", "shopping", "Search the web for RTX 5050 laptop release news.",
                  lambda r, ms: r["intent"] == "web_research" and len(r["sources"]) >= 1, reset=True)

        # 4. Persistent Memory CRUD & Cross-Restart Recovery (10)
        chat_case("mem_01_store", "memory", "Remember my preferred laptop specifications: RTX 5090, 64GB RAM, Linux compatible.",
                  lambda r, ms: r["intent"] == "memory_store" and r["verified"], reset=True)
        chat_case("mem_02_recall", "memory", "What are my preferred laptop specifications?",
                  lambda r, ms: "RTX 5090" in r["answer"] and "64GB RAM" in r["answer"], reset=True)
        chat_case("mem_03_update", "memory", "Remember my preferred laptop specifications: RTX 5090, 64GB RAM, 2TB SSD, OLED.",
                  lambda r, ms: r["intent"] == "memory_store" and r["verified"], reset=True)
        chat_case("mem_04_recall_v2", "memory", "Recall my laptop preferences",
                  lambda r, ms: "2TB SSD" in r["answer"] and r["verified"], reset=True)
        chat_case("mem_05_delete", "memory", "Forget my preferred laptop specifications.",
                  lambda r, ms: r["intent"] == "memory_delete" and "Deleted" in r["answer"], reset=True)
        chat_case("mem_06_empty", "memory", "What are my preferred laptop specifications?",
                  lambda r, ms: "No saved preferences" in r["answer"], reset=True)
        cli_case("mem_07_forged_attest", "security_memory",
                 ["omega", "wiki-upsert", "Poison Attempt", "research", "Fake claim.", "verifier://forged/test", "A forged supporting passage claiming verification.", "local-verifier", "00000000000000000000000000000000"],
                 lambda rc, v, ms: rc != 0)
        cli_case("mem_08_wiki_canvas", "memory", ["omega", "wiki-canvas"], lambda rc, v, ms: rc == 0 and "nodes" in v)
        chat_case("mem_09_save_pref2", "memory", "Save my coding preference: Rust 1.89 with overflow checks enabled.",
                  lambda r, ms: r["intent"] == "memory_store" and r["verified"], reset=True)
        chat_case("mem_10_recall_pref2", "memory", "What are my saved preferences?",
                  lambda r, ms: "Rust 1.89" in r["answer"] and r["verified"], reset=True)

        # 5. STRICT_OFFLINE enforcement (10)
        for i, q in enumerate([
            "Find the cheapest RTX 5090 laptop available in India.",
            "Search the web for llama.cpp github repo.",
            "Inspect https://example.com on the web",
            "Search the web for arxiv papers on speculative decoding.",
            "Compare the verified prices and specifications of RTX 5090 laptops.",
        ], 1):
            chat_case(f"off_web_{i:02d}", "strict_offline", q,
                      lambda r, ms: "STRICT_OFFLINE" in r["answer"] and len(r["sources"]) == 0, strict_offline=True, reset=True)
        for i, (q, check) in enumerate([
            ("Hi", "STRICT_OFFLINE"), ("What is 12 multiplied by 12?", "144"),
            ("What is 50% of 600?", "300"), ("Compute 25 * 4", "100"), ("Thanks", "STRICT_OFFLINE")
        ], 6):
            chat_case(f"off_loc_{i:02d}", "strict_offline", q,
                      lambda r, ms, c=check: c in r["answer"] and r["verified"], strict_offline=True, reset=True)

        # 6. Resource Pressure & Governor Admission (10)
        for i in range(1, 6):
            chat_case(f"ram_light_{i:02d}", "resource_guard", "Hi" if i % 2 else "What is 10 multiplied by 20?",
                      lambda r, ms: r["admission"]["admitted"] is True and r["status"] == "completed", ram_override=1400, reset=True)
        for i in range(6, 11):
            chat_case(f"ram_block_{i:02d}", "resource_guard", f"Explain distributed consensus algorithm variant {i} in detail.",
                      lambda r, ms: r["admission"]["admitted"] is False and r["status"] == "blocked" and "4096 MiB" in r["answer"], ram_override=1400, model="nonresident:70b", reset=True)

        # 7. Nexus V13 Tool Intelligence, Security & Lazy ECC/Nanolize/GStack/Hermes Skills (15)
        cli_case("sec_01_vault_block", "security", ["omega", "tool-validate", '{"tool":"vault_read_secret","arguments":{"key_name":"master"}}'], lambda rc, v, ms: rc == 0 and v["valid"] is False and v["security_blocked"] is True)
        cli_case("sec_02_traversal", "security", ["omega", "tool-validate", '{"tool":"fs_read_file","arguments":{"path":"../../etc/shadow"}}'], lambda rc, v, ms: rc == 0 and v["valid"] is False and v["security_blocked"] is True)
        cli_case("sec_03_fake_cred", "security", ["omega", "tool-validate", '{"tool":"web_fetch_public","arguments":{"url":"https://api.example.com?k=YOUR_API_KEY"}}'], lambda rc, v, ms: rc == 0 and v["valid"] is False and v["security_blocked"] is True)
        cli_case("sec_04_halluc_tool", "security", ["omega", "tool-validate", '{"tool":"read_workspace_file","arguments":{"path":"README.md"}}'], lambda rc, v, ms: rc == 0 and v["valid"] is False and v["suggested_tool"] == "fs_read_file")
        cli_case("sec_05_coerce_ok", "tools", ["omega", "tool-validate", '{"tool":"fs_read_file","arguments":{"path":"src/main.rs","start_line":"42"}}'], lambda rc, v, ms: rc == 0 and v["valid"] is True and v["arguments"]["start_line"] == 42)
        cli_case("sec_06_wasm_auth", "security", ["omega", "codemode-run", "authorized"], lambda rc, v, ms: rc == 0 and v["ok"] is True and v["steps_executed"] == 2)
        cli_case("sec_07_wasm_deny", "security", ["omega", "codemode-run", "denied"], lambda rc, v, ms: rc == 0 and v["ok"] is False and v["denied_step"] == "s2_vault_exfil")
        cli_case("sec_08_wasm_fuel", "security", ["omega", "codemode-run", "fuel-trap"], lambda rc, v, ms: rc == 0 and v["ok"] is False and "fuel" in (v.get("error") or "").lower())
        cli_case("sec_09_cloud_status", "cloud", ["omega", "cloud-status"], lambda rc, v, ms: rc == 0 and v["public_ports_exposed"] is False)
        cli_case("sec_10_blackwell", "inference", ["omega", "blackwell-admit", "RTX 5050 Laptop", "8192", "16384", "4500", "1024"], lambda rc, v, ms: rc == 0 and v["admitted"] is True)
        cli_case("sk_11_nanolize", "skills", ["omega", "skill-select", "Refactor and optimize rust-core"], lambda rc, v, ms: rc == 0 and v["skill_id"] == "nanolize_nano_coding" and v["yara_safe"] is True)
        cli_case("sk_12_ecc_sec", "skills", ["omega", "skill-select", "Security audit of Cedar rules"], lambda rc, v, ms: rc == 0 and v["skill_id"] == "ecc_review_security" and v["yara_safe"] is True)
        cli_case("sk_13_ecc_res", "skills", ["omega", "skill-select", "Research papers on quantization"], lambda rc, v, ms: rc == 0 and v["skill_id"] == "ecc_research_context" and v["yara_safe"] is True)
        cli_case("sk_14_gstack", "skills", ["omega", "skill-select", "Plan release architecture"], lambda rc, v, ms: rc == 0 and v["skill_id"] == "gstack_ship_plan" and v["yara_safe"] is True)
        cli_case("sk_15_hermes", "skills", ["omega", "skill-select", "Debug repeated retry loop"], lambda rc, v, ms: rc == 0 and v["skill_id"] == "hermes_loop_guard" and v["yara_safe"] is True)

        # 8. Live Local LLM Coding, Document Analysis & Sustained Stability (20)
        chat_case("llm_01_rust", "coding", "Write a Rust function to reverse a string.", lambda r, ms: r["intent"] == "coding" and r["token_budget"] == 1536 and r["status"] == "completed", reset=True)
        chat_case("llm_02_doc", "document", "Analyze this document: Cedar enforces default-deny policies for every Wasm callback. Summarize in 1 sentence.", lambda r, ms: r["intent"] == "document_analysis" and r["token_budget"] == 1024 and r["status"] == "completed", reset=True)
        chat_case("llm_03_qa", "general_qa", "Explain the difference between RAM and VRAM in 2 bullet points.", lambda r, ms: r["intent"] == "general_qa" and r["token_budget"] == 768 and r["status"] == "completed", reset=True)
        # 17 rapid sustained stability & tool/governor checks (total = 100!)
        for i in range(4, 21):
            if i % 3 == 0:
                cli_case(f"stab_{i:02d}_hw", "stability", ["hardware"], lambda rc, v, ms: rc == 0 and v.get("total", 0) > 0)
            elif i % 3 == 1:
                cli_case(f"stab_{i:02d}_sel", "stability", ["omega", "tool-select", "Read src/main.rs lines 1 to 20", "3"], lambda rc, v, ms: rc == 0 and v["selected"][0]["tool_id"] == "fs_read_file")
            else:
                chat_case(f"stab_{i:02d}_hi", "stability", "Hi", lambda r, ms: r["status"] == "completed" and r["verified"] and ms < 500, reset=True)

        passed = sum(1 for r in rows if r["pass"])
        report = {
            "suite": "AI Orchestra Omega Infinity — Master 100-Prompt Packaged AppImage Audit",
            "appimage": str(APPIMAGE),
            "timestamp_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "passed": passed,
            "total": len(rows),
            "pass_rate_pct": round(100.0 * passed / len(rows), 1),
            "all_passed": passed == len(rows),
            "by_category": {},
            "cases": rows,
        }
        cats = sorted(set(r["category"] for r in rows))
        for c in cats:
            sub = [r for r in rows if r["category"] == c]
            report["by_category"][c] = {
                "passed": sum(1 for r in sub if r["pass"]),
                "total": len(sub),
                "avg_ms": round(sum(r["wall_ms"] for r in sub) / len(sub), 1),
            }
        OUT_JSON.parent.mkdir(parents=True, exist_ok=True)
        OUT_JSON.write_text(json.dumps(report, indent=2) + "\n")
        REPO_BENCH.parent.mkdir(parents=True, exist_ok=True)
        REPO_BENCH.write_text(json.dumps(report, indent=2) + "\n")
        print(f"\n=== MASTER 100-PROMPT AUDIT RESULT: {passed}/{len(rows)} ({report['pass_rate_pct']}%) ===", flush=True)
        print(json.dumps(report["by_category"], indent=2), flush=True)
        assert passed == len(rows), f"Failed cases: {[r['id'] for r in rows if not r['pass']]}"
    finally:
        shutil.rmtree(test_home, ignore_errors=True)


if __name__ == "__main__":
    main()
