# Browser Automation Comparison — InfiniBot OS vs AI Orchestra

- **Primary Sources Inspected:** `infinibot-os/src/browser/launch/safe-launch.ts` (lines 1–180), `src/browser/launch/chrome-args.ts`, `src/browser/profiles/{storage-state.ts,snapshot.ts}`, `src/browser/pw-role-snapshot.ts`, `src/browser/extension-governance.ts` (`Apache-2.0`).

## 1. Comparative Matrix

| Capability | InfiniBot OS (`src/browser/`) | AI Orchestra V18.2 (Web Intelligence + Obscura) | Verdict |
| :--- | :--- | :--- | :--- |
| **Lightweight Retrieval First** | Heavy Playwright/CDP-first architecture | HTTP + Defuddle extraction first; browser rendering only when JS is required | **KEEP_ORCHESTRA** — dramatically lower RAM & latency |
| **Safe Chrome CDP Launch** | `safe-launch.ts`: dynamic `:0` free port, atomic `userDataDir`, bounded `/json/version` timeout (10s), `SIGCHLD` crash callback, `SIGKILL` orphan cleanup | Basic subprocess launch | **PORT_TO_RUST** — clean, defensive CDP supervisor pattern |
| **Profile & Session Isolation** | Per-profile `userDataDir` + `storage-state.ts` + `session-cookies.ts` | Isolated state dir | **ADAPT** — explicit per-task isolated profile dir with automatic teardown |
| **DOM / Role Snapshot** | `pw-role-snapshot.ts` (accessibility-tree compact DOM snapshot for token efficiency) | Defuddle + HTML-to-Markdown | **ADAPT** — accessibility-role snapshot reduces DOM tokens by 5–10x on interactive web apps |
| **Prompt Injection & SSRF Guard** | `extension-governance.ts` + nav policy | Orchestra Shield + SSRF private-IP block + `STRICT_OFFLINE` + Cedar approval gates | **KEEP_ORCHESTRA** — stricter security posture |

## 2. Recommendation

Do **not** import Playwright or InfiniBot's full 35-file `src/browser/` subsystem. Port only the defensive CDP launch supervisor (`safe-launch.ts`, ~180 LOC) and compact accessibility-role DOM extraction concept into Orchestra's existing optional browser backend, strictly gated by `STRICT_OFFLINE`, SSRF protection, and the 4 GiB host RAM floor.
