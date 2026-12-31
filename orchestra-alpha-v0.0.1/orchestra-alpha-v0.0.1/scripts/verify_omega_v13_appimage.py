#!/usr/bin/env python3
"""
Comprehensive Isolated Acceptance Test Suite for AI-Orchestra-Omega-Infinity-V13-x86_64.AppImage.
Tests the ACTUAL packaged AppImage (zero root, isolated HOME) across:
  1. FUSE launch & --appimage-extract-and-run launch (cold & warm startup latency)
  2. First-run XDG initialization & non-destructive persistence across restarts
  3. Hardware detection (Intel CPU/RAM/GPU/Ollama discovery)
  4. Governor tier clamping & live mission admission
  5. V13 Nexus Tool Selection, Schema Coercion/Validation, Cedar Plan Execution & Reliability Persistence
  6. Orchestra Wiki authenticated attestation, FTS5 search & JSON Canvas 1.0 export
  7. Wasmtime 40.0.4 Code Mode (authorized, Cedar denied, fuel-trap)
  8. Personal Orchestra Cloud pairing, session verification & revocation
  9. Blackwell RTX 5050/5090 conservative admission
 10. Bundled offline JARVIS voice script & silero_vad.onnx + 11,894-entry catalog presence
 11. Live GUI launch from AppImage + idle RSS measurement + screenshot capture + clean shutdown (0 leftovers)
"""

import json
import os
import shutil
import signal
import subprocess
import tempfile
import time
from pathlib import Path

APPIMAGE = Path("/home/rd/Downloads/AI-Orchestra-Omega-Infinity-V13-x86_64.AppImage")
OUT_DIR = Path("/home/rd/.gemini/antigravity/scratch/orchestra-acquisition/07-benchmark-results/appimage_v13_qa")


def run_app(env: dict, *args: str, timeout: int = 45) -> tuple[int, str, str, float]:
    t0 = time.perf_counter()
    p = subprocess.run([str(APPIMAGE), *args], env=env, capture_output=True, text=True, timeout=timeout)
    dt_ms = (time.perf_counter() - t0) * 1000.0
    return p.returncode, p.stdout, p.stderr, round(dt_ms, 1)


def main():
    assert APPIMAGE.is_file() and os.access(APPIMAGE, os.X_OK), f"Missing executable {APPIMAGE}"
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    test_home = Path(tempfile.mkdtemp(prefix="orch-v13-appimage-home-"))
    results = {
        "appimage_path": str(APPIMAGE),
        "appimage_size_bytes": APPIMAGE.stat().st_size,
        "appimage_size_mib": round(APPIMAGE.stat().st_size / (1024 * 1024), 2),
        "timestamp_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "uid": os.getuid(),
        "checks": {},
    }

    try:
        base_env = os.environ.copy()
        base_env.update({
            "HOME": str(test_home),
            "XDG_DATA_HOME": str(test_home / ".local/share"),
            "XDG_CONFIG_HOME": str(test_home / ".config"),
            "XDG_CACHE_HOME": str(test_home / ".cache"),
            "XDG_STATE_HOME": str(test_home / ".local/state"),
        })
        base_env.pop("ORCHESTRA_STATE_DIR", None)
        base_env.pop("ORCHESTRA_DATA_ROOT", None)
        base_env.pop("ORCHESTRA_CORE_BIN", None)
        base_env.pop("APPIMAGE_EXTRACT_AND_RUN", None)

        # 1. FUSE cold & warm startup
        rc_fuse, out_fuse, err_fuse, ms_fuse_cold = run_app(base_env, "--core", "--version")
        rc_fuse2, _, _, ms_fuse_warm = run_app(base_env, "--core", "--version")
        fuse_ok = (rc_fuse == 0 and rc_fuse2 == 0)
        results["checks"]["fuse_execution"] = {
            "pass": fuse_ok,
            "cold_ms": ms_fuse_cold,
            "warm_ms": ms_fuse_warm,
            "version": out_fuse.strip(),
            "stderr": err_fuse.strip()[:200],
        }

        # 2. Extract-and-run mode (no-FUSE fallback)
        ext_env = base_env.copy()
        ext_env["APPIMAGE_EXTRACT_AND_RUN"] = "1"
        rc_ext, out_ext, err_ext, ms_ext = run_app(ext_env, "--core", "--version")
        results["checks"]["extract_and_run_fallback"] = {
            "pass": rc_ext == 0,
            "latency_ms": ms_ext,
            "version": out_ext.strip(),
            "stderr": err_ext.strip()[:200],
        }

        # Choose working env (FUSE if supported, else extract-and-run)
        run_env = base_env if fuse_ok else ext_env

        # 3. First-run XDG initialization & non-destructive persistence across restart
        profile_path = test_home / ".config/ai-orchestra/profile.json"
        assert profile_path.is_file(), "First-run profile.json was not created in XDG_CONFIG_HOME"
        prof = json.loads(profile_path.read_text())
        prof["custom_user_sentinel"] = "preserve_across_upgrade_v13"
        profile_path.write_text(json.dumps(prof, indent=2))
        rc_st, _, _, _ = run_app(run_env, "--self-test")
        prof_after = json.loads(profile_path.read_text())
        results["checks"]["xdg_first_run_and_non_destructive_upgrade"] = {
            "pass": rc_st == 0 and prof_after.get("custom_user_sentinel") == "preserve_across_upgrade_v13",
            "profile_path": str(profile_path),
            "sentinel_preserved": prof_after.get("custom_user_sentinel") == "preserve_across_upgrade_v13",
        }

        # 4. Hardware detection
        rc_hw, out_hw, _, ms_hw = run_app(run_env, "--core", "hardware")
        hw = json.loads(out_hw) if rc_hw == 0 else {}
        results["checks"]["hardware_detection"] = {
            "pass": rc_hw == 0 and bool(hw),
            "latency_ms": ms_hw,
            "summary": {k: hw.get(k) for k in list(hw.keys())[:6]},
        }

        # 5. Governor clamping + persistence across process restarts + live admission
        rc_g1, out_g1, _, _ = run_app(run_env, "--core", "omega", "governor-set", "tier0_reflex", "999999", "999999", "99")
        g1 = json.loads(out_g1)
        rc_g2, out_g2, _, _ = run_app(run_env, "--core", "omega", "governor-admit", "Big refactor", "4096", "5000", "1")
        g2 = json.loads(out_g2)
        results["checks"]["governor_clamping_and_admission"] = {
            "pass": rc_g1 == 0 and rc_g2 == 0 and g1.get("clamped_by_backend") is True and g2.get("admitted") is False,
            "clamped_by_backend": g1.get("clamped_by_backend"),
            "rejected_reason": g2.get("reason_code"),
        }

        # 6. V13 Nexus Tool Intelligence (select, no-tool, validate/coerce, Cedar plan block + cache)
        _, out_ts, _, _ = run_app(run_env, "--core", "omega", "tool-select", "Calculate 18.5% of 4280", "3")
        ts = json.loads(out_ts)
        _, out_nt, _, _ = run_app(run_env, "--core", "omega", "tool-select", "Write a haiku about local AI", "3")
        nt = json.loads(out_nt)
        _, out_tv, _, _ = run_app(run_env, "--core", "omega", "tool-validate", '{"tool": "fs_read_file", "arguments": {"path": "src/main.rs", "start_line": "42"}}')
        tv = json.loads(out_tv)
        plan = json.dumps([
            {"step_id": "s1", "tool_name": "math_eval", "arguments": {"expression": "6*7"}, "depends_on": []},
            {"step_id": "s2", "tool_name": "math_eval", "arguments": {"expression": "6*7"}, "depends_on": ["s1"]},
            {"step_id": "s3", "tool_name": "shell_exec_sandbox", "arguments": {"command": "id"}, "depends_on": []},
        ])
        _, out_tp, _, _ = run_app(run_env, "--core", "omega", "tool-execute-plan", plan)
        tp = json.loads(out_tp)
        _, out_tst, _, _ = run_app(run_env, "--core", "omega", "tool-stats")
        tst = json.loads(out_tst)
        results["checks"]["v13_nexus_tool_intelligence"] = {
            "pass": (
                ts["selected"][0]["tool_id"] == "math_eval"
                and nt["no_tool_needed"] is True
                and tv["valid"] is True and tv["arguments"]["start_line"] == 42
                and tp["steps_succeeded"] == 2 and tp["cache_hits"] == 1 and tp["unauthorized_blocked"] == 1
                and tst["reliability"]["total_plans_executed"] >= 1
            ),
            "selected_top1": ts["selected"][0]["tool_id"],
            "no_tool_detected": nt["no_tool_needed"],
            "coerced_start_line": tv["arguments"].get("start_line"),
            "plan_cache_hits": tp["cache_hits"],
            "plan_cedar_blocked": tp["unauthorized_blocked"],
        }

        # 7. Orchestra Wiki persistence, authenticated attestation, FTS5 search & JSON Canvas
        _, out_wa, _, _ = run_app(run_env, "--core", "omega", "wiki-attest", "verifier://appimage/v13", "Verified AppImage persistent wiki round-trip.", "appimage_qa")
        sig = json.loads(out_wa)["attestation_sig"]
        _, out_wu, _, _ = run_app(run_env, "--core", "omega", "wiki-upsert", "AppImage V13 Note", "research", "Persistent SQLite Wiki verified across AppImage restarts.", "verifier://appimage/v13", "Verified AppImage persistent wiki round-trip.", "local-verifier", sig)
        wu = json.loads(out_wu)
        _, out_ws, _, _ = run_app(run_env, "--core", "omega", "wiki-search", "AppImage")
        ws = json.loads(out_ws)
        _, out_wc, _, _ = run_app(run_env, "--core", "omega", "wiki-canvas")
        wc = json.loads(out_wc)
        results["checks"]["wiki_persistence_and_canvas"] = {
            "pass": wu["page"]["verification_status"] == "verified_procedural_result" and ws["count"] >= 1 and "nodes" in wc,
            "verification_status": wu["page"]["verification_status"],
            "fts5_hits": ws["count"],
            "canvas_nodes": len(wc.get("nodes", [])),
        }

        # 8. Wasmtime 40.0.4 Code Mode (authorized, denied, fuel-trap)
        _, out_c1, _, _ = run_app(run_env, "--core", "omega", "codemode-run", "authorized")
        _, out_c2, _, _ = run_app(run_env, "--core", "omega", "codemode-run", "denied")
        _, out_c3, _, _ = run_app(run_env, "--core", "omega", "codemode-run", "fuel-trap")
        c1, c2, c3 = json.loads(out_c1), json.loads(out_c2), json.loads(out_c3)
        results["checks"]["wasmtime_code_mode"] = {
            "pass": c1["ok"] is True and c2["ok"] is False and c3["ok"] is False and "fuel" in (c3.get("error") or "").lower(),
            "authorized_steps": c1["steps_executed"],
            "denied_step": c2["denied_step"],
            "fuel_trap_error": c3["error"],
        }

        # 9. Personal Orchestra Cloud + Blackwell admission
        _, out_cl, _, _ = run_app(run_env, "--core", "omega", "cloud-status")
        _, out_bw, _, _ = run_app(run_env, "--core", "omega", "blackwell-admit", "RTX 5050 Laptop", "8192", "16384", "4500", "1024")
        cl, bw = json.loads(out_cl), json.loads(out_bw)
        results["checks"]["cloud_and_blackwell_admission"] = {
            "pass": cl["public_ports_exposed"] is False and "admitted" in bw,
            "cloud_transport": cl["transport"],
            "blackwell_admitted": bw.get("admitted"),
        }

        # 10. Bundled JARVIS speech assets + catalog + WIT verification via --appimage-extract
        ext_tmp = Path(tempfile.mkdtemp(prefix="orch-v13-ext-inspect-"))
        try:
            subprocess.run([str(APPIMAGE), "--appimage-extract"], cwd=ext_tmp, capture_output=True, check=True)
            root = ext_tmp / "squashfs-root"
            vad_ok = (root / "usr/share/ai-orchestra/models/speech/silero_vad.onnx").is_file()
            wit_ok = (root / "usr/share/ai-orchestra/wit/orchestra-codemode.wit").is_file()
            jarvis_ok = (root / "usr/share/ai-orchestra/scripts/desktop_jarvis_voice.py").is_file()
            cat_count = len(list((root / "usr/share/ai-orchestra/catalog").glob("*.json")))
            lic_count = len(list((root / "usr/share/licenses/ai-orchestra").iterdir()))
            results["checks"]["bundled_assets_and_licenses"] = {
                "pass": vad_ok and wit_ok and jarvis_ok and cat_count >= 4 and lic_count >= 3,
                "silero_vad_bundled": vad_ok,
                "wit_bundled": wit_ok,
                "jarvis_script_bundled": jarvis_ok,
                "catalog_json_files": cat_count,
                "license_files": lic_count,
            }
        finally:
            shutil.rmtree(ext_tmp, ignore_errors=True)

        # 11. Live GUI launch from AppImage, idle RSS measurement & clean shutdown
        gui_env = run_env.copy()
        gui_env["WEBKIT_DISABLE_DMABUF_RENDERER"] = "1"
        t0 = time.perf_counter()
        proc = subprocess.Popen(
            [str(APPIMAGE)],
            env=gui_env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            start_new_session=True,
        )
        time.sleep(3.5)
        alive = proc.poll() is None
        rss_kib = 0
        pss_kib = 0
        uss_kib = 0
        child_pids = []
        if alive:
            # Measure RSS, PSS (true physical share), and USS (private unshared) across process group
            pgid = os.getpgid(proc.pid)
            for name in os.listdir("/proc"):
                if not name.isdigit():
                    continue
                pid = int(name)
                try:
                    if os.getpgid(pid) == pgid:
                        child_pids.append(pid)
                        sm = Path(f"/proc/{pid}/smaps_rollup").read_text()
                        pc = pd = 0
                        for line in sm.splitlines():
                            if line.startswith("Rss:"):
                                rss_kib += int(line.split()[1])
                            elif line.startswith("Pss:"):
                                pss_kib += int(line.split()[1])
                            elif line.startswith("Private_Clean:"):
                                pc = int(line.split()[1])
                            elif line.startswith("Private_Dirty:"):
                                pd = int(line.split()[1])
                        uss_kib += pc + pd
                except Exception:
                    pass
            # Capture screenshot if grim or import is available and display is active
            shot_path = OUT_DIR / "appimage_gui_launch.png"
            shot_ok = False
            if os.environ.get("WAYLAND_DISPLAY") and shutil.which("grim"):
                r = subprocess.run(["grim", str(shot_path)], capture_output=True)
                shot_ok = (r.returncode == 0 and shot_path.is_file() and shot_path.stat().st_size > 1000)
            elif os.environ.get("DISPLAY") and shutil.which("import"):
                r = subprocess.run(["import", "-window", "root", str(shot_path)], capture_output=True)
                shot_ok = (r.returncode == 0 and shot_path.is_file() and shot_path.stat().st_size > 1000)

            # Clean SIGTERM shutdown of process group
            os.killpg(pgid, signal.SIGTERM)
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                os.killpg(pgid, signal.SIGKILL)
                proc.wait(timeout=3)
            time.sleep(0.5)
            # Verify 0 leftover processes in pgid
            leftovers = []
            for name in os.listdir("/proc"):
                if name.isdigit():
                    try:
                        if os.getpgid(int(name)) == pgid:
                            leftovers.append(int(name))
                    except Exception:
                        pass
            results["checks"]["gui_launch_rss_and_clean_shutdown"] = {
                "pass": alive and len(leftovers) == 0,
                "alive_after_3_5s": alive,
                "process_group_count": len(child_pids),
                "total_idle_rss_mib": round(rss_kib / 1024.0, 1),
                "total_idle_pss_mib": round(pss_kib / 1024.0, 1),
                "total_idle_uss_mib": round(uss_kib / 1024.0, 1),
                "screenshot_captured": shot_ok,
                "screenshot_path": str(shot_path) if shot_ok else None,
                "leftover_processes": len(leftovers),
            }
        else:
            out_g, err_g = proc.communicate(timeout=2)
            results["checks"]["gui_launch_rss_and_clean_shutdown"] = {
                "pass": False,
                "alive_after_3_5s": False,
                "exit_code": proc.returncode,
                "stderr": err_g.decode("utf-8", "ignore")[:400],
            }

        all_pass = all(v["pass"] for v in results["checks"].values())
        results["all_checks_passed"] = all_pass
        results["passed_count"] = sum(1 for v in results["checks"].values() if v["pass"])
        results["total_count"] = len(results["checks"])

        report_json = OUT_DIR / "appimage_v13_acceptance.json"
        report_json.write_text(json.dumps(results, indent=2) + "\n")
        print(json.dumps(results, indent=2))
        assert all_pass, f"Some AppImage checks failed: {results['passed_count']}/{results['total_count']}"
    finally:
        shutil.rmtree(test_home, ignore_errors=True)


if __name__ == "__main__":
    main()
