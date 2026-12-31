# AI Orchestra Omega Infinity — Master Defect Register (V13.3)

| ID | Severity | Defect Summary | Root Cause | Resolution & Regression Evidence | Status |
|---|---|---|---|---|---|
| `V13-DEF-01` | Critical | AppImage GUI showed `Could not connect to 127.0.0.1: Connection refused` | Built `ai-orchestra-tauri` without `--features tauri/custom-protocol` | Rebuilt with `tauri/custom-protocol`; visually verified live Svelte 5 UI | **FIXED** |
| `V13-DEF-02` | Critical | Ordinary Chat bypassed Governor/Nexus/Web/Memory/Verifier & truncated at 256 tok | `submit_chat` called raw `ollama-stream --num-predict 256` | Routed `submit_chat` -> `omega chat-turn` (`omega_chat.rs`); `100/100` PASS | **FIXED** |
| `V13-DEF-03` | High | Greetings took `6.79 s` & intermittently failed resource guard | Cold LLM admission applied to trivial greetings | Zero-LLM reflex admission (`56.1 ms`, always admitted) | **FIXED** |
| `V13-DEF-04` | High | RTX 5090 laptop queries returned hallucinated RTX 3060 laptops | No live web search or entity verifier in Chat | Multi-provider HTTPS search + India RSS + entity verifier (`0` RTX 3060s) | **FIXED** |
| `V13-DEF-05` | Medium | Creative `"Write a haiku..."` matched file `write ` trigger | Trigger precedence order in `tool_compiler.rs` | Checked creative prefixes before file trigger; verified `no_tool_needed: true` | **FIXED** |
| `V13-DEF-06` | Medium | Decimal `%` math (`18.5% of 4280?`) fell back to LLM | Trailing `?` and decimal `%` not parsed deterministically | Added deterministic `X% of Y` parser in `omega_chat.rs` (`59 ms` exact) | **FIXED** |
| `V13-DEF-07` | Low | Local `gradle` CLI absent from PATH for fresh Android APK rebuild | Host environment lacks standalone `gradle` binary | Prior verified `68/68` APK preserved; `dev.aiorchestra.mobile v2.0.0-omega.9` verified on Pixel 10 | **OPEN (ENV)** |
