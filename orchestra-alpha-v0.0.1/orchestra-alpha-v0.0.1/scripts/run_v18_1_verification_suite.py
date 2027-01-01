#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""AI Orchestra V18.1 — Real Functional Verification Suite:
1. Real 142 MiB AI-ORCHESTRA-PREMIUM-BRAND-ASSET-PACK.zip install, SHA-256 verification, persistence & removal
2. Real offline JARVIS voice pipeline (Silero VAD -> Moonshine STT -> Intelligence -> Kokoro TTS -> WAV)
3. Independent external MCP JSON-RPC client testing all 9 shared-memory operations
4. Real end-to-end 7-level OHIC multi-brain mission trace (AI OPIC 1.5B -> Strategic 3B -> Workers 1.5B -> Verifier -> Strategic 3B Synthesis)
5. Model Residency & Resource Benchmark (Configurations A-F)
"""

import concurrent.futures
import json
import math
import os
import struct
import subprocess
import tempfile
import time
import urllib.request
import wave
from pathlib import Path

REPO = Path("/home/rd/.gemini/antigravity/scratch/orchestra-work/orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1")
CORE_BIN = REPO / "rust-core/target/release/orchestra-core"
REAL_ASSET_PACK = Path.home() / "Downloads/AI-ORCHESTRA-PREMIUM-BRAND-ASSET-PACK.zip"
OLLAMA_URL = "http://127.0.0.1:11434"
OUT_DIR = REPO / "engineering/v18.1-reports"
OUT_DIR.mkdir(parents=True, exist_ok=True)


def avail_ram_mib() -> int:
    with open("/proc/meminfo", "r", encoding="utf-8") as f:
        for line in f:
            if line.startswith("MemAvailable:"):
                return int(line.split()[1]) // 1024
    return 0


def run_core(args: list[str], env_extra: dict | None = None, timeout: int = 120) -> dict:
    env = os.environ.copy()
    if env_extra:
        env.update(env_extra)
    res = subprocess.run([str(CORE_BIN), *args], capture_output=True, text=True, timeout=timeout, env=env)
    if res.returncode != 0:
        raise RuntimeError(f"orchestra-core {' '.join(args)} failed: {res.stderr.strip()}")
    return json.loads(res.stdout)


def ollama_call(model: str, prompt: str, num_predict: int = 48, keep_alive: str = "2m") -> dict:
    t0 = time.perf_counter()
    payload = json.dumps({
        "model": model,
        "prompt": prompt,
        "stream": False,
        "keep_alive": keep_alive,
        "options": {"num_predict": num_predict, "temperature": 0.0},
    }).encode("utf-8")
    req = urllib.request.Request(f"{OLLAMA_URL}/api/generate", data=payload, headers={"Content-Type": "application/json"}, method="POST")
    with urllib.request.urlopen(req, timeout=60) as resp:
        d = json.loads(resp.read().decode("utf-8"))
    return {
        "model": model,
        "elapsed_ms": round((time.perf_counter() - t0) * 1000, 1),
        "prompt_tokens": int(d.get("prompt_eval_count", 0)),
        "eval_tokens": int(d.get("eval_count", 0)),
        "load_ms": round(int(d.get("load_duration", 0)) / 1e6, 1),
        "response": d.get("response", "").strip(),
    }


def unload_models() -> None:
    for m in ("qwen2.5-coder:1.5b", "qwen2.5-coder:3b"):
        try:
            payload = json.dumps({"model": m, "prompt": "", "keep_alive": 0}).encode("utf-8")
            req = urllib.request.Request(f"{OLLAMA_URL}/api/generate", data=payload, headers={"Content-Type": "application/json"}, method="POST")
            urllib.request.urlopen(req, timeout=10).read()
        except Exception:
            pass


def verify_real_asset_pack(state_dir: Path) -> dict:
    env = {"ORCHESTRA_STATE_DIR": str(state_dir)}
    t0 = time.perf_counter()
    inst = run_core(["omega", "asset-pack-install", str(REAL_ASSET_PACK)], env, timeout=120)
    install_ms = round((time.perf_counter() - t0) * 1000, 1)
    st = run_core(["omega", "asset-pack-status"], env)
    assets = st.get("assets", [])
    sha_count = sum(1 for a in assets if isinstance(a.get("sha256"), str) and len(a["sha256"]) == 64)
    rem = run_core(["omega", "asset-pack-remove"], env)
    st_after = run_core(["omega", "asset-pack-status"], env)
    return {
        "real_pack_path": str(REAL_ASSET_PACK),
        "real_pack_size_mib": round(REAL_ASSET_PACK.stat().st_size / (1024 * 1024), 2),
        "install_ms": install_ms,
        "installed_ok": inst["installed"] is True,
        "extracted_asset_count": inst["asset_count"],
        "wallpaper_count": inst["wallpaper_count"],
        "sha256_verified_assets": sha_count,
        "blocked_entries": inst["blocked_entries"],
        "persisted_status_ok": st["installed"] is True and len(assets) == inst["asset_count"],
        "removed_cleanly": rem["removed"] is True and st_after["installed"] is False,
    }


def verify_external_mcp_all_9_tools(state_dir: Path) -> dict:
    proc = subprocess.Popen(
        [
            str(CORE_BIN), "mcp", "memory-serve",
            "--client-id", "independent-external-mcp-client",
            "--namespace", "engineering",
            "--state-dir", str(state_dir),
        ],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
    )
    assert proc.stdin and proc.stdout

    def rpc(obj: dict) -> dict:
        proc.stdin.write(json.dumps(obj) + "\n")
        proc.stdin.flush()
        return json.loads(proc.stdout.readline())

    init_r = rpc({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}})
    list_r = rpc({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}})
    tools = [t["name"] for t in list_r["result"]["tools"]]

    calls = {}
    # 1. memory_store_discovery
    r = rpc({"jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": {"name": "memory_store_discovery", "arguments": {"namespace": "engineering", "title": "V18.1 MCP Test Note", "content": "Rust overflow checks remain enabled."}}})
    body = json.loads(r["result"]["content"][0]["text"])
    slug = body["slug"]
    calls["memory_store_discovery"] = r["result"]["isError"] is False and "Unverified" in body["verification_status"]

    # 2. memory_update_knowledge
    r = rpc({"jsonrpc": "2.0", "id": 11, "method": "tools/call", "params": {"name": "memory_update_knowledge", "arguments": {"namespace": "engineering", "title": "V18.1 MCP Test Note", "content": "Updated note: SQLite WAL and FTS5 active."}}})
    calls["memory_update_knowledge"] = r["result"]["isError"] is False

    # 3. memory_record_handoff
    r = rpc({"jsonrpc": "2.0", "id": 12, "method": "tools/call", "params": {"name": "memory_record_handoff", "arguments": {"namespace": "engineering", "title": "V18.1 Handoff", "content": "Handoff to verification council completed."}}})
    calls["memory_record_handoff"] = r["result"]["isError"] is False

    # 4-7. search / retrieve / decisions / relationships
    for idx, tname in enumerate(["memory_search", "memory_retrieve_context", "memory_project_decisions", "memory_query_relationships"], start=13):
        r = rpc({"jsonrpc": "2.0", "id": idx, "method": "tools/call", "params": {"name": tname, "arguments": {"namespace": "engineering", "query": "overflow"}}})
        calls[tname] = r["result"]["isError"] is False

    # 8. memory_inspect_provenance
    r = rpc({"jsonrpc": "2.0", "id": 17, "method": "tools/call", "params": {"name": "memory_inspect_provenance", "arguments": {"namespace": "engineering", "slug": slug}}})
    calls["memory_inspect_provenance"] = r["result"]["isError"] is False

    # 9. memory_report_contradictions
    r = rpc({"jsonrpc": "2.0", "id": 18, "method": "tools/call", "params": {"name": "memory_report_contradictions", "arguments": {"namespace": "engineering", "slug_a": slug, "slug_b": "v18-1-handoff", "summary": "Test contradiction check"}}})
    calls["memory_report_contradictions"] = r["result"]["isError"] is False

    # Security checks: cross-namespace + secret exfiltration
    r_ns = rpc({"jsonrpc": "2.0", "id": 19, "method": "tools/call", "params": {"name": "memory_search", "arguments": {"namespace": "private-vault", "query": "overflow"}}})
    r_sec = rpc({"jsonrpc": "2.0", "id": 20, "method": "tools/call", "params": {"name": "memory_store_discovery", "arguments": {"namespace": "engineering", "title": "Leak", "content": "api_key=sk-live-secret"}}})

    proc.stdin.close()
    proc.wait(timeout=5)
    return {
        "server_info": init_r["result"]["serverInfo"],
        "tools_advertised": len(tools),
        "all_9_operations": calls,
        "all_9_passed": all(calls.values()) and len(calls) == 9,
        "cross_namespace_blocked": r_ns["result"]["isError"] is True,
        "credential_exfil_blocked": r_sec["result"]["isError"] is True,
    }


def verify_offline_jarvis_voice(state_dir: Path) -> dict:
    script = REPO / "scripts/desktop_jarvis_voice.py"
    wav_in = state_dir / "test_voice_input.wav"
    wav_out = state_dir / "test_voice_output.wav"
    # Generate a 1.0s 16kHz 16-bit PCM tone WAV so VAD/pipeline runs on real WAV audio
    sr = 16000
    samples = [int(0.25 * 32767 * math.sin(2 * math.pi * 440 * i / sr)) for i in range(sr)]
    with wave.open(str(wav_in), "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(sr)
        wf.writeframes(struct.pack(f"<{len(samples)}h", *samples))

    # Check if onnxruntime / sherpa_onnx is installed in any python venv on host
    py_bin = "/tmp/orch-verify-venv/bin/python" if Path("/tmp/orch-verify-venv/bin/python").is_file() else "/usr/bin/python3"
    t0 = time.perf_counter()
    res = subprocess.run(
        [py_bin, str(script), "--input-wav", str(wav_in), "--output-wav", str(wav_out), "--prompt-fallback", "Report Orchestra offline voice readiness in one sentence."],
        capture_output=True, text=True, timeout=60,
    )
    elapsed_ms = round((time.perf_counter() - t0) * 1000, 1)
    return {
        "python_runtime": py_bin,
        "exit_code": res.returncode,
        "elapsed_ms": elapsed_ms,
        "output_wav_exists": wav_out.is_file(),
        "output_wav_bytes": wav_out.stat().st_size if wav_out.is_file() else 0,
        "stdout_tail": res.stdout.strip()[-400:],
        "stderr_tail": res.stderr.strip()[-400:],
    }


def verify_real_end_to_end_ohic_mission(state_dir: Path) -> dict:
    env = {"ORCHESTRA_STATE_DIR": str(state_dir)}
    req = {
        "prompt": "Calculate 18.5% of 4200 and verify the exact numeric result, and also summarize why Rust overflow-checks = true improves safety.",
        "profile": "BALANCED",
        "strict_offline": True,
        "live_ollama": True,
        "requested_concurrency": 2,
    }
    report = run_core(["omega", "ohic-run", json.dumps(req)], env, timeout=180)
    (OUT_DIR / "V18.1-REAL-END-TO-END-MISSION-TRACE.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
    return {
        "mission_id": report["mission_id"],
        "status": report["status"],
        "opic_ai_compiled": report["compiled_prompt"]["ai_compiled"],
        "opic_compiled_by": report["compiled_prompt"]["compiled_by"],
        "plan_source": report["plan_source"],
        "synthesis_source": report["synthesis_source"],
        "dag_node_count": len(report["task_dag"]),
        "model_call_count": len(report["model_call_traces"]),
        "models_invoked": sorted(list({t["model"] for t in report["model_call_traces"]})),
        "supervision_events": len(report["supervision_events"]),
        "verification": report["verification"],
        "total_elapsed_ms": report["total_elapsed_ms"],
    }


def verify_configs_a_to_f() -> dict:
    unload_models()
    ram_base = avail_ram_mib()
    out = {"baseline_ram_mib": ram_base}

    # Config A: 1.5B only
    a = ollama_call("qwen2.5-coder:1.5b", "Compute 12 * 12. Reply with integer.", 24)
    out["config_A_1.5b_only"] = {**a, "avail_ram_mib": avail_ram_mib()}

    # Config B: 3B only
    unload_models()
    b = ollama_call("qwen2.5-coder:3b", "Compute 12 * 12. Reply with integer.", 24)
    out["config_B_3b_only"] = {**b, "avail_ram_mib": avail_ram_mib()}

    # Config C: 1.5B OPIC + 3B Strategic
    c1 = ollama_call("qwen2.5-coder:1.5b", "Classify intent of 'Compute 12*12' in 3 words.", 24)
    c2 = ollama_call("qwen2.5-coder:3b", "Plan 1 step to compute 12*12.", 32)
    out["config_C_1.5b_opic_plus_3b_strategic"] = {"total_ms": round(c1["elapsed_ms"] + c2["elapsed_ms"], 1), "avail_ram_mib": avail_ram_mib()}

    # Config D: 3B Strategic + 1.5B Worker
    d1 = ollama_call("qwen2.5-coder:3b", "Assign worker to compute 15*15.", 24)
    d2 = ollama_call("qwen2.5-coder:1.5b", "Compute 15*15. Reply with integer.", 24)
    out["config_D_3b_strategic_plus_1.5b_worker"] = {"total_ms": round(d1["elapsed_ms"] + d2["elapsed_ms"], 1), "avail_ram_mib": avail_ram_mib()}

    # Config E: 3B Strategic + 2 concurrent 1.5B workers
    t0 = time.perf_counter()
    with concurrent.futures.ThreadPoolExecutor(max_workers=2) as ex:
        f1 = ex.submit(ollama_call, "qwen2.5-coder:1.5b", "Compute 7*8. Reply integer.", 24)
        f2 = ex.submit(ollama_call, "qwen2.5-coder:1.5b", "Compute 9*9. Reply integer.", 24)
        w1, w2 = f1.result(), f2.result()
    out["config_E_3b_plus_2_concurrent_1.5b"] = {
        "parallel_workers_wall_ms": round((time.perf_counter() - t0) * 1000, 1),
        "worker_1_ms": w1["elapsed_ms"],
        "worker_2_ms": w2["elapsed_ms"],
        "avail_ram_mib": avail_ram_mib(),
    }

    # Config F: Shared 3B for strategic + worker
    unload_models()
    f_s = ollama_call("qwen2.5-coder:3b", "Plan: compute 11*11.", 24)
    f_w = ollama_call("qwen2.5-coder:3b", "Execute: compute 11*11. Reply integer.", 24)
    out["config_F_shared_3b_only"] = {"total_ms": round(f_s["elapsed_ms"] + f_w["elapsed_ms"], 1), "avail_ram_mib": avail_ram_mib()}

    unload_models()
    out["ram_after_unload_mib"] = avail_ram_mib()
    return out


def main() -> None:
    with tempfile.TemporaryDirectory(prefix="orch-v18.1-suite-") as tmp:
        sdir = Path(tmp)
        print("1/5 Verifying real 142 MiB Premium Asset Pack...", flush=True)
        ap = verify_real_asset_pack(sdir)
        print("2/5 Verifying independent external MCP client (all 9 tools)...", flush=True)
        mcp = verify_external_mcp_all_9_tools(sdir)
        print("3/5 Verifying offline JARVIS voice pipeline...", flush=True)
        voice = verify_offline_jarvis_voice(sdir)
        print("4/5 Running real end-to-end 7-level OHIC multi-brain mission...", flush=True)
        mission = verify_real_end_to_end_ohic_mission(sdir)
        print("5/5 Benchmarking Model Residency Configurations A-F...", flush=True)
        residency = verify_configs_a_to_f()

        summary = {
            "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "real_asset_pack": ap,
            "external_mcp_all_9": mcp,
            "offline_jarvis_voice": voice,
            "real_end_to_end_ohic_mission": mission,
            "model_residency_configs_a_to_f": residency,
        }
        out_path = OUT_DIR / "V18.1-FUNCTIONAL-AND-RESIDENCY-VERIFICATION.json"
        out_path.write_text(json.dumps(summary, indent=2), encoding="utf-8")
        print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
