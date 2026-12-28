# AI Orchestra — Memory, KV-Cache & Storage Optimization Research

> **Guiding Principle:** Prefer lightweight embedded Rust/C implementations (`SQLite` + `sqlite-vec` + `Tantivy`) over running heavyweight database daemons, and enforce **single-model residency** so multi-agent orchestration never duplicates multi-gigabyte weights in RAM/VRAM.

## 1. Embedded Knowledge & Agent Memory Architecture

| Layer | Technology | Commit / License | Role in Orchestra Memory Fabric |
|---|---|---|---|
| **Unified Embedded Store** | **`SQLite 3` (WAL + FTS5)** + **`asg017/sqlite-vec`** | `04d28bd217`, `Apache-2.0/MIT` | **P0:** Single-file ACID storage + BM25 + dense vector search on both Linux desktop (`rusqlite`) and Pixel 10 (`LocalMemoryDb`). Zero daemon RAM. |
| **High-Scale ANN (`>100k` vectors)** | **`unum-cloud/USearch`** | Verified `HEAD`, `Apache-2.0` | **P1:** SIMD-accelerated HNSW index when vector count exceeds brute-force `sqlite-vec` latency budget. |
| **Multi-GB Full-Text Archive** | **`quickwit-oss/tantivy`** | Verified `HEAD`, `MIT` | **P1:** Pure-Rust Lucene-class BM25 index for large repositories and offline web evidence archives. |
| **4-Tier Learning Memory** | **`Hindsight`** (`vectorize-io`) | `Apache-2.0` | **P1 Schema Adaptation:** Partition SQLite memory into 4 typed tables: `world_facts`, `agent_experiences` (tool failures/fixes), `verified_patterns`, and `mental_models` with provenance links. |
| **Bi-Temporal Knowledge Graph** | **`Graphiti`** (`getzep`) | `Apache-2.0` | **P1 Schema Adaptation:** Add `valid_at`, `invalid_at`, `source_sha256`, and `confidence` to Atlas graph edges in SQLite so outdated facts are superseded instead of deleted or duplicated. |
| **Analytical / Parquet Queries** | **`DuckDB`** (`MIT`) / **`Apache DataFusion`** (`Apache-2.0`) | Verified `HEAD` | **P2:** Zero-server OLAP over Observatory telemetry and scientific datasets. |
| **Avoid Locally (Unless Cluster)** | `Qdrant` (daemon), `CozoDB` (`MPL-2.0`), `LanceDB` (heavy Arrow tree in core) | — | Keep `rust-core` lean; only consider as optional external sidecars if corpus reaches tens of millions of records. |

## 2. Inference KV-Cache & Runtime Memory Hierarchy

| Technique | Technology | Hardware / Backend Compatibility | Orchestra Policy |
|---|---|---|---|
| **Single-Model Multi-Agent Residency** | `rust-core/src/basalt.rs` + `residency.rs` | All backends (`llama.cpp`, `Basalt`, `HyperFlare`) | **Mandatory:** 64 logical agents share 1 resident model + bounded concurrency (`Eco=1`..`Exp=16`). |
| **Hot/Cold MoE Expert Spilling** | `jesdga95/basalt` (`MIT`) | Blackwell RTX 5090 (24GB GDDR7 + 64GB DDR5) | Fits 30B–35B MoE in 24GB VRAM by keeping hot experts in GDDR7 and cold experts in DDR5. |
| **Multi-Tier KV-Cache (GPU→RAM→NVMe)** | `LMCache` (`Apache-2.0`) / `SGLang` RadixAttention | **Requires `vLLM` or `SGLang`** (incompatible with `Basalt`/`llama.cpp` KV pools) | Evaluate on RTX 5090 only if `vLLM`/`SGLang` is selected; do not assume combinability with `Basalt`. |
| **Sparse Attention + NVMe KV** | `MFlashKV` (`arXiv:2612.09588`) / `Mooncake` | Research / cluster-scale HBM+RDMA+NVMe | **Research Reference Only** (`P3`). |
| **Zero-Copy Serving & Allocators** | **`NVIDIA/hyperflare-inference`** (`eos/src/ioring.rs`), **`microsoft/mimalloc`** (`2ee7ccfd`, `MIT`) | Native Linux `io_uring` + Rust `#[global_allocator]` | Benchmark `mimalloc` against system allocator in `rust-core` via `Criterion` + `hotpath`. |
| **SSD Endurance & Memory Pressure** | SQLite `WAL` checkpoint throttling + `mmap` read-only weights + Android `ActivityManager.MemoryInfo` | All 3 hardware targets | Never write heavy KV swap files to consumer NVMe continuously; evict idle models cleanly before OOM. |
