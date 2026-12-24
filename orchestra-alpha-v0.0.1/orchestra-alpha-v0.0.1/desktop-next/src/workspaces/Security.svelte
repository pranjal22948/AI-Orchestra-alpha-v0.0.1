<script lang="ts">
  import { OctagonX, ShieldCheck, Lock } from 'lucide-svelte';
  import { emergencyStop } from '../lib/services/backend';
  import { appStore } from '../lib/stores/app.svelte';

  async function triggerStop() {
    await emergencyStop();
    appStore.busy = false;
    appStore.statusText = 'Emergency Stop';
  }
</script>

<div class="flex-1 overflow-y-auto p-6">
  <div class="max-w-[1100px] mx-auto space-y-5">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div>
        <h1 class="text-[20px] font-semibold">Security & Trust Center</h1>
        <p class="text-[13px] text-[var(--text-secondary)]">
          Shield authorization, SHA-256 audit chain, and Sentinel permission boundaries.
        </p>
      </div>
      <button
        type="button"
        onclick={triggerStop}
        class="h-9 px-3.5 rounded-lg border border-[var(--error)] text-[var(--error)] hover:bg-[var(--elevated)] flex items-center gap-1.5 text-[13px] font-medium cursor-pointer"
      >
        <OctagonX class="w-4 h-4" />
        Emergency Stop
      </button>
    </div>

    <div class="p-4 rounded-xl border border-[var(--warning)]/50 bg-[var(--surface)] flex items-start gap-3">
      <Lock class="w-4 h-4 text-[var(--warning)] shrink-0 mt-0.5" />
      <p class="text-[13px] text-[var(--text-secondary)]">
        Shield is a process authorization mechanism, not a complete operating-system sandbox.
        Strict OS Sandbox Mode remains <strong class="text-[var(--text)]">disabled</strong> until full execution-path isolation is verified.
        No raw secrets or credentials are exposed to frontend state or models.
      </p>
    </div>

    <div class="grid grid-cols-1 md:grid-cols-3 gap-3">
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="flex items-center gap-2 text-[13px] font-medium mb-1">
          <ShieldCheck class="w-4 h-4 text-[var(--success)]" />
          Default-Deny Policy
        </div>
        <div class="text-[12px] text-[var(--text-secondary)]">
          Ordered allow / ask / deny rules enforced in Rust backend.
        </div>
      </div>
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[13px] font-medium mb-1">IPC Surface</div>
        <div class="text-[12px] text-[var(--text-secondary)]">
          Narrow typed commands only; no generic <span class="mono">execute_shell</span> bridge.
        </div>
      </div>
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[13px] font-medium mb-1">Vault Status</div>
        <div class="text-[12px] text-[var(--text-secondary)]">
          Disabled until approved credential-store integration.
        </div>
      </div>
    </div>
  </div>
</div>
