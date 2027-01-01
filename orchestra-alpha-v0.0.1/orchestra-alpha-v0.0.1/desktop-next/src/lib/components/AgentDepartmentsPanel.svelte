<script lang="ts">
  import {
    BookOpen,
    Briefcase,
    CheckCircle2,
    Code2,
    Palette,
    Search,
    ShieldCheck,
    Sparkles
  } from 'lucide-svelte';

  interface Department {
    id: string;
    name: string;
    leadRole: string;
    harnessBinding: string;
    verificationGate: string;
    icon: typeof Code2;
  }

  const DEPARTMENTS: Department[] = [
    { id: 'engineering', name: 'Engineering', leadRole: 'Systems & Rust Architect', harnessBinding: 'Council + Ultimate Harness + Forge', verificationGate: 'Cargo test & overflow-checks' },
    { id: 'research', name: 'Research', leadRole: 'Web & Evidence Analyst', harnessBinding: 'Web Intelligence + Defuddle + Wiki', verificationGate: 'HTTPS source grounding' },
    { id: 'product', name: 'Product', leadRole: 'Scope & Roadmap Planner', harnessBinding: 'Mission Engine + Chronicle', verificationGate: 'Acceptance registry' },
    { id: 'design', name: 'Design', leadRole: 'Motion & Visual Director', harnessBinding: 'Appearance Studio + Brand System', verificationGate: 'Visual contact-sheet audit' },
    { id: 'security', name: 'Security', leadRole: 'Cedar & Shield Auditor', harnessBinding: 'Shield + Cedar Policy + YARA-X', verificationGate: 'Default-deny & audit chain' },
    { id: 'qa', name: 'Quality Assurance', leadRole: 'Independent Verifier', harnessBinding: 'Vitest + JVM + 100-Prompt Suite', verificationGate: 'Zero-fabrication test pass' },
    { id: 'productivity', name: 'Personal Productivity', leadRole: 'Daily Assistant & JARVIS', harnessBinding: 'JARVIS Voice Core + Automation', verificationGate: 'Local-first privacy guard' },
    { id: 'knowledge', name: 'Knowledge Management', leadRole: 'Memory & Graph Curator', harnessBinding: 'SQLite FTS5 + sqlite-vec + MCP', verificationGate: 'Provenance & contradiction check' }
  ].map((d, i) => ({
    ...d,
    icon: [Code2, Search, Briefcase, Palette, ShieldCheck, CheckCircle2, Sparkles, BookOpen][i]
  }));

  let activeDept = $state<string>('engineering');
  const current = $derived(DEPARTMENTS.find((d) => d.id === activeDept) ?? DEPARTMENTS[0]);
</script>

<section
  class="p-4 rounded-2xl border border-[var(--border)] bg-[var(--surface)]/85 glass-surface space-y-3"
  data-testid="agent-departments-panel"
>
  <div class="flex flex-wrap items-center justify-between gap-2">
    <div>
      <h2 class="text-[14px] font-semibold text-[var(--text)]">Specialist Agent Departments (8 Teams)</h2>
      <p class="text-[12px] text-[var(--text-secondary)]">
        Optional specialist organization layered over Orchestra's existing Council, Collective Intelligence, and Ultimate Harness.
      </p>
    </div>
    <span class="text-[11px] px-2 py-0.5 rounded-full bg-[var(--accent-soft)] text-[var(--accent)] font-medium">
      Shared Local Memory · Cedar-Scoped
    </span>
  </div>

  <div class="grid grid-cols-2 sm:grid-cols-4 gap-2">
    {#each DEPARTMENTS as dept (dept.id)}
      <button
        type="button"
        data-testid={`dept-${dept.id}`}
        onclick={() => (activeDept = dept.id)}
        class="p-2.5 rounded-xl border text-left transition cursor-pointer {activeDept === dept.id
          ? 'border-[var(--accent)] bg-[var(--accent-soft)]'
          : 'border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)]'}"
      >
        <div class="flex items-center gap-1.5 text-[12.5px] font-medium text-[var(--text)]">
          <dept.icon class="w-3.5 h-3.5 text-[var(--accent)] shrink-0" />
          <span class="truncate">{dept.name}</span>
        </div>
        <div class="text-[11px] text-[var(--text-muted)] truncate mt-0.5">{dept.leadRole}</div>
      </button>
    {/each}
  </div>

  <div class="p-3 rounded-xl border border-[var(--border)] bg-[var(--elevated)] grid grid-cols-1 sm:grid-cols-3 gap-3 text-[12px]">
    <div>
      <div class="text-[10.5px] uppercase text-[var(--text-muted)]">Department Lead</div>
      <div class="font-medium text-[var(--text)]">{current.leadRole}</div>
    </div>
    <div>
      <div class="text-[10.5px] uppercase text-[var(--text-muted)]">Existing Orchestra Binding</div>
      <div class="font-medium text-[var(--accent)]">{current.harnessBinding}</div>
    </div>
    <div>
      <div class="text-[10.5px] uppercase text-[var(--text-muted)]">Verification Gate</div>
      <div class="font-medium text-[var(--success)]">{current.verificationGate}</div>
    </div>
  </div>
</section>
