# AI Orchestra Omega Infinity — V15 Before/After Performance Report

## 1. Real `orchestra-core` Production Workload Profiling (Intel i5-1235U, Release Binary `44.72 MiB`)

| Workload | Median Latency | p95 Latency | Peak RSS | Status |
|---|---:|---:|---:|---|
| `cli_version_startup` | `2.08 ms` | `2.5 ms` | `7.43 MiB` | `rc=0` |
| `governor_admission_get` | `2.17 ms` | `2.41 ms` | `8.18 MiB` | `rc=0` |
| `chat_greeting_zero_llm` | `2.22 ms` | `2.44 ms` | `8.98 MiB` | `rc=0` |
| `chat_math_deterministic` | `2.26 ms` | `2.41 ms` | `8.88 MiB` | `rc=0` |
| `wiki_canvas_read` | `2.96 ms` | `3.26 ms` | `10.66 MiB` | `rc=0` |

## 2. Artifact & Memory Comparison (V14 vs V15)

| Metric | V14 (`f561804`) | V15 | Delta |
|---|---:|---:|---|
| Android Release APK Size | `22.0 MiB` | **`14.02 MiB`** | **`-31.8%` (`-7 MiB`)** |
| Android 16 KiB ELF Compliance | `4/9 (44.4%)` | **`8/8 (100.0%)`** | **`+55.6 pp` (Full Android 15+/17 compliance)** |
| Linux Type 2 AppImage Size | `15.80 MiB` | **`15.79 MiB`** | Preserved compact zstd squashfs |
| Live AppImage GUI Idle RSS (6 procs) | `413.3 MiB` | **`416.3 MiB`** | Stable (`MALLOC_ARENA_MAX=2`, WebKitGTK floor) |
| Leftover Processes on Exit | `0` | **`0`** | Clean teardown |
| `qwen2.5-coder:1.5b` Harness Median Latency | `5,417.5 ms` (raw) | **`994.0 ms`** (V15) | **`5.45×` faster** |
| `qwen2.5-coder:3b` Harness Median Latency | `10,311.6 ms` (raw) | **`2,487.7 ms`** (V15) | **`4.15×` faster** |
