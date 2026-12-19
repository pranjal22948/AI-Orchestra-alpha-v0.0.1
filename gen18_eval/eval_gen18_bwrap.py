#!/usr/bin/env python3
"""Generation XVIII Isolated Bubblewrap Evaluator (GitHub Actions ubuntu-latest).

Evaluates:
1. 48-task coding suite (`gen18-coding48-fixed14b.jsonl`) inside `bwrap --unshare-all`.
2. 6-task Multi-File Python + Rust SWE suite (`gen18-swe-multifile-raw.jsonl`)
   inside `bwrap --unshare-all` (multi-file Python packages + `rustc --test` for Rust).

Fails closed if `bwrap` is unavailable. Zero direct host execution.
"""
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

sys.path.insert(0, "orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/scripts")
sys.path.insert(0, "scripts")
from coding_48_suite import build_coding_48_suite
CODING_48_TASKS = build_coding_48_suite()
from swe_multifile_suite import SWE_TASKS


def extract_code(text):
    m = re.search(r"```(?:python|py|rust|rs)?\s*\n(.*?)```", text or "", re.S)
    return m.group(1).strip() if m else (text or "").strip()


def bwrap_cmd(work_dir, cmd):
    base = [
        "bwrap",
        "--unshare-all",
        "--die-with-parent",
        "--ro-bind", "/usr", "/usr",
        "--ro-bind", "/bin", "/bin",
        "--ro-bind", "/lib", "/lib",
        "--proc", "/proc",
        "--dev", "/dev",
        "--tmpfs", "/tmp",
        "--bind", work_dir, "/work",
        "--chdir", "/work",
        "--clearenv",
        "--setenv", "PATH", "/usr/local/bin:/usr/bin:/bin",
        "--setenv", "HOME", "/tmp",
        "--setenv", "PYTHONDONTWRITEBYTECODE", "1",
    ]
    if os.path.exists("/lib64"):
        base += ["--ro-bind", "/lib64", "/lib64"]
    if os.path.exists("/etc"):
        base += ["--ro-bind", "/etc", "/etc"]
    if os.path.exists("/opt"):
        base += ["--ro-bind", "/opt", "/opt"]
    if os.path.exists("/home/runner/.rustup"):
        base += ["--ro-bind", "/home/runner/.rustup", "/rustup", "--setenv", "RUSTUP_HOME", "/rustup"]
    if os.path.exists("/home/runner/.cargo"):
        base += ["--ro-bind", "/home/runner/.cargo", "/cargo", "--setenv", "CARGO_HOME", "/cargo", "--setenv", "PATH", "/cargo/bin:/usr/local/bin:/usr/bin:/bin"]
    return base + cmd


def eval_coding48(jsonl_path):
    if not shutil.which("bwrap"):
        return {"status": "BLOCKED", "reason": "bwrap_unavailable"}
    by_id = {t["id"]: t for t in CODING_48_TASKS}
    rows = []
    by_cfg = {}
    with open(jsonl_path, encoding="utf-8") as fh:
        for line in fh:
            if not line.strip():
                continue
            rec = json.loads(line)
            t = by_id[rec["task_id"]]
            code = extract_code(rec["candidate_response"])
            td = tempfile.mkdtemp(prefix="bwrap_c48_")
            try:
                cand_file = os.path.join(td, "candidate.py")
                with open(cand_file, "w", encoding="utf-8") as out:
                    out.write(code + "\n\n" + t["test_harness"] + "\n")
                p = subprocess.run(
                    bwrap_cmd(td, ["python3", "-I", "/work/candidate.py"]),
                    capture_output=True,
                    text=True,
                    timeout=10,
                )
                ok = p.returncode == 0
                detail = "bwrap_pass" if ok else f"rc={p.returncode}:{(p.stderr or p.stdout).strip()[:260]}"
            except subprocess.TimeoutExpired:
                ok = False
                detail = "timeout"
            finally:
                shutil.rmtree(td, ignore_errors=True)

            cfg = rec["config"]
            row = {
                "config": cfg,
                "model": rec["model"],
                "task_id": rec["task_id"],
                "domain": rec["domain"],
                "split": rec["split"],
                "correct": ok,
                "status": "correct" if ok else ("timed_out" if detail == "timeout" else "incorrect"),
                "detail": detail,
                "completion_tokens": rec.get("completion_tokens", 0),
                "elapsed_s": rec.get("elapsed_s", 0.0),
            }
            rows.append(row)
            st = by_cfg.setdefault(cfg, {"total": 0, "correct": 0, "blocked": 0, "incorrect": 0, "timed_out": 0, "by_split": {}})
            st["total"] += 1
            if ok:
                st["correct"] += 1
            elif detail == "timeout":
                st["timed_out"] += 1
            else:
                st["incorrect"] += 1
            sp = st["by_split"].setdefault(rec["split"], {"correct": 0, "total": 0})
            sp["total"] += 1
            if ok:
                sp["correct"] += 1

    for cfg, st in by_cfg.items():
        st["accuracy"] = round(st["correct"] / max(st["total"], 1), 4)
        for sp, sv in st["by_split"].items():
            sv["accuracy"] = round(sv["correct"] / max(sv["total"], 1), 4)

    return {"environment": "github_actions_ubuntu_bwrap", "total_evaluated": len(rows), "by_config": by_cfg, "rows": rows}


def eval_swe_multifile(jsonl_path):
    if not shutil.which("bwrap"):
        return {"status": "BLOCKED", "reason": "bwrap_unavailable"}
    by_id = {t["id"]: t for t in SWE_TASKS}
    rows = []
    by_cfg = {}
    with open(jsonl_path, encoding="utf-8") as fh:
        for line in fh:
            if not line.strip():
                continue
            rec = json.loads(line)
            t = by_id[rec["task_id"]]
            code = extract_code(rec["candidate_response"])
            td = tempfile.mkdtemp(prefix="bwrap_swe_")
            try:
                # Write all project files, then overwrite target_file with candidate patch
                for rel, content in t["files"].items():
                    fp = os.path.join(td, rel)
                    os.makedirs(os.path.dirname(fp), exist_ok=True)
                    with open(fp, "w", encoding="utf-8") as out:
                        out.write(content)
                    # ensure Python packages have __init__.py
                    if rel.endswith(".py") and os.path.dirname(rel):
                        init_p = os.path.join(os.path.dirname(fp), "__init__.py")
                        if not os.path.exists(init_p):
                            open(init_p, "w").close()
                target_fp = os.path.join(td, t["target_file"])
                with open(target_fp, "w", encoding="utf-8") as out:
                    out.write(code + "\n")

                if t["lang"] == "python":
                    test_fp = os.path.join(td, "run_hidden_tests.py")
                    with open(test_fp, "w", encoding="utf-8") as out:
                        out.write("import sys; sys.path.insert(0, '/work')\n" + t["hidden_test"] + "\nprint('PASS')\n")
                    p = subprocess.run(
                        bwrap_cmd(td, ["python3", "/work/run_hidden_tests.py"]),
                        capture_output=True,
                        text=True,
                        timeout=15,
                    )
                    ok = p.returncode == 0
                    detail = "bwrap_py_pass" if ok else f"rc={p.returncode}:{(p.stderr or p.stdout).strip()[:260]}"
                else:
                    # Rust: append hidden_test to src/lib.rs, compile & run inside bwrap with rustc --test
                    with open(target_fp, "a", encoding="utf-8") as out:
                        out.write("\n#[cfg(test)]\nmod hidden_tests {\nuse super::*;\n" + t["hidden_test"] + "\n}\n")
                    p = subprocess.run(
                        bwrap_cmd(td, ["bash", "-lc", "rustc --test /work/src/lib.rs -o /tmp/test_bin && /tmp/test_bin"]),
                        capture_output=True,
                        text=True,
                        timeout=30,
                    )
                    ok = p.returncode == 0
                    detail = "bwrap_rs_pass" if ok else f"rc={p.returncode}:{(p.stderr or p.stdout).strip()[:260]}"
            except subprocess.TimeoutExpired:
                ok = False
                detail = "timeout"
            finally:
                shutil.rmtree(td, ignore_errors=True)

            cfg = rec["config"]
            rows.append({
                "config": cfg,
                "task_id": rec["task_id"],
                "lang": t["lang"],
                "category": t["category"],
                "split": t["split"],
                "correct": ok,
                "detail": detail,
                "completion_tokens": rec.get("completion_tokens", 0),
                "elapsed_s": rec.get("elapsed_s", 0.0),
            })
            st = by_cfg.setdefault(cfg, {"total": 0, "correct": 0})
            st["total"] += 1
            if ok:
                st["correct"] += 1

    for cfg, st in by_cfg.items():
        st["accuracy"] = round(st["correct"] / max(st["total"], 1), 4)
    return {"environment": "github_actions_ubuntu_bwrap", "total_evaluated": len(rows), "by_config": by_cfg, "rows": rows}


def main():
    c48_res = eval_coding48(sys.argv[1])
    swe_res = eval_swe_multifile(sys.argv[2])
    out = {"coding48": c48_res, "swe_multifile": swe_res}
    json.dump(out, open(sys.argv[3], "w", encoding="utf-8"), indent=2)
    print("CODING48:", json.dumps(c48_res.get("by_config"), indent=2))
    print("SWE_MULTIFILE:", json.dumps(swe_res.get("by_config"), indent=2))


if __name__ == "__main__":
    main()
