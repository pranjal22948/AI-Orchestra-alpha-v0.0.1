# AI Orchestra 2.0 — Development Guardrails

## Workflow & Git Policy
- Run builds, lints, and tests **locally**; do not trigger GitHub Actions CI for routine changes.
- Push verified work with normal non-force pushes to `orchestra-2.0-dev` only; never merge into `main` or publish releases without explicit approval.
- Keep `desktop` zero-extra-dependency unless explicitly approved; do not download large models/packages or install system-wide packages without approval.

## Host Safety (CachyOS / Btrfs / RAM)
- Treat `/mnt/btrfs-top/AI-Orchestra-Dev/workspace/AI-Orchestra` as read-only forensic evidence. Never repair, scrub, balance, or reset Btrfs counters (`corruption_errs` baseline: `1817`).
- Maintain at least `4 GiB` available RAM and avoid disk-backed swap (`/swapfile` must stay `0B`). Never load `qwen3.5:latest` (`6.14 GiB`) unattended on this `15 GiB` host.
- Never touch, restart, or capture the active Hyprland/Caelestia session.

## Verified `egui` 0.31 & Functional QA Invariants
- Screenshot SHA-256 diffs prove visual change, **not** functional correctness. Always assert persisted backend outputs (`chat-history.jsonl`, top-level structured JSON fields, restart survival).
- Parse top-level JSON `"status"` at object depth 1 (never indentation-dependent matching or first-match regex, which lets `plan.admission.status` shadow top-level `"completed"`).
- Avoid `ui.horizontal` inside `Layout::right_to_left` (it reverses draw order) — wrap left-to-right explicitly.
- Use `ui.columns(N, ...)` with wrapped labels for equal-width multi-card grids (avoid `egui::Grid` overflowing right at `1366×768`).
- Paint status dots with `painter().circle_filled(...)` and use ASCII `->` / `x` in compact buttons to avoid missing-glyph `□` boxes.
- Set `visuals.widgets.noninteractive.fg_stroke` and explicit `.color(p.on_surface)` on `.strong()` labels in dark mode.
