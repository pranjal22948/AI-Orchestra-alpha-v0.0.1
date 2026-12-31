# AI Orchestra Omega Infinity — Performance Report (V13.3)

| Metric | Before (V13.0) | After (V13.3) | Notes |
|---|---:|---:|---|
| Greeting Latency (`"Hi"`) | `6,790 ms` | **`56.1 ms`** avg (`10/10`) | **`121×` faster** via zero-LLM reflex admission |
| Deterministic Math (`25 * 37`) | LLM hallucination risk | **`57.5 ms`** avg (`15/15`) | `0` LLM tokens, `100%` exact |
| Live India RTX 5090 Web Search | `0` sources / RTX 3060 hallucination | **`2,110.6 ms`** avg (`5/5`) | Multi-provider HTTPS + verified `₹4,99,990` ProArt P16 citation |
| Persistent Memory CRUD (`wiki.db`) | Not wired to Chat | **`63.3 ms`** avg (`9/9`) | Store, Recall, Update, Delete, JSON Canvas across restarts |
| AppImage FUSE Cold / Warm | `59.0 / 57.1 ms` | **`56.1 / 56.6 ms`** | `15.80 MiB` Type 2 zstd AppImage (`49.9 MiB` uncompressed) |
| Desktop Idle RSS (6 processes) | `417.7 MiB` | **`413.4–417.0 MiB`** | `MALLOC_ARENA_MAX=2` + `WEBKIT_DISABLE_COMPOSITING_MODE=1`; WebKitGTK baseline floor |
| Obscura v0.3.0 vs HTTP | N/A | HTTP `141–905 ms` vs Obscura `2.6–3.3 s` (`30.6–66.4 MiB` RSS) | HTTP+Defuddle runs first; Obscura loads only for JS-shell SPAs |
