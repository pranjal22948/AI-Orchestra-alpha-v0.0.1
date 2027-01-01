<script lang="ts">
  import { onMount } from 'svelte';
  import {
    Bot,
    Code2,
    Cpu,
    House,
    MessageSquare,
    Mic,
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
  import { appStore, applyThemeToDocument, type UiMode } from './lib/stores/app.svelte';
  import { appearanceStore } from './lib/stores/appearance.svelte';
  import { applyGraphicsCapsToDocument, detectGraphicsCapabilities } from './lib/utils/graphics-engine';
  import { AdaptiveQualityGovernor, computeFrameTimeStats, runViewTransition } from './lib/utils/motion';
  import { emergencyStop, getHardware } from './lib/services/backend';
  import BackgroundCanvas from './lib/components/BackgroundCanvas.svelte';
  import BrandLaunchReveal from './lib/components/BrandLaunchReveal.svelte';
  import OrchestraLogo from './lib/components/OrchestraLogo.svelte';
  import CommandPalette from './lib/components/shell/CommandPalette.svelte';
  import FirstRunWizard from './lib/components/FirstRunWizard.svelte';
  import Chat from './workspaces/Chat.svelte';
  import type { WorkspaceId } from './lib/types/orchestra';

  const loadWorkspace = {
    home: () => import('./workspaces/Home.svelte'),
    jarvis: () => import('./workspaces/Jarvis.svelte'),
    agents: () => import('./workspaces/Agents.svelte'),
    automation: () => import('./workspaces/Automation.svelte'),
    knowledge: () => import('./workspaces/Knowledge.svelte'),
    compute: () => import('./workspaces/Compute.svelte'),
    observatory: () => import('./workspaces/Observatory.svelte'),
    developer: () => import('./workspaces/Developer.svelte'),
    security: () => import('./workspaces/Security.svelte'),
    settings: () => import('./workspaces/Settings.svelte')
  } as const;

  const allNavItems: Array<{ id: WorkspaceId; label: string; icon: typeof House; minMode: UiMode }> = [
    { id: 'chat', label: 'Chat', icon: MessageSquare, minMode: 'simple' },
    { id: 'jarvis', label: 'JARVIS Voice', icon: Mic, minMode: 'simple' },
    { id: 'knowledge', label: 'Memory & Wiki', icon: Network, minMode: 'simple' },
    { id: 'home', label: 'Overview', icon: House, minMode: 'professional' },
    { id: 'agents', label: 'Agents', icon: Bot, minMode: 'professional' },
    { id: 'automation', label: 'Automation', icon: Workflow, minMode: 'professional' },
    { id: 'compute', label: 'Compute', icon: Cpu, minMode: 'engineering' },
    { id: 'developer', label: 'Developer', icon: Code2, minMode: 'engineering' },
    { id: 'security', label: 'Security', icon: ShieldCheck, minMode: 'simple' },
    { id: 'settings', label: 'Settings', icon: SettingsIcon, minMode: 'simple' }
  ];

  const modeRank: Record<UiMode, number> = { simple: 0, professional: 1, engineering: 2 };
  const navItems = $derived(
    allNavItems.filter((item) => modeRank[item.minMode] <= modeRank[appStore.uiMode])
  );

  function isNavActive(itemId: WorkspaceId): boolean {
    if (itemId === 'compute' && appStore.workspace === 'observatory') return true;
    return appStore.workspace === itemId;
  }

  onMount(() => {
    applyThemeToDocument(appStore.theme);
    document.documentElement.dataset.motion = appStore.motionMode;
    getHardware().then((hw) => (appStore.hardware = hw)).catch(() => {});

    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        appStore.paletteOpen = !appStore.paletteOpen;
      }
    };
    window.addEventListener('keydown', onKey);
    appearanceStore.init();
    applyGraphicsCapsToDocument(detectGraphicsCapabilities());

    // Live V17.4 Adaptive Graphics Quality Governor (periodic 60-frame burst when active; zero idle spin)
    const gov = new AdaptiveQualityGovernor(appearanceStore.config.quality);
    let rafId = 0;
    let pollTimer: ReturnType<typeof setInterval> | null = null;
    const sampleWindow = () => {
      if (
        document.hidden ||
        appearanceStore.config.manualQualityOverride ||
        appearanceStore.config.quality === 'eco' ||
        rafId
      ) {
        return;
      }
      let lastTs = performance.now();
      const frameWindow: number[] = [];
      const monitorFrame = (now: number) => {
        rafId = 0;
        if (document.hidden) return;
        const dt = now - lastTs;
        if (dt > 0 && dt < 250) {
          frameWindow.push(dt);
        }
        lastTs = now;
        if (frameWindow.length < 60) {
          rafId = requestAnimationFrame(monitorFrame);
          return;
        }
        const stats = computeFrameTimeStats(frameWindow);
        const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
        const nextQ = gov.evaluate({
          frameP95Ms: stats.p95Ms,
          availableRamMib: appStore.hardware.availableRamMib || 8192,
          onBattery: false,
          reducedMotion: reduced,
          manualOverride: appearanceStore.config.manualQualityOverride ? appearanceStore.config.quality : null
        });
        if (!appearanceStore.config.manualQualityOverride && nextQ !== appearanceStore.config.quality) {
          appearanceStore.setQualityAuto(nextQ);
        }
      };
      rafId = requestAnimationFrame(monitorFrame);
    };
    pollTimer = setInterval(sampleWindow, 4000);

    return () => {
      window.removeEventListener('keydown', onKey);
      if (rafId) cancelAnimationFrame(rafId);
      if (pollTimer) clearInterval(pollTimer);
    };
  });

  async function handleEmergencyStop() {
    await emergencyStop();
    appStore.busy = false;
    appStore.statusText = 'Stopped';
  }
</script>

<div class="relative flex flex-col w-full h-full bg-[var(--bg)] text-[var(--text)] overflow-hidden" style="font-family: var(--active-font-sans, var(--font-sans)); font-size: var(--base-font-size, 14px);">
  <BrandLaunchReveal />
  <BackgroundCanvas />
  <!-- 48px Top Toolbar -->
  <header
    class="relative z-10 h-12 shrink-0 flex items-center justify-between gap-2 px-4 border-b border-[var(--border)] bg-[var(--sidebar)] glass-surface"
  >
    <div class="flex items-center gap-2.5 min-w-0 shrink-0">
      <div
        class="w-7 h-7 rounded-lg flex items-center justify-center border border-[var(--border)] bg-[var(--elevated)] shrink-0"
        aria-hidden="true"
      >
        <OrchestraLogo size={22} variant="iridescent" />
      </div>
      <span class="font-semibold tracking-tight text-[14px] whitespace-nowrap">AI Orchestra</span>
      <span class="text-[11px] px-1.5 py-0.5 rounded bg-[var(--elevated)] border border-[var(--border)] text-[var(--text-muted)] mono whitespace-nowrap">
        Omega V17.6
      </span>
      <div class="hidden sm:flex items-center rounded-lg border border-[var(--border)] bg-[var(--surface)] p-0.5 text-[11px]" role="group" aria-label="Interface mode">
        {#each [['simple', 'Simple'], ['professional', 'Pro'], ['engineering', 'Eng']] as [modeId, modeLabel]}
          <button
            type="button"
            data-testid={`ui-mode-${modeId}`}
            onclick={() => appStore.setUiMode(modeId as UiMode)}
            class="px-2 py-0.5 rounded-md cursor-pointer transition {appStore.uiMode === modeId
              ? 'bg-[var(--accent-soft)] text-[var(--accent)] font-medium'
              : 'text-[var(--text-muted)] hover:text-[var(--text)]'}"
          >
            {modeLabel}
          </button>
        {/each}
      </div>
    </div>

    <button
      type="button"
      data-testid="toolbar-command-palette"
      onclick={() => (appStore.paletteOpen = true)}
      class="flex items-center gap-2 h-8 w-[340px] max-w-[36vw] min-w-[180px] px-3 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--hover)] text-[var(--text-secondary)] text-[12.5px] motion-control cursor-pointer"
    >
      <Search class="w-3.5 h-3.5 text-[var(--text-muted)] shrink-0" />
      <span class="flex-1 text-left truncate">Search workspaces, models, commands...</span>
      <kbd class="mono text-[10.5px] px-1.5 py-0.5 rounded bg-[var(--elevated)] border border-[var(--border)] text-[var(--text-muted)] shrink-0">
        Ctrl+K
      </kbd>
    </button>

    <div class="flex items-center gap-1.5 shrink-0">
      <div
        class="hidden md:flex items-center gap-1.5 px-2.5 h-7 rounded-md border border-[var(--border)] bg-[var(--surface)] text-[11.5px]"
      >
        <span
          class="w-1.5 h-1.5 rounded-full shrink-0"
          style="background: {appStore.busy ? 'var(--warning)' : 'var(--success)'}"
        ></span>
        <span class="text-[var(--text-secondary)] whitespace-nowrap">{appStore.statusText}</span>
        <span class="text-[var(--text-muted)]">·</span>
        <span class="mono text-[var(--text-secondary)] whitespace-nowrap">
          {(appStore.hardware.availableRamMib / 1024).toFixed(1)}G free
        </span>
      </div>

      {#if appStore.busy}
        <button
          type="button"
          onclick={handleEmergencyStop}
          class="h-8 px-2.5 rounded-lg border border-[var(--error)] text-[var(--error)] hover:bg-[var(--elevated)] flex items-center gap-1 text-[12px] font-medium motion-control cursor-pointer"
          title="Emergency stop"
        >
          <OctagonX class="w-3.5 h-3.5" />
          Stop
        </button>
      {/if}

      <button
        type="button"
        onclick={() => (appStore.bottomPanelOpen = !appStore.bottomPanelOpen)}
        aria-pressed={appStore.bottomPanelOpen}
        class="w-8 h-8 rounded-lg flex items-center justify-center border motion-control cursor-pointer {appStore.bottomPanelOpen
          ? 'border-[var(--accent)]/50 bg-[var(--accent-soft)] text-[var(--accent)]'
          : 'border-transparent hover:border-[var(--border)] hover:bg-[var(--hover)] text-[var(--text-secondary)]'}"
        title="Toggle activity panel"
        aria-label="Toggle activity panel"
      >
        <Terminal class="w-4 h-4" />
      </button>

      <button
        type="button"
        onclick={() => (appStore.inspectorOpen = !appStore.inspectorOpen)}
        aria-pressed={appStore.inspectorOpen}
        class="w-8 h-8 rounded-lg flex items-center justify-center border motion-control cursor-pointer {appStore.inspectorOpen
          ? 'border-[var(--accent)]/50 bg-[var(--accent-soft)] text-[var(--accent)]'
          : 'border-transparent hover:border-[var(--border)] hover:bg-[var(--hover)] text-[var(--text-secondary)]'}"
        title="Toggle inspector"
        aria-label="Toggle inspector"
      >
        <PanelRight class="w-4 h-4" />
      </button>

      <button
        type="button"
        data-testid="toolbar-theme-toggle"
        onclick={() => appStore.toggleTheme()}
        class="w-8 h-8 rounded-lg flex items-center justify-center border border-transparent hover:border-[var(--border)] hover:bg-[var(--hover)] text-[var(--text-secondary)] motion-control cursor-pointer"
        title={appStore.theme === 'dark' ? 'Switch to Light theme' : 'Switch to Dark theme'}
        aria-label={appStore.theme === 'dark' ? 'Switch to Light theme' : 'Switch to Dark theme'}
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
  <div class="relative z-10 flex flex-1 min-h-0 overflow-hidden {appearanceStore.config.sidebarPosition === 'right' ? 'flex-row-reverse' : ''}">
    <nav
      class="w-[60px] shrink-0 flex flex-col items-center py-2.5 gap-1 border-r border-[var(--border)] bg-[var(--sidebar)] glass-surface overflow-y-auto"
      aria-label="Primary workspaces"
    >
      {#each navItems as item}
        <button
          type="button"
          data-testid={`nav-${item.id}`}
          onclick={() =>
            runViewTransition(
              () => {
                appStore.workspace = item.id;
              },
              appStore.motionMode === 'reduced' || appStore.motionMode === 'off'
            )}
          title={item.label}
          aria-label={item.label}
          aria-current={isNavActive(item.id) ? 'page' : undefined}
          class="relative w-10 h-10 shrink-0 rounded-lg flex items-center justify-center motion-control cursor-pointer {isNavActive(item.id)
            ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
            : 'text-[var(--text-secondary)] hover:bg-[var(--hover)] hover:text-[var(--text)]'}"
        >
          {#if isNavActive(item.id)}
            <span
              class="absolute -left-[10px] top-2 bottom-2 w-[3px] rounded-r bg-[var(--accent)]"
            ></span>
          {/if}
          <item.icon class="w-[18px] h-[18px]" />
        </button>
      {/each}
    </nav>

    <main class="flex-1 min-w-0 min-h-0 flex flex-col overflow-hidden bg-transparent">
      {#key appStore.workspace}
        <div class="flex-1 min-w-0 min-h-0 flex flex-col overflow-hidden motion-workspace">
          {#if appStore.workspace === 'chat'}
            <Chat />
          {:else}
            {#await loadWorkspace[appStore.workspace]()}
              <div class="flex-1 flex items-center justify-center text-[13px] text-[var(--text-muted)]">
                Loading workspace...
              </div>
            {:then mod}
              <mod.default />
            {/await}
          {/if}
        </div>
      {/key}
    </main>

    {#if appStore.inspectorOpen}
      <aside
        class="w-[280px] xl:w-[320px] shrink-0 border-l border-[var(--border)] bg-[var(--sidebar)] p-4 overflow-y-auto motion-panel-right"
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
            <div class="mono text-[12px] truncate">{appStore.selectedModel}</div>
          </div>
          <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--surface)]">
            <div class="text-[var(--text-muted)] text-[11px] mb-1">Theme / Motion</div>
            <div class="mono text-[12px]">{appStore.theme} · {appStore.motionMode}</div>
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
<FirstRunWizard />
