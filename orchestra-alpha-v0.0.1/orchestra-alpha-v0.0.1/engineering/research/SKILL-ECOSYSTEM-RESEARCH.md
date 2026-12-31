# AI Orchestra — Skill & Plugin Ecosystem Research

> **Catalog Harvested:** **`1,786` unique skills and agent configurations** stored in [SKILL-REGISTRY.json](file:///home/rd/.gemini/antigravity/scratch/orchestra-work/orchestra-alpha-v0.0.1/orchestra-alpha-v0.0.1/engineering/research/SKILL-REGISTRY.json) (from `VoltAgent/awesome-agent-skills`: `1,460`, `hesreallyhim/awesome-claude-code`: `228`, `ComposioHQ/awesome-claude-skills`: `56`, `travisvn/awesome-claude-skills`: `32`, `anthropics/skills`: `5`, `affaan-m/everything-claude-code`: `5`).

## 1. Key Skill Ecosystems & Specifications Audited
- **`anthropics/skills` (`SKILL.md` standard):** Clean YAML frontmatter (`name`, `description`) + progressive-disclosure instructions + optional scripts/references. Directly compatible with Orchestra's `.agents/skills/` architecture.
- **`affaan-m/everything-claude-code` (`ECC`, MIT):** Rich collection of software-engineering, testing, and hook patterns — **cherry-pick individual reviewed skills only; never bulk-activate**.
- **`VoltAgent/awesome-agent-skills` (`1,460+` entries):** Broadest cross-domain directory covering software engineering, research, math/science, security, Android, DevOps, data analysis, and creative workflows.
- **Defensive Claude Red Methodologies:** Adopt only structured defensive review checklists (threat modeling, secure code review, dependency auditing); reject any offensive exploitation scripts.

## 2. Mandatory Skill Security & Lifecycle Pipeline (Skill Shield)
> **Hard Rule:** Third-party `SKILL.md` files and bundled scripts are **untrusted data**. Orchestra must **NEVER** auto-install or auto-activate external skill directories.

1. **Pre-Import Audit (`NVIDIA/SkillSpector` + `VirusTotal/yara-x`):**
   - Strip invisible Unicode tag characters (`U+E0000..=U+E007F`).
   - Run `YARA-X` rules detecting prompt-injection overrides ("ignore previous instructions", hidden system-prompt exfiltration), covert curl/wget/nc exfiltration, and credential path reads (`~/.ssh`, `.env`, Keystore).
   - Run `OSV-Scanner` / `RustSec` on any bundled script dependencies.
2. **Explicit Permission Declaration:** Every skill must declare required tools, filesystem scope, and network egress before user approval; a skill can **never** escalate beyond the user's Shield policy.
3. **Dynamic Context Budgeting:** Keep only concise skill metadata (~30 tokens/skill) in the index; load full `SKILL.md` instructions strictly on task match and release them when the task ends.
4. **Evolution via `Harness²` & `GEPA`:** Track skill pass-rate, token cost, and failure traces in SQLite; evolve skill instructions offline against verified benchmarks while keeping security boundaries immutable.
