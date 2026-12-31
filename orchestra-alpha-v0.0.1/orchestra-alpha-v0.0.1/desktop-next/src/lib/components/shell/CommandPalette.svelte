<script lang="ts">
  import { onDestroy, tick } from 'svelte';
  import { Search, ArrowRight } from 'lucide-svelte';
  import { appStore } from '../../stores/app.svelte';
  import type { WorkspaceId } from '../../types/orchestra';
  import {
    evaluateSlashCommand,
    filterSlashCommands,
    isSlashCommandInput,
    parseSlashCommand
  } from '../../utils/slash-commands';

  let query = $state('');
  let activeIdx = $state(0);
  let inputEl = $state<HTMLInputElement | null>(null);
  let focusTimer: ReturnType<typeof setTimeout> | null = null;
  let rafFocusId = 0;

  const actions: Array<{ id: string; label: string; group: string; run: () => void }> = [
    { id: 'nav-home', label: 'Go to Home', group: 'Navigate', run: () => (appStore.workspace = 'home' as WorkspaceId) },
    { id: 'nav-chat', label: 'Go to Chat', group: 'Navigate', run: () => (appStore.workspace = 'chat' as WorkspaceId) },
    { id: 'nav-agents', label: 'Go to Agents', group: 'Navigate', run: () => (appStore.workspace = 'agents' as WorkspaceId) },
    { id: 'nav-automation', label: 'Go to Automation Studio', group: 'Navigate', run: () => (appStore.workspace = 'automation' as WorkspaceId) },
    { id: 'nav-knowledge', label: 'Go to Knowledge (Atlas Graph)', group: 'Navigate', run: () => (appStore.workspace = 'knowledge' as WorkspaceId) },
    { id: 'nav-compute', label: 'Go to Compute & AIE', group: 'Navigate', run: () => (appStore.workspace = 'compute' as WorkspaceId) },
    { id: 'nav-observatory', label: 'Go to Observatory Charts', group: 'Navigate', run: () => (appStore.workspace = 'observatory' as WorkspaceId) },
    { id: 'nav-developer', label: 'Go to Developer Workspace (Forge)', group: 'Navigate', run: () => (appStore.workspace = 'developer' as WorkspaceId) },
    { id: 'nav-security', label: 'Go to Security (Shield)', group: 'Navigate', run: () => (appStore.workspace = 'security' as WorkspaceId) },
    { id: 'nav-settings', label: 'Go to Settings', group: 'Navigate', run: () => (appStore.workspace = 'settings' as WorkspaceId) },
    { id: 'act-new-chat', label: 'New Conversation', group: 'Action', run: () => { appStore.createConversation(); appStore.workspace = 'chat'; } },
    { id: 'act-toggle-theme', label: 'Toggle Dark / Light Theme', group: 'Action', run: () => appStore.toggleTheme() },
    { id: 'act-toggle-inspector', label: 'Toggle Context Inspector', group: 'Action', run: () => (appStore.inspectorOpen = !appStore.inspectorOpen) },
    { id: 'act-toggle-activity', label: 'Toggle Activity Panel', group: 'Action', run: () => (appStore.bottomPanelOpen = !appStore.bottomPanelOpen) }
  ];

  const slashMode = $derived(isSlashCommandInput(query));

  const parsedSlash = $derived(slashMode ? parseSlashCommand(query) : null);

  const slashEval = $derived(
    parsedSlash?.ok
      ? evaluateSlashCommand(parsedSlash, { online: false, isDesktop: false, approvalGranted: false })
      : null
  );

  const filtered = $derived(
    slashMode
      ? filterSlashCommands(query).map((cmd) => ({
          id: `slash-${cmd.name}`,
          label: `${cmd.command} ${cmd.argPlaceholder}`.trim(),
          group: cmd.scopes.includes('confirmation_required')
            ? 'approval required'
            : cmd.scopes.join(', '),
          run: () => {
            query = `${cmd.command} `;
            appStore.paletteOpen = true;
            void tick().then(() => inputEl?.focus());
          }
        }))
      : actions.filter((a) => {
          const q = query.trim().toLowerCase();
          if (!q) return true;
          return a.label.toLowerCase().includes(q) || a.group.toLowerCase().includes(q);
        })
  );

  function clearFocusTimers() {
    if (focusTimer) {
      clearTimeout(focusTimer);
      focusTimer = null;
    }
    if (rafFocusId) {
      cancelAnimationFrame(rafFocusId);
      rafFocusId = 0;
    }
  }

  $effect(() => {
    if (appStore.paletteOpen) {
      query = '';
      activeIdx = 0;
      clearFocusTimers();
      void tick().then(() => {
        if (!appStore.paletteOpen) return;
        inputEl?.focus();
        rafFocusId = requestAnimationFrame(() => {
          rafFocusId = 0;
          if (appStore.paletteOpen) inputEl?.focus();
        });
      });
      focusTimer = setTimeout(() => {
        focusTimer = null;
        if (appStore.paletteOpen) inputEl?.focus();
      }, 15);
    } else {
      clearFocusTimers();
    }
  });

  onDestroy(() => {
    clearFocusTimers();
  });

  $effect(() => {
    void query;
    activeIdx = 0;
  });

  function exec(run: () => void) {
    clearFocusTimers();
    appStore.paletteOpen = false;
    try {
      run();
    } catch {
      // keep palette closed even if action throws
    }
  }

  function handlePaletteKeydown(e: KeyboardEvent) {
    if (!appStore.paletteOpen) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      clearFocusTimers();
      appStore.paletteOpen = false;
    } else if (e.key === 'ArrowDown') {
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

<svelte:window onkeydown={handlePaletteKeydown} />

{#if appStore.paletteOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    data-testid="command-palette"
    class="fixed inset-0 z-50 bg-black/55 flex items-start justify-center pt-[14vh] px-4 motion-backdrop"
    onclick={() => (appStore.paletteOpen = false)}
  >
    <div
      class="w-[520px] max-w-full rounded-xl border border-[var(--border)] bg-[var(--elevated)] shadow-2xl overflow-hidden motion-overlay"
      onclick={(e) => e.stopPropagation()}
      role="dialog"
      tabindex="-1"
      aria-modal="true"
      aria-label="Command palette"
    >
      <div class="flex items-center gap-2.5 px-4 h-12 border-b border-[var(--border)]">
        <Search class="w-4 h-4 text-[var(--text-muted)] shrink-0" />
        <input
          bind:this={inputEl}
          bind:value={query}
          data-testid="command-palette-input"
          placeholder="Type a command or search workspaces..."
          aria-label="Search commands"
          class="flex-1 min-w-0 bg-transparent text-[14px] text-[var(--text)] placeholder:text-[var(--text-muted)] focus:outline-none"
        />
        <kbd class="mono text-[10.5px] px-1.5 py-0.5 rounded bg-[var(--surface)] border border-[var(--border)] text-[var(--text-muted)] shrink-0">
          Esc
        </kbd>
      </div>
      {#if slashMode && slashEval}
        <div
          data-testid="command-palette-slash-status"
          class="px-4 py-2 text-[11.5px] border-b border-[var(--border)] bg-[var(--surface)] text-[var(--text-muted)]"
        >
          {#if slashEval.allowed}
            <span class="text-[var(--text)] font-medium">{slashEval.command.command}</span>
            — ready ({slashEval.scopes.join(', ')})
          {:else}
            <span class="text-[var(--text)] font-medium">{slashEval.command.command}</span>
            — fail-closed: {slashEval.reason}
          {/if}
        </div>
      {/if}
      <div class="max-h-[320px] overflow-y-auto p-1.5" role="listbox" aria-label="Commands">
        {#each filtered as item, idx (item.id)}
          <button
            type="button"
            role="option"
            aria-selected={idx === activeIdx}
            data-testid={`command-palette-item-${item.id}`}
            onclick={() => exec(item.run)}
            onmouseenter={() => (activeIdx = idx)}
            class="w-full flex items-center justify-between px-3 h-9 rounded-lg text-[13px] text-[var(--text)] motion-control cursor-pointer {idx === activeIdx
              ? 'bg-[var(--accent-soft)] text-[var(--text)]'
              : 'hover:bg-[var(--hover)]'}"
          >
            <span class="truncate">{item.label}</span>
            <span class="flex items-center gap-1.5 text-[11px] text-[var(--text-muted)] shrink-0 ml-2">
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
