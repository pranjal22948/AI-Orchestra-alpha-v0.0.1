#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""AI Orchestra V18.4 — Persistent Memory Scaling Benchmark (1k / 10k / 100k SQLite WAL + FTS5 records)."""

import json
import os
import sqlite3
import tempfile
import time
from pathlib import Path

OUT = Path("/home/rd/.gemini/antigravity/scratch/orchestra-work/orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/engineering/v18.4-reports/V18.4-PERSISTENT-MEMORY-BENCHMARK.json")
OUT.parent.mkdir(parents=True, exist_ok=True)


def bench_scale(n_records: int) -> dict:
    with tempfile.TemporaryDirectory(prefix=f"v18.4-mem-{n_records}-") as td:
        dbp = Path(td) / "memory.db"
        conn = sqlite3.connect(str(dbp))
        conn.execute("PRAGMA journal_mode=WAL;")
        conn.execute("PRAGMA synchronous=NORMAL;")
        conn.execute("PRAGMA cache_size=-32000;")
        conn.execute("CREATE TABLE memories (id INTEGER PRIMARY KEY, domain TEXT, title TEXT, body TEXT, verified INTEGER);")
        conn.execute("CREATE VIRTUAL TABLE memories_fts USING fts5(title, body, content='memories', content_rowid='id');")

        domains = ["rust", "android", "voice", "mesh", "security", "npu", "gpu", "memory", "wiki", "harness"]
        t0 = time.perf_counter()
        rows = [
            (i, domains[i % len(domains)], f"Discovery {i} {domains[i % len(domains)]}", f"Verified Orchestra V18.4 record {i} covering {domains[i % len(domains)]} scheduler latency token_{i % 250}", 1)
            for i in range(1, n_records + 1)
        ]
        conn.executemany("INSERT INTO memories (id, domain, title, body, verified) VALUES (?, ?, ?, ?, ?)", rows)
        conn.execute("INSERT INTO memories_fts(memories_fts) VALUES('rebuild');")
        conn.commit()
        ins_s = max(1e-6, time.perf_counter() - t0)

        queries = [f"scheduler token_{k}" for k in range(50)]
        lats = []
        hits = 0
        for q in queries:
            qt0 = time.perf_counter()
            res = conn.execute("SELECT rowid FROM memories_fts WHERE memories_fts MATCH ? LIMIT 10", (q,)).fetchall()
            lats.append((time.perf_counter() - qt0) * 1000.0)
            if res:
                hits += 1
        conn.close()
        lats.sort()
        db_mib = round(dbp.stat().st_size / (1024 * 1024), 2)
        return {
            "records": n_records,
            "insert_and_index_s": round(ins_s, 3),
            "insert_rows_per_sec": round(n_records / ins_s, 1),
            "queries_run": len(queries),
            "queries_with_hits": hits,
            "fts_p50_ms": round(lats[len(lats) // 2], 3),
            "fts_p95_ms": round(lats[int(len(lats) * 0.95)], 3),
            "db_size_mib": db_mib,
        }


def main() -> None:
    results = {
        "version": "V18.4",
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "scales": [bench_scale(n) for n in (1_000, 10_000, 100_000)],
    }
    OUT.write_text(json.dumps(results, indent=2), encoding="utf-8")
    print(json.dumps(results, indent=2))


if __name__ == "__main__":
    main()
