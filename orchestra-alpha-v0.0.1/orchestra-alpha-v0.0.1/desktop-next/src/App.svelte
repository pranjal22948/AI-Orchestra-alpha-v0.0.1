<script lang="ts">
  import { onMount } from 'svelte';
  import {
    Bot,
    Code2,
    Cpu,
    House,
    MessageSquare,
    Moon,
    Network,
    PanelRight,
    Search,
    Settings as SettingsIcon,
    ShieldCheck,
    Sun,
    Terminal,
    Workflow,
    OctagonX
  } from 'lucide-svelte';
  import { appStore } from './lib/stores/app.svelte';
  import { emergencyStop, getHardware } from './lib/services/backend';
  import CommandPalette from './lib/components/shell/CommandPalette.svelte';
  import Home from './workspaces/Home.svelte';
  import Chat from './workspaces/Chat.svelte';
  import type { WorkspaceId } from './lib/types/orchestra';

  const loadWorkspace = {
    agents: () => import('./workspaces/Agents.svelte'),
    automation: () => import('./workspaces/Automation.svelte'),
    knowledge: () => import('./workspaces/Knowledge.svelte'),
    compute: () => import('./workspaces/Compute.svelte'),
    observatory: () => import('./workspaces/Observatory.svelte'),
    developer: () => import('./workspaces/Developer.svelte'),
    security: () => import('./workspaces/Security.svelte'),
    settings: () => import('./workspaces/Settings.svelte')
  } as const;

  const navItems: Array<{ id: WorkspaceId; label: string; icon: typeof House }> = [
    { id: 'home', label: 'Home', icon: House },
    { id: 'chat', label: 'Chat', icon: MessageSquare },
    { id: 'agents', label: 'Agents', icon: Bot },
    { id: 'automation', label: 'Automation', icon: Workflow },
    { id: 'knowledge', label: 'Knowledge', icon: Network },
    { id: 'compute', label: 'Compute', icon: Cpu },
    { id: 'developer', label: 'Developer', icon: Code2 },
    { id: 'security', label: 'Security', icon: ShieldCheck },
    { id: 'settings', label: 'Settings', icon: SettingsIcon }
  ];

  function isNavActive(itemId: WorkspaceId): boolean {
    if (itemId === 'compute' && appStore.workspace === 'observatory') return true;
    return appStore.workspace === itemId;
  }

  onMount(() => {
    document.documentElement.classList.toggle('dark', appStore.theme === 'dark');
    document.documentElement.classList.toggle('light', appStore.theme === 'light');
    document.documentElement.dataset.motion = appStore.motionMode;
    getHardware().then((hw) => (appStore.hardware = hw)).catch(() => {});

    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        appStore.paletteOpen = !appStore.paletteOpen;
      } else if (e.key === 'Escape' && appStore.paletteOpen) {
        appStore.paletteOpen = false;
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  });

  async function handleEmergencyStop() {
    await emergencyStop();
    appStore.busy = false;
    appStore.statusText = 'Stopped';
  }
</script>

<div class="flex flex-col w-full h-full bg-[var(--bg)] text-[var(--text)] overflow-hidden">
  <!-- 48px Top Toolbar -->
  <header
    class="h-12 shrink-0 flex items-center justify-between px-4 border-b border-[var(--border)] bg-[var(--sidebar)]"
  >
    <div class="flex items-center gap-2.5 min-w-0">
      <div
        class="w-6 h-6 rounded-md flex items-center justify-center border border-[var(--border)] bg-[var(--accent-soft)] text-[var(--accent)]"
        aria-hidden="true"
      >
        <Network class="w-3.5 h-3.5" />
      </div>
      <span class="font-semibold tracking-tight text-[14px]">AI Orchestra</span>
      <span class="text-[11px] px-1.5 py-0.5 rounded bg-[var(--elevated)] border border-[var(--border)] text-[var(--text-muted)] mono">
        2.0 alpha
      </span>
    </div>

    <button
      type="button"
      onclick={() => (appStore.paletteOpen = true)}
      class="flex items-center gap-2 h-8 w-[340px] max-w-[42vw] px-3 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--hover)] text-[var(--text-secondary)] text-[12.5px] transition-colors cursor-pointer"
    >
      <Search class="w-3.5 h-3.5 text-[var(--text-muted)]" />
      <span class="flex-1 text-left truncate">Search workspaces, models, commands...</span>
      <kbd class="mono text-[10.5px] px-1.5 py-0.5 rounded bg-[var(--elevated)] border border-[var(--border)] text-[var(--text-muted)]">
        Ctrl+K
      </kbd>
    </button>

    <div class="flex items-center gap-2">
      <div
        class="hidden md:flex items-center gap-1.5 px-2.5 h-7 rounded-md border border-[var(--border)] bg-[var(--surface)] text-[11.5px]"
      >
        <span
          class="w-1.5 h-1.5 rounded-full"
          style="background: {appStore.busy ? 'var(--warning)' : 'var(--success)'}"
        ></span>
        <span class="text-[var(--text-secondary)]">{appStore.statusText}</span>
        <span class="text-[var(--text-muted)]">·</span>
        <span class="mono text-[var(--text-secondary)]">
          {(appStore.hardware.availableRamMib / 1024).toFixed(1)}G free
        </span>
      </div>

      {#if appStore.busy}
        <button
          type="button"
          onclick={handleEmergencyStop}
          class="h-8 px-2.5 rounded-lg border border-[var(--error)] text-[var(--error)] hover:bg-[var(--elevated)] flex items-center gap-1 text-[12px] font-medium cursor-pointer"
          title="Emergency stop"
        >
          <OctagonX class="w-3.5 h-3.5" />
          Stop
        </button>
      {/if}

      <button
        type="button"
        onclick={() => (appStore.bottomPanelOpen = !appStore.bottomPanelOpen)}
        class="w-8 h-8 rounded-lg flex items-center justify-center border border-transparent hover:border-[var(--border)] hover:bg-[var(--hover)] text-[var(--text-secondary)] cursor-pointer"
        title="Toggle activity panel"
        aria-label="Toggle activity panel"
      >
        <Terminal class="w-4 h-4" />
      </button>

      <button
        type="button"
        onclick={() => (appStore.inspectorOpen = !appStore.inspectorOpen)}
        class="w-8 h-8 rounded-lg flex items-center justify-center border border-transparent hover:border-[var(--border)] hover:bg-[var(--hover)] text-[var(--text-secondary)] cursor-pointer"
        title="Toggle inspector"
        aria-label="Toggle inspector"
      >
        <PanelRight class="w-4 h-4" />
      </button>

      <button
        type="button"
        onclick={() => appStore.toggleTheme()}
        class="w-8 h-8 rounded-lg flex items-center justify-center border border-transparent hover:border-[var(--border)] hover:bg-[var(--hover)] text-[var(--text-secondary)] cursor-pointer"
        title="Toggle theme"
        aria-label="Toggle theme"
      >
        {#if appStore.theme === 'dark'}
          <Sun class="w-4 h-4" />
        {:else}
          <Moon class="w-4 h-4" />
        {/if}
      </button>
    </div>
  </header>

  <!-- Main horizontal split: 60px icon rail + workspace + optional inspector -->
  <div class="flex flex-1 min-h-0 overflow-hidden">
    <nav
      class="w-[60px] shrink-0 flex flex-col items-center py-2.5 gap-1 border-r border-[var(--border)] bg-[var(--sidebar)]"
      aria-label="Primary workspaces"
    >
      {#each navItems as item}
        {@const Icon = item.icon}
        {@const active = isNavActive(item.id)}
        <button
          type="button"
          onclick={() => (appStore.workspace = item.id)}
          title={item.label}
          aria-label={item.label}
          class="relative w-10 h-10 rounded-lg flex items-center justify-center transition-colors cursor-pointer {active
            ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
            : 'text-[var(--text-secondary)] hover:bg-[var(--hover)] hover:text-[var(--text)]'}"
        >
          {#if active}
            <span
              class="absolute -left-[10px] top-2 bottom-2 w-[3px] rounded-r bg-[var(--accent)]"
            ></span>
          {/if}
          <Icon class="w-[18px] h-[18px]" />
        </button>
      {/each}
    </nav>

    <main class="flex-1 min-w-0 min-h-0 flex flex-col overflow-hidden bg-[var(--bg)]">
      {#key appStore.workspace}
        <div class="flex-1 min-w-0 min-h-0 flex flex-col overflow-hidden motion-workspace">
          {#if appStore.workspace === 'home'}
            <Home />
          {:else if appStore.workspace === 'chat'}
            <Chat />
          {:else}
            {#await loadWorkspace[appStore.workspace]()}
              <div class="flex-1 flex items-center justify-center text-[13px] text-[var(--text-muted)]">
                Loading workspace...
              </div>
            {:then mod}
              {@const Comp = mod.default}
              <Comp />
            {/await}
          {/if}
        </div>
      {/key}
    </main>

    {#if appStore.inspectorOpen}
      <aside
        class="w-[320px] shrink-0 border-l border-[var(--border)] bg-[var(--sidebar)] p-4 overflow-y-auto motion-panel-right"
        aria-label="Context inspector"
      >
        <div class="text-[12px] font-semibold uppercase tracking-wider text-[var(--text-muted)] mb-3">
          Inspector
        </div>
        <div class="space-y-2.5 text-[12.5px]">
          <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--surface)]">
            <div class="text-[var(--text-muted)] text-[11px] mb-1">Active Workspace</div>
            <div class="font-medium capitalize">{appStore.workspace}</div>
          </div>
          <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--surface)]">
            <div class="text-[var(--text-muted)] text-[11px] mb-1">Routing Mode</div>
            <div class="mono text-[12px]">{appStore.routingMode}</div>
          </div>
          <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--surface)]">
            <div class="text-[var(--text-muted)] text-[11px] mb-1">Selected Model</div>
            <div class="mono text-[12px]">{appStore.selectedModel}</div>
          </div>
          <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--surface)]">
            <div class="text-[var(--text-muted)] text-[11px] mb-1">Hardware Telemetry</div>
            <div class="text-[var(--text-secondary)]">
              {appStore.hardware.measured ? 'Measured live via Tauri IPC' : 'Preview snapshot (no Tauri IPC)'}
            </div>
          </div>
        </div>
      </aside>
    {/if}
  </div>

  {#if appStore.bottomPanelOpen}
    <div
      class="h-[140px] shrink-0 border-t border-[var(--border)] bg-[var(--sidebar)] px-4 py-2.5 overflow-y-auto mono text-[12px] text-[var(--text-secondary)] motion-panel-bottom"
    >
      <div class="flex items-center justify-between mb-1.5">
        <span class="text-[11px] uppercase tracking-wider text-[var(--text-muted)]">Activity</span>
        <button
          type="button"
          onclick={() => (appStore.bottomPanelOpen = false)}
          class="text-[11px] text-[var(--text-muted)] hover:text-[var(--text)] cursor-pointer"
        >
          Close
        </button>
      </div>
      <div>[ready] Orchestra Next frontend initialized · backend mode: Tauri IPC with safe preview fallback</div>
      <div>[security] DOMPurify sanitization active · CSP enforced · no unrestricted shell bridge</div>
    </div>
  {/if}
</div>

<CommandPalette />
