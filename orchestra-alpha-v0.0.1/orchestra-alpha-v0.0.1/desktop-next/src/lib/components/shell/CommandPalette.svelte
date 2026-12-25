<script lang="ts">
  import { onDestroy } from 'svelte';
  import { Search, ArrowRight } from 'lucide-svelte';
  import { appStore } from '../../stores/app.svelte';
  import type { WorkspaceId } from '../../types/orchestra';

  let query = $state('');
  let activeIdx = $state(0);
  let inputEl = $state<HTMLInputElement | null>(null);
  let focusTimer: ReturnType<typeof setTimeout> | null = null;

  const actions: Array<{ label: string; group: string; run: () => void }> = [
    { label: 'Go to Home', group: 'Navigate', run: () => (appStore.workspace = 'home' as WorkspaceId) },
    { label: 'Go to Chat', group: 'Navigate', run: () => (appStore.workspace = 'chat' as WorkspaceId) },
    { label: 'Go to Agents', group: 'Navigate', run: () => (appStore.workspace = 'agents' as WorkspaceId) },
    { label: 'Go to Automation Studio', group: 'Navigate', run: () => (appStore.workspace = 'automation' as WorkspaceId) },
    { label: 'Go to Knowledge (Atlas Graph)', group: 'Navigate', run: () => (appStore.workspace = 'knowledge' as WorkspaceId) },
    { label: 'Go to Compute & AIE', group: 'Navigate', run: () => (appStore.workspace = 'compute' as WorkspaceId) },
    { label: 'Go to Observatory Charts', group: 'Navigate', run: () => (appStore.workspace = 'observatory' as WorkspaceId) },
    { label: 'Go to Developer Workspace', group: 'Navigate', run: () => (appStore.workspace = 'developer' as WorkspaceId) },
    { label: 'Go to Security (Shield)', group: 'Navigate', run: () => (appStore.workspace = 'security' as WorkspaceId) },
    { label: 'Go to Settings', group: 'Navigate', run: () => (appStore.workspace = 'settings' as WorkspaceId) },
    { label: 'New Conversation', group: 'Action', run: () => { appStore.createConversation(); appStore.workspace = 'chat'; } },
    { label: 'Toggle Dark / Light Theme', group: 'Action', run: () => appStore.toggleTheme() },
    { label: 'Toggle Context Inspector', group: 'Action', run: () => (appStore.inspectorOpen = !appStore.inspectorOpen) }
  ];

  const filtered = $derived(
    actions.filter((a) => a.label.toLowerCase().includes(query.trim().toLowerCase()))
  );

  $effect(() => {
    if (appStore.paletteOpen) {
      query = '';
      activeIdx = 0;
      if (focusTimer) clearTimeout(focusTimer);
      focusTimer = setTimeout(() => {
        focusTimer = null;
        inputEl?.focus();
      }, 10);
    } else if (focusTimer) {
      clearTimeout(focusTimer);
      focusTimer = null;
    }
  });

  onDestroy(() => {
    if (focusTimer) {
      clearTimeout(focusTimer);
      focusTimer = null;
    }
  });

  $effect(() => {
    void query;
    activeIdx = 0;
  });

  function exec(run: () => void) {
    run();
    appStore.paletteOpen = false;
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (filtered.length > 0) activeIdx = (activeIdx + 1) % filtered.length;
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (filtered.length > 0) activeIdx = (activeIdx - 1 + filtered.length) % filtered.length;
    } else if (e.key === 'Enter' && filtered.length > 0) {
      e.preventDefault();
      exec(filtered[Math.min(activeIdx, filtered.length - 1)].run);
    }
  }
</script>

{#if appStore.paletteOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="fixed inset-0 z-50 bg-black/55 flex items-start justify-center pt-[14vh] motion-backdrop"
    onclick={() => (appStore.paletteOpen = false)}
  >
    <div
      class="w-[520px] max-w-[92vw] rounded-xl border border-[var(--border)] bg-[var(--elevated)] shadow-2xl overflow-hidden motion-overlay"
      onclick={(e) => e.stopPropagation()}
      role="dialog"
      tabindex="-1"
      aria-modal="true"
      aria-label="Command palette"
    >
      <div class="flex items-center gap-2.5 px-4 h-12 border-b border-[var(--border)]">
        <Search class="w-4 h-4 text-[var(--text-muted)]" />
        <input
          bind:this={inputEl}
          bind:value={query}
          onkeydown={onKeydown}
          placeholder="Type a command or search workspaces..."
          class="flex-1 bg-transparent text-[14px] text-[var(--text)] placeholder:text-[var(--text-muted)] focus:outline-none"
        />
        <kbd class="mono text-[10.5px] px-1.5 py-0.5 rounded bg-[var(--surface)] border border-[var(--border)] text-[var(--text-muted)]">
          Esc
        </kbd>
      </div>
      <div class="max-h-[320px] overflow-y-auto p-1.5">
        {#each filtered as item, idx}
          <button
            type="button"
            onclick={() => exec(item.run)}
            onmouseenter={() => (activeIdx = idx)}
            class="w-full flex items-center justify-between px-3 h-9 rounded-lg text-[13px] text-[var(--text)] motion-control cursor-pointer {idx === activeIdx
              ? 'bg-[var(--accent-soft)] text-[var(--text)]'
              : 'hover:bg-[var(--hover)]'}"
          >
            <span>{item.label}</span>
            <span class="flex items-center gap-1.5 text-[11px] text-[var(--text-muted)]">
              {item.group}
              <ArrowRight class="w-3 h-3" />
            </span>
          </button>
        {:else}
          <div class="px-3 py-6 text-center text-[13px] text-[var(--text-muted)]">
            No matching commands.
          </div>
        {/each}
      </div>
    </div>
  </div>
{/if}
