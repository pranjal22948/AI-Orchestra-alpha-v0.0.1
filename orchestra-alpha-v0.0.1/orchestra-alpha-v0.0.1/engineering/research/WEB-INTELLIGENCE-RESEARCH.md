# AI Orchestra — Web Intelligence Engine & Technology Scout Architecture

## 1. Audited Web Intelligence Components

| Component | Commit | License | Role | Acquisition Decision |
|---|---|---|---|---|
| **`adbar/trafilatura`** | `202dca863d` | Apache-2.0 | Boilerplate-free Markdown + metadata + author/date/citation extraction | **P1 — Primary extraction sidecar** (replaces naive HTML stripping) |
| **`D4Vinci/Scrapling`** | `5ada7ab81b` | BSD-3-Clause | Adaptive self-healing DOM parser + fast HTTP/stealth fetch | **P1 — Optional adaptive scraper** for changing technical sites |
| **`docling-project/docling`** | Verified `HEAD` | MIT | Local PDF / DOCX / table / layout parser to structured Markdown/JSON | **P1 — Document intelligence sidecar** (fills Stage J gap) |
| **`urchade/GLiNER`** | Verified `HEAD` | Apache-2.0 | Zero-shot custom Named Entity Recognition (ONNX CPU/NPU friendly) | **P1 — Atlas KG entity extractor** (no LLM call required) |
| **`Knowledgator/GLinker`** | Verified `HEAD` | Apache-2.0 | Zero-shot entity linking & disambiguation over GLiNER | **P2 — Atlas deduplication** layer |
| **`getzep/graphiti`** | Verified `HEAD` | Apache-2.0 | Bi-temporal knowledge graph (`valid_at` / `invalid_at` edges) | **P1 — Algorithm adaptation** into Orchestra SQLite + `sqlite-vec` |
| **`HKUDS/LightRAG`** | Verified `HEAD` | MIT | Dual-level (local entity + global theme) lightweight KG retrieval | **P2 — Algorithm reference** for Atlas + Memory Fabric queries |
| **`RUC-NLPIR/WebThinker`** | Verified `HEAD` | MIT | Autonomous Think–Search–Draft loop for reasoning models | **P2 — Deep research orchestration pattern** |
| **`quickwit-oss/tantivy`** | Verified `HEAD` | MIT | Pure Rust BM25 full-text search index | **P1 — Offline archive & evidence search** |
| **`lightpanda-io/browser`** | `9853c74153` | **AGPL-3.0** | Lightweight Zig+V8 headless CDP browser (no Chromium bloat) | **P2 — External isolated subprocess ONLY** (AGPL-3.0 blocks linking/vendoring) |
| **`searxng/searxng`** | Verified `HEAD` | **AGPL-3.0** | Self-hosted zero-API-key metasearch engine | **P2 — External local HTTP service ONLY** (AGPL-3.0 blocks embedding) |
| **`DIYgod/RSSHub`** | Verified `HEAD` | MIT | Structured RSS feed adapter for releases, blogs & advisories | **P2 — Feed source for Technology Scout** |
| **`dgtlmoon/changedetection.io`** | Verified `HEAD` | Apache-2.0 | URL diffing & change alerts | **P2 — Design reference** (implement lightweight Rust watcher in Scout) |
| **`context-dot-dev/blood-browser`** | Verified `HEAD` | Check repo | 26 MB browser in experimental Blood language | **P3 — Watchlist** (too immature vs Lightpanda/Playwright) |

## 2. Claim Verification, Contradiction Detection & Evidence Provenance
- Treat **all retrieved web content as untrusted data** (prompt-injection delimited, Unicode-tag stripped via `mcp.rs`/`shield.rs`, size-bounded, never executed).
- Store every retrieved source with: `canonical_url`, `fetched_at`, `content_sha256`, `extracted_text_hash`, `http_status`, and `citation_spans`.
- Adopt **FEVER / AVeriTeC** style 3-state claim verification (`SUPPORTED`, `REFUTED`, `INSUFFICIENT_EVIDENCE`) with explicit contradiction flags when two bi-temporal `Graphiti` edges conflict.
- Support **Strict Offline mode**: when offline, Web Intelligence transparently degrades to local `Tantivy` + `sqlite-vec` + archived evidence snapshots without attempting any network socket.

---

## 3. Architecture & Implementation Plan — Orchestra Technology Scout (Future Feature)

> **Authorization Guard:** Designed as an **on-demand, user-triggered** intelligence module. Do **NOT** activate unrestricted background crawling or persistent daemon schedules without explicit owner approval.

### Pipeline Architecture
```
[User-Selected Topics & Watchlists]
        │
        ▼
┌──────────────────────────────────────────────────────────┐
│ 1. Structured Collectors (Official APIs / Feeds First)   │
│  - GitHub Releases / Atom feeds / `git ls-remote`        │
│  - Hugging Face Hub JSON API (models/quantizations)      │
│  - arXiv Atom API (cs.AI, cs.LG, cs.CL, cs.CR, cs.SE)    │
│  - OSV.dev & RustSec Advisory JSON feeds                 │
│  - Optional local RSSHub / SearXNG HTTP endpoints        │
└──────────────────────────────────────────────────────────┘
        │  (Rate-limited, robots-compliant, <= 1 MiB/doc)
        ▼
┌──────────────────────────────────────────────────────────┐
│ 2. Sanitization, Extraction & Change Detection           │
│  - Strip prompt-injection & invisible Unicode tags       │
│  - Trafilatura / Docling clean text + SHA-256 snapshot   │
│  - License-change detector (SPDX diff on LICENSE files)  │
│  - Dependency/CVE matcher against Cargo.lock & Gradle    │
└──────────────────────────────────────────────────────────┘
        │
        ▼
┌──────────────────────────────────────────────────────────┐
│ 3. Semantic Dedup, Entity Extraction & Ranking           │
│  - `sqlite-vec` cosine dedup + `GLiNER` entity tagging   │
│  - Bi-temporal `Graphiti`-style SQLite KG update         │
│  - 14-dimension Orchestra relevance scoring              │
└──────────────────────────────────────────────────────────┘
        │
        ▼
┌──────────────────────────────────────────────────────────┐
│ 4. Evidence-Backed Briefs & Atlas Integration            │
│  - Markdown digest with exact SHAs, licenses & links     │
│  - Zero auto-installation or auto-activation of tools    │
└──────────────────────────────────────────────────────────┘
```

### Bounded Implementation Phases (Post-Stabilisation)
1. **Scout-1 (Pure Rust):** Official GitHub/arXiv/OSV/RustSec JSON/Atom collector + SHA-256 change & license-diff detector in `rust-core`, writing to SQLite.
2. **Scout-2 (Semantic & KG):** Wire `sqlite-vec` deduplication + `GLiNER` entity extraction + bi-temporal Atlas graph edges.
3. **Scout-3 (Optional Web Sidecar):** Add opt-in `Trafilatura` + `Docling` extraction and external `SearXNG` / `Lightpanda` CDP adapters strictly behind Shield egress allowlists.
