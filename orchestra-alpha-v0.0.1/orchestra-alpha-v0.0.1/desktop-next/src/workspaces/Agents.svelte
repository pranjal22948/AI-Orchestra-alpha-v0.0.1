<script lang="ts">
  import { Bot, ShieldAlert } from 'lucide-svelte';
</script>

<div class="flex-1 overflow-y-auto p-6">
  <div class="max-w-[1100px] mx-auto space-y-5">
    <div>
      <h1 class="text-[20px] font-semibold">Agents</h1>
      <p class="text-[13px] text-[var(--text-secondary)]">
        Mission control for supervised specialist sessions (max 2 concurrent).
      </p>
    </div>

    <div class="p-8 rounded-xl border border-[var(--border)] bg-[var(--surface)] text-center space-y-2.5">
      <div class="w-10 h-10 rounded-xl mx-auto flex items-center justify-center bg-[var(--accent-soft)] text-[var(--accent)]">
        <Bot class="w-5 h-5" />
      </div>
      <div class="text-[15px] font-medium">No active agent sessions</div>
      <p class="text-[13px] text-[var(--text-secondary)] max-w-[440px] mx-auto">
        Agents are not models (First Ideology). No invented agent thoughts or synthetic progress indicators are displayed.
      </p>
      <div class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] text-[12px] text-[var(--text-muted)]">
        <ShieldAlert class="w-3.5 h-3.5 text-[var(--warning)]" />
        Requires Tauri backend session bridge for live execution
      </div>
    </div>
  </div>
</div>
