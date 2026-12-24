<script lang="ts">
  import { Code2, GitBranch, Terminal } from 'lucide-svelte';

  const files = ['rust-core/src/governor.rs', 'rust-core/src/ollama.rs', 'desktop-next/src/App.svelte'];
  let activeFile = $state(files[0]);
</script>

<div class="flex flex-1 min-h-0 overflow-hidden">
  <aside class="w-[240px] shrink-0 border-r border-[var(--border)] bg-[var(--sidebar)] p-3 space-y-2">
    <div class="text-[12px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
      Workspace Files
    </div>
    {#each files as f}
      <button
        type="button"
        onclick={() => (activeFile = f)}
        class="w-full text-left px-2.5 h-8 rounded-lg text-[12px] mono truncate transition-colors cursor-pointer {activeFile === f
          ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
          : 'text-[var(--text-secondary)] hover:bg-[var(--hover)]'}"
      >
        {f}
      </button>
    {/each}
  </aside>

  <div class="flex-1 min-w-0 flex flex-col p-5 gap-4 overflow-y-auto">
    <div class="flex items-center justify-between">
      <div class="flex items-center gap-2">
        <Code2 class="w-4 h-4 text-[var(--accent)]" />
        <span class="mono text-[13px] font-medium">{activeFile}</span>
      </div>
      <div class="flex items-center gap-2 text-[12px] text-[var(--text-muted)]">
        <GitBranch class="w-3.5 h-3.5" />
        orchestra-2.0-dev
      </div>
    </div>

    <div class="flex-1 min-h-[260px] p-4 rounded-xl border border-[var(--border)] bg-[var(--code-bg)] mono text-[12.5px] text-[var(--text-secondary)]">
      Monaco Editor lazy-loads here when approved/bundled. Arbitrary filesystem editing and unrestricted shell execution remain disabled without Shield authorization.
    </div>

    <div class="p-3 rounded-xl border border-[var(--border)] bg-[var(--surface)] flex items-center gap-2 text-[12.5px] text-[var(--text-secondary)]">
      <Terminal class="w-4 h-4 text-[var(--warning)]" />
      PTY terminal (`xterm.js`) is intentionally detached until connected to an approved native PTY backend.
    </div>
  </div>
</div>
