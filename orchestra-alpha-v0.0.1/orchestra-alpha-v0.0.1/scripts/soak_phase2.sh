#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Phase II / M1 20-iteration bounded soak & telemetry harness for orchestra-core.
# Exercises:
#   1. VEX SQLite FTS5 (vex add / search / verify)
#   2. Memory Fabric L1-L4 (memory-fabric put / get / status / verify)
#   3. Live GGUF v3 header inspection (aie-gguf on /tmp/ollama-models/blobs/* or fallback test GGUF)
#   4. Sentinel diagnostics + Bubblewrap probe (sentinel diagnostics / bwrap --ro-bind ... true)
#   5. Synthetic Vault lease lifecycle (orchestra-core vault if available + vault.ts module check)
#   6. Workflow persistence / 5-node branching DAG execution (workflow-run -)
#   7. Forge Git diff (read-only git status & diff)
#   8. CPU / RAM / swap / RSS / PSS / temp-size / stray-process telemetry (baseline vs post)
set -euo pipefail

ITERS="${1:-20}"
BIN_CORE="${2:-/tmp/orchestra-target/release/orchestra-core}"
OUT_DIR="${3:-/tmp/orchestra-soak-phase2}"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

if [[ -d /home/rd/.local/node24/bin ]]; then
  export PATH="/home/rd/.local/node24/bin:$PATH"
fi

for cmd in python3 git free swapon du; do
  command -v "$cmd" >/dev/null 2>&1 || { echo "MISSING_TOOL: $cmd"; exit 2; }
done
test -x "$BIN_CORE" || { echo "MISSING_CORE_BIN: $BIN_CORE"; exit 2; }

mkdir -p "$OUT_DIR"
SOAK_DIR="$(mktemp -d /tmp/orchestra-soak-XXXXXX)"
mkdir -p "$SOAK_DIR/data/Memory-Fabric" "$SOAK_DIR/home/.local/share" "$SOAK_DIR/home/.config"

cleanup() {
  rm -rf "$SOAK_DIR"
}
trap cleanup EXIT INT TERM

export HOME="$SOAK_DIR/home"
export XDG_DATA_HOME="$SOAK_DIR/home/.local/share"
export XDG_CONFIG_HOME="$SOAK_DIR/home/.config"
export ORCHESTRA_DATA_ROOT="$SOAK_DIR/data"

python3 - "$ITERS" "$BIN_CORE" "$OUT_DIR" "$SOAK_DIR" "$REPO_ROOT" <<'PY'
import glob
import json
import os
import shutil
import struct
import subprocess
import sys
import time

iters = int(sys.argv[1])
bin_core = sys.argv[2]
out_dir = sys.argv[3]
soak_dir = sys.argv[4]
repo_root = sys.argv[5]

vex_db = os.path.join(soak_dir, "data", "vex.db")
mf_root = os.path.join(soak_dir, "data", "Memory-Fabric")
wf_path = os.path.join(soak_dir, "workflow-branching.json")
node_bin = shutil.which("node")
bwrap_bin = shutil.which("bwrap")
vault_ts = os.path.join(repo_root, "desktop-next", "src", "lib", "utils", "vault.ts")


def read_cpu_totals():
    with open("/proc/stat") as f:
        line = f.readline().split()
    vals = [int(x) for x in line[1:]]
    idle = vals[3] + (vals[4] if len(vals) > 4 else 0)
    total = sum(vals)
    return total - idle, total


def read_meminfo_mib():
    info = {}
    with open("/proc/meminfo") as f:
        for line in f:
            k, rest = line.split(":", 1)
            info[k] = int(rest.strip().split()[0]) // 1024
    swap_used = max(0, info.get("SwapTotal", 0) - info.get("SwapFree", 0))
    return {
        "total_ram_mib": info.get("MemTotal", 0),
        "available_ram_mib": info.get("MemAvailable", 0),
        "swap_total_mib": info.get("SwapTotal", 0),
        "swap_used_mib": swap_used,
    }


def read_swapon_summary():
    res = subprocess.run(["swapon", "--show=NAME,TYPE,SIZE,USED", "--bytes", "--noheadings"], capture_output=True, text=True, check=False)
    devices = []
    disk_swap_used_bytes = 0
    disk_swap_size_bytes = 0
    for line in res.stdout.splitlines():
        parts = line.split()
        if len(parts) >= 4:
            name, stype, size, used = parts[0], parts[1], int(parts[2]), int(parts[3])
            devices.append({"name": name, "type": stype, "size_bytes": size, "used_bytes": used})
            if "zram" not in name and stype == "file":
                disk_swap_used_bytes += used
                disk_swap_size_bytes += size
    return {"devices": devices, "disk_swap_used_bytes": disk_swap_used_bytes, "disk_swap_size_bytes": disk_swap_size_bytes}


def read_free_m():
    res = subprocess.run(["free", "-m"], capture_output=True, text=True, check=False)
    return res.stdout.strip()


def read_proc_rss_pss_kb(pid):
    rss_kb = None
    pss_kb = None
    try:
        with open(f"/proc/{pid}/smaps_rollup") as f:
            for line in f:
                if line.startswith("Rss:"):
                    rss_kb = int(line.split()[1])
                elif line.startswith("Pss:"):
                    pss_kb = int(line.split()[1])
    except Exception:
        pass
    if rss_kb is None:
        try:
            with open(f"/proc/{pid}/status") as f:
                for line in f:
                    if line.startswith("VmRSS:"):
                        rss_kb = int(line.split()[1])
                        break
        except Exception:
            pass
    return {"rss_kb": rss_kb, "pss_kb": pss_kb}


def dir_size_bytes(path):
    res = subprocess.run(["du", "-sb", path], capture_output=True, text=True, check=False)
    if res.returncode == 0 and res.stdout.strip():
        return int(res.stdout.split()[0])
    return 0


def find_soak_strays(tag):
    strays = []
    for name in os.listdir("/proc"):
        if not name.isdigit():
            continue
        pid = int(name)
        if pid == os.getpid():
            continue
        try:
            cmd = open(f"/proc/{pid}/cmdline", "rb").read().replace(b"\x00", b" ").decode("utf-8", "ignore")
            env = open(f"/proc/{pid}/environ", "rb").read().replace(b"\x00", b" ").decode("utf-8", "ignore")
            if tag in env or tag in cmd:
                strays.append({"pid": pid, "cmd": cmd.strip()})
        except Exception:
            pass
    return strays


def pick_gguf_target():
    for p in sorted(glob.glob("/tmp/ollama-models/blobs/*")):
        if os.path.isfile(p):
            try:
                with open(p, "rb") as f:
                    if f.read(4) == b"GGUF":
                        return p, "live_ollama_blob"
            except OSError:
                pass
    # Fallback valid minimal GGUF v3 header (magic, version=3, tensor_count=0, kv_count=1: general.architecture="llama")
    synth = os.path.join(soak_dir, "synthetic-v3.gguf")
    def pack_str(s):
        b = s.encode("utf-8")
        return struct.pack("<Q", len(b)) + b
    with open(synth, "wb") as f:
        f.write(b"GGUF")
        f.write(struct.pack("<IQQ", 3, 0, 1))
        f.write(pack_str("general.architecture"))
        f.write(struct.pack("<I", 8))  # GGUF_TYPE_STRING
        f.write(pack_str("llama"))
    return synth, "synthetic_gguf_fallback"


def run_cmd(args, stdin_text=None, check=True):
    res = subprocess.run(args, input=stdin_text, capture_output=True, text=True, timeout=30)
    if check and res.returncode != 0:
        raise RuntimeError(f"Command failed ({res.returncode}): {' '.join(args)}\nstderr: {res.stderr}\nstdout: {res.stdout}")
    return res


def probe_json_subcommand(args):
    res = subprocess.run(args, capture_output=True, text=True, timeout=10)
    if res.returncode != 0:
        return False
    try:
        json.loads(res.stdout)
        return True
    except Exception:
        return False


has_sentinel_cli = probe_json_subcommand([bin_core, "sentinel", "diagnostics"])
has_vault_cli = probe_json_subcommand([bin_core, "vault", "list", "--data-root", os.path.join(soak_dir, "data")])
gguf_path, gguf_source = pick_gguf_target()

branching_workflow = {
    "schema": "orchestra-workflow/2.1",
    "id": "soak-branching-5node",
    "name": "Soak Branching DAG",
    "permissions_granted": True,
    "nodes": [
        {"id": "b-trig", "label": "Manual Trigger", "node_type": "manual_trigger", "category": "trigger", "x": 40, "y": 160, "input_port": None, "output_port": "text", "enabled": True, "requires_approval": False, "config": {"payload": "soak-phase2"}},
        {"id": "b-upper", "label": "Uppercase", "node_type": "transform_upper", "category": "logic", "x": 300, "y": 70, "input_port": "text", "output_port": "text", "enabled": True, "requires_approval": False, "config": {}},
        {"id": "b-count", "label": "Char Count", "node_type": "transform_count_chars", "category": "logic", "x": 300, "y": 250, "input_port": "text", "output_port": "number", "enabled": True, "requires_approval": False, "config": {}},
        {"id": "b-out-a", "label": "Output A", "node_type": "save_result", "category": "output", "x": 580, "y": 70, "input_port": "text", "output_port": None, "enabled": True, "requires_approval": False, "config": {}},
        {"id": "b-out-b", "label": "Output B", "node_type": "save_result", "category": "output", "x": 580, "y": 250, "input_port": "number", "output_port": None, "enabled": True, "requires_approval": False, "config": {}},
    ],
    "edges": [
        {"id": "e1", "from_node": "b-trig", "to_node": "b-upper"},
        {"id": "e2", "from_node": "b-trig", "to_node": "b-count"},
        {"id": "e3", "from_node": "b-upper", "to_node": "b-out-a"},
        {"id": "e4", "from_node": "b-count", "to_node": "b-out-b"},
    ],
}

# Baseline telemetry
t0 = time.monotonic()
cpu_start = read_cpu_totals()
baseline = {
    "mem": read_meminfo_mib(),
    "swap": read_swapon_summary(),
    "free_m": read_free_m(),
    "proc": read_proc_rss_pss_kb(os.getpid()),
    "temp_dir_bytes": dir_size_bytes(soak_dir),
    "stray_processes": len(find_soak_strays(soak_dir)),
}

iter_metrics = []
for i in range(1, iters + 1):
    it_t0 = time.monotonic()

    # 1. VEX SQLite FTS5
    run_cmd([
        bin_core, "vex", "add", vex_db,
        "--task", f"soak iteration {i} telemetry matrix",
        "--model", "qwen2.5:0.5b",
        "--outcome", "verified_success",
        "--verifier", "soak-phase2",
        "--evidence", f"iter={i} verified",
        "--tokens", "0",
        "--latency-ms", "5",
    ])
    vex_search = json.loads(run_cmd([bin_core, "vex", "search", vex_db, "telemetry", "--limit", "5"]).stdout)
    assert vex_search.get("fts5") is True and vex_search.get("count", 0) >= 1, f"VEX search failed: {vex_search}"
    vex_verify = json.loads(run_cmd([bin_core, "vex", "verify", vex_db]).stdout)
    assert vex_verify.get("valid") is True, f"VEX verify failed: {vex_verify}"

    # 2. Memory Fabric L1-L4
    ctx = f"soak-ctx-{i}"
    payload_text = f"soak-memory-payload-{i}"
    run_cmd([
        bin_core, "memory-fabric", "put",
        "--root", mf_root,
        "--scope", "soak-phase2",
        "--kind", "verified_response",
        "--context", ctx,
        "--text", payload_text,
    ])
    mf_get = json.loads(run_cmd([
        bin_core, "memory-fabric", "get",
        "--root", mf_root,
        "--scope", "soak-phase2",
        "--kind", "verified_response",
        "--context", ctx,
    ]).stdout)
    assert mf_get.get("hit") is True and mf_get.get("text") == payload_text, f"Memory Fabric get mismatch: {mf_get}"
    mf_status = json.loads(run_cmd([bin_core, "memory-fabric", "status", "--root", mf_root]).stdout)
    assert mf_status.get("entries", 0) >= 1 and mf_status.get("budget_bytes", 0) > 0, f"Memory Fabric status invalid: {mf_status}"
    mf_verify = json.loads(run_cmd([bin_core, "memory-fabric", "verify", "--root", mf_root]).stdout)
    assert mf_verify.get("all_valid") is True, f"Memory Fabric verify failed: {mf_verify}"

    # 3. Live GGUF v3 header inspection
    gguf_out = json.loads(run_cmd([bin_core, "aie-gguf", gguf_path]).stdout)
    assert gguf_out.get("version") in (2, 3), f"Unexpected GGUF version: {gguf_out}"
    if gguf_source == "live_ollama_blob":
        assert gguf_out.get("tensor_count", 0) > 0, f"Expected tensors in live GGUF blob: {gguf_out}"

    # 4. Sentinel diagnostics + Bubblewrap probe
    if has_sentinel_cli:
        sent_out = json.loads(run_cmd([bin_core, "sentinel", "diagnostics"]).stdout)
        assert sent_out.get("running_as_root") is False, f"Sentinel reports root: {sent_out}"
        assert sent_out.get("strict_sandbox_mode") is False, f"Unexpected strict_sandbox_mode: {sent_out}"
    else:
        run_cmd([bin_core, "shield", "default-policy"])
    if bwrap_bin:
        run_cmd([
            bwrap_bin,
            "--ro-bind", "/usr", "/usr",
            "--ro-bind", "/lib", "/lib",
            "--ro-bind", "/lib64", "/lib64",
            "--unshare-pid",
            "--die-with-parent",
            "/usr/bin/true",
        ])

    # 5. Synthetic Vault lease lifecycle
    if has_vault_cli:
        reg = json.loads(run_cmd([
            bin_core, "vault", "register-synthetic",
            "--data-root", os.path.join(soak_dir, "data"),
            "--label", f"soak-cred-{i}",
            "--scope", "ollama:local",
        ]).stdout)
        handle = reg["handle"]
        lease = json.loads(run_cmd([
            bin_core, "vault", "issue-lease",
            "--data-root", os.path.join(soak_dir, "data"),
            "--handle", handle,
            "--scope", "ollama:local",
            "--session", f"sess-{i}",
            "--op", "infer",
            "--ttl-secs", "30",
        ]).stdout)
        ver = json.loads(run_cmd([
            bin_core, "vault", "verify-lease",
            "--data-root", os.path.join(soak_dir, "data"),
            "--lease-id", lease["lease_id"],
            "--scope", "ollama:local",
            "--session", f"sess-{i}",
            "--op", "infer",
            "--nonce", lease["nonce"],
        ]).stdout)
        assert ver.get("ok") is True, f"Vault lease verify failed: {ver}"
        run_cmd([
            bin_core, "vault", "revoke-lease",
            "--data-root", os.path.join(soak_dir, "data"),
            "--lease-id", lease["lease_id"],
        ])
    elif node_bin and os.path.isfile(vault_ts):
        js = f"""
        import({json.dumps(vault_ts)}).then(m => {{
          const v = new m.SyntheticVaultBroker();
          const meta = v.registerSynthetic('Soak {i}', 'ollama:local', 'api_key');
          if (!meta.handle.startsWith('cred://synthetic/')) throw new Error('bad handle');
          const lease = v.issueLease(meta.handle, 'ollama:local', 30000, 1000);
          if (!v.authorizeUse(lease.leaseId, 'ollama:local', lease.nonce, 2000).ok) throw new Error('valid failed');
          if (v.authorizeUse(lease.leaseId, 'ollama:local', lease.nonce, 2001).ok) throw new Error('replay allowed');
          const lease2 = v.issueLease(meta.handle, 'ollama:local', 1000, 1000);
          v.revokeLease(lease2.leaseId);
          if (v.authorizeUse(lease2.leaseId, 'ollama:local', lease2.nonce, 1500).ok) throw new Error('revoked allowed');
        }});
        """
        run_cmd([node_bin, "-e", js])
    else:
        raise RuntimeError("Neither orchestra-core vault CLI nor node+vault.ts available for Vault lease check")

    # 6. Workflow persistence + 5-node branching DAG execution
    with open(wf_path, "w") as f:
        json.dump(branching_workflow, f)
    with open(wf_path) as f:
        wf_raw = f.read()
    wf_out = json.loads(run_cmd([bin_core, "workflow-run", "-"], stdin_text=wf_raw).stdout)
    assert wf_out.get("valid") is True and wf_out.get("ok") is True, f"Workflow DAG failed: {wf_out}"
    assert wf_out.get("ai_tokens_used") == 0, f"Expected 0 AI tokens: {wf_out}"
    recs = wf_out.get("records", [])
    assert len(recs) == 5 and all(r.get("state") == "completed" for r in recs), f"Expected 5 completed nodes: {recs}"

    # 7. Forge Git diff (read-only)
    run_cmd(["git", "-C", repo_root, "status", "--short", "--branch"])
    run_cmd(["git", "-C", repo_root, "diff", "--stat", "--", "rust-core/", "desktop-next/", "scripts/"])

    # 8. Per-iteration telemetry sample
    it_ms = round((time.monotonic() - it_t0) * 1000.0, 2)
    mem_now = read_meminfo_mib()
    proc_now = read_proc_rss_pss_kb(os.getpid())
    iter_metrics.append({
        "iter": i,
        "elapsed_ms": it_ms,
        "available_ram_mib": mem_now["available_ram_mib"],
        "swap_used_mib": mem_now["swap_used_mib"],
        "rss_kb": proc_now["rss_kb"],
        "pss_kb": proc_now["pss_kb"],
        "temp_dir_bytes": dir_size_bytes(soak_dir),
    })

elapsed_s = round(time.monotonic() - t0, 3)
cpu_end = read_cpu_totals()
da = max(0, cpu_end[0] - cpu_start[0])
dt = max(1, cpu_end[1] - cpu_start[1])
cpu_pct = round((da / dt) * 100.0, 2)

strays = find_soak_strays(soak_dir)
post = {
    "mem": read_meminfo_mib(),
    "swap": read_swapon_summary(),
    "free_m": read_free_m(),
    "proc": read_proc_rss_pss_kb(os.getpid()),
    "temp_dir_bytes": dir_size_bytes(soak_dir),
    "stray_processes": len(strays),
    "stray_details": strays,
}

assert len(strays) == 0, f"Leaked stray processes detected: {strays}"
assert post["swap"]["disk_swap_used_bytes"] == 0, f"Disk-backed swap used detected: {post['swap']}"

summary = {
    "ok": True,
    "iterations": iters,
    "elapsed_s": elapsed_s,
    "cpu_usage_pct": cpu_pct,
    "gguf_target": gguf_path,
    "gguf_source": gguf_source,
    "sentinel_mode": "cli" if has_sentinel_cli else "bwrap_plus_shield_probe",
    "vault_mode": "cli" if has_vault_cli else "ts_module_node24",
    "baseline": baseline,
    "post": post,
    "deltas": {
        "available_ram_mib": post["mem"]["available_ram_mib"] - baseline["mem"]["available_ram_mib"],
        "swap_used_mib": post["mem"]["swap_used_mib"] - baseline["mem"]["swap_used_mib"],
        "rss_kb": (post["proc"]["rss_kb"] or 0) - (baseline["proc"]["rss_kb"] or 0),
        "pss_kb": (post["proc"]["pss_kb"] or 0) - (baseline["proc"]["pss_kb"] or 0),
        "temp_dir_bytes": post["temp_dir_bytes"] - baseline["temp_dir_bytes"],
    },
    "iterations_detail": iter_metrics,
}

report_path = os.path.join(out_dir, "soak-phase2-results.json")
with open(report_path, "w") as f:
    json.dump(summary, f, indent=2)

print(
    f"SOAK_PHASE2_PASS: iters={iters} elapsed_s={elapsed_s} cpu_pct={cpu_pct} "
    f"avail_ram_mib={post['mem']['available_ram_mib']} swap_used_mib={post['mem']['swap_used_mib']} "
    f"rss_delta_kb={summary['deltas']['rss_kb']} pss_delta_kb={summary['deltas']['pss_kb']} "
    f"temp_bytes={post['temp_dir_bytes']} stray={post['stray_processes']} report={report_path}"
)
PY
