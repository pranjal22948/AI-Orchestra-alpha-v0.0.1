<script lang="ts">
  import { onMount } from 'svelte';
  import { Bot, Cpu, ShieldCheck, ShieldAlert } from 'lucide-svelte';
  import { getAuditLog, listModels, type DiscoveredModel } from '../lib/services/backend';
  import { appStore } from '../lib/stores/app.svelte';

  let models = $state<DiscoveredModel[]>([]);
  let auditCount = $state(0);

  onMount(() => {
    listModels().then((m) => (models = m)).catch(() => {});
    getAuditLog().then((a) => (auditCount = a.length)).catch(() => {});
  });
</script>

<div class="flex-1 overflow-y-auto p-6">
  <div class="max-w-[1100px] mx-auto space-y-5">
    <div>
      <h1 class="text-[22px] font-semibold">Agents & Nexus</h1>
      <p class="text-[13.5px] text-[var(--text-secondary)]">
        Observable specialist supervision (First Ideology: single shared model, max 2 concurrent bounded slots).
      </p>
    </div>

    <div class="grid grid-cols-1 md:grid-cols-3 gap-3">
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-1">
        <div class="flex items-center gap-2 text-[12px] text-[var(--text-muted)]">
          <Cpu class="w-4 h-4 text-[var(--accent)]" />
          Shared Local Models
        </div>
        <div class="text-[18px] font-semibold mono text-[var(--text)]">
          {models.length > 0 ? models[0].name : 'none detected'}
        </div>
        <div class="text-[11.5px] text-[var(--text-secondary)]">{models.length} discovered via loopback Ollama</div>
      </div>
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-1">
        <div class="flex items-center gap-2 text-[12px] text-[var(--text-muted)]">
          <ShieldCheck class="w-4 h-4 text-[var(--success)]" />
          Shield Audit Trail
        </div>
        <div class="text-[18px] font-semibold mono text-[var(--text)]">{auditCount} events</div>
        <div class="text-[11.5px] text-[var(--text-secondary)]">SHA-256 chained authorization log</div>
      </div>
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-1">
        <div class="flex items-center gap-2 text-[12px] text-[var(--text-muted)]">
          <Bot class="w-4 h-4 text-[var(--warning)]" />
          Active Sessions
        </div>
        <div class="text-[18px] font-semibold mono text-[var(--text)]">{appStore.busy ? 1 : 0} / 2</div>
        <div class="text-[11.5px] text-[var(--text-secondary)]">Profile: {appStore.profile}</div>
      </div>
    </div>

    <div class="p-8 rounded-xl border border-[var(--border)] bg-[var(--surface)] text-center space-y-2.5">
      <div class="w-10 h-10 rounded-xl mx-auto flex items-center justify-center bg-[var(--accent-soft)] text-[var(--accent)]">
        <Bot class="w-5 h-5" />
      </div>
      <div class="text-[15px] font-medium">No multi-agent workflows running</div>
      <p class="text-[13px] text-[var(--text-secondary)] max-w-[480px] mx-auto">
        Agents are not models (First Ideology). No invented agent thoughts or synthetic progress bars are displayed. External OpenCode / OpenClaw adapters remain disabled until explicitly authorized.
      </p>
      <div class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] text-[12px] text-[var(--text-muted)]">
        <ShieldAlert class="w-3.5 h-3.5 text-[var(--warning)]" />
        Use Chat (Streaming) or Automation Studio for supervised local execution
      </div>
    </div>
  </div>
</div>
