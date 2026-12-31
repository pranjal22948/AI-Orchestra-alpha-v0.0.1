<script lang="ts">
  import {
    Activity,
    ArrowUp,
    ArrowUpRight,
    Code2,
    Cpu,
    MessageSquare,
    Network,
    ShieldCheck,
    Sparkles,
    Workflow
  } from 'lucide-svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import type { WorkspaceId } from '../lib/types/orchestra';

  let quickPrompt = $state('');
  const greeting = (() => {
    const h = new Date().getHours();
    if (h < 12) return 'Good morning';
    if (h < 18) return 'Good afternoon';
    return 'Good evening';
  })();

  function launchQuickPrompt(text?: string): void {
    const q = (text ?? quickPrompt).trim();
    appStore.createConversation();
    if (q) {
      appStore.appendMessage('user', q);
    }
    quickPrompt = '';
    appStore.workspace = 'chat';
  }

  const launchers: Array<{
    id: WorkspaceId;
    title: string;
    desc: string;
    icon: typeof MessageSquare;
  }> = [
    {
      id: 'chat',
      title: 'AI Chat',
      desc: 'Project-grouped conversations, inline edit/resend, deterministic routing, and Shield-gated local models.',
      icon: MessageSquare
    },
    {
      id: 'automation',
      title: 'Automation Studio',
      desc: 'Svelte Flow visual DAG editor executing typed orchestra-workflow/2.1 graphs.',
      icon: Workflow
    },
    {
      id: 'knowledge',
      title: 'Atlas Graph',
      desc: 'Interactive Graphology Canvas2D relationship exploration with real provenance.',
      icon: Network
    },
    {
      id: 'compute',
      title: 'Compute & AIE',
      desc: 'Model lab with GGUF header inspection, memory allocation, and inference planning.',
      icon: Cpu
    },
    {
      id: 'observatory',
      title: 'Observatory',
      desc: 'Live ECharts telemetry, per-process RSS/PSS memory breakdown, and frame-time profiling.',
      icon: Activity
    },
    {
      id: 'developer',
      title: 'Forge Workspace',
      desc: 'Multi-tab code editor, colorized Git diff, and Shield-approved file write & commit.',
      icon: Code2
    },
    {
      id: 'security',
      title: 'Security & Shield',
      desc: 'Default-deny policies, approval previews, SHA-256 audit chain, and emergency stop.',
      icon: ShieldCheck
    }
  ];
</script>

<div class="flex-1 overflow-y-auto p-6">
  <div class="max-w-[1160px] mx-auto space-y-6">
    <section class="p-6 rounded-2xl border border-[var(--border)] bg-[var(--surface)] glass-surface space-y-4">
      <div class="flex flex-wrap items-center justify-between gap-4">
        <div>
          <div class="inline-flex items-center gap-1.5 text-[11.5px] font-medium text-[var(--accent)] mb-1">
            <Sparkles class="w-3.5 h-3.5" />
            AI Orchestra Omega V17.1
          </div>
          <h1 class="text-[26px] font-semibold tracking-tight text-[var(--text)]">
            {greeting}
          </h1>
          <p class="text-[13.5px] text-[var(--text-secondary)] mt-0.5">
            Local-first intelligence, deterministic workflows, and verified hardware-aware routing.
          </p>
        </div>
        <div class="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onclick={() => {
              appStore.createConversation();
              appStore.workspace = 'chat';
            }}
            class="h-9 px-4 rounded-lg bg-[var(--accent)] text-[var(--on-accent)] font-medium text-[13px] hover:opacity-90 motion-control cursor-pointer"
          >
            New Conversation
          </button>
          <button
            type="button"
            onclick={() => (appStore.workspace = 'settings')}
            class="h-9 px-4 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[13px] font-medium motion-control cursor-pointer"
          >
            Appearance Studio
          </button>
        </div>
      </div>

      <form
        onsubmit={(e) => {
          e.preventDefault();
          launchQuickPrompt();
        }}
        class="flex items-center gap-2 p-1.5 rounded-xl border border-[var(--border)] bg-[var(--elevated)] focus-within:border-[var(--accent)] transition-colors"
      >
        <input
          bind:value={quickPrompt}
          placeholder="Ask Orchestra anything, research the web, or start a local coding task..."
          aria-label="Quick prompt"
          class="flex-1 bg-transparent px-3 py-2 text-[13.5px] text-[var(--text)] placeholder:text-[var(--text-muted)] focus:outline-none"
        />
        <button
          type="submit"
          aria-label="Start conversation"
          class="w-9 h-9 rounded-lg bg-[var(--accent)] text-[var(--on-accent)] flex items-center justify-center motion-control cursor-pointer shrink-0"
        >
          <ArrowUp class="w-4 h-4" />
        </button>
      </form>

      <div class="flex flex-wrap gap-1.5 text-[12px]">
        {#each ['Summarize my saved memory', 'Compare local models for coding', 'Check system RAM and hardware', 'Open Automation Studio'] as chip}
          <button
            type="button"
            onclick={() =>
              chip === 'Open Automation Studio'
                ? (appStore.workspace = 'automation')
                : launchQuickPrompt(chip)}
            class="px-3 py-1 rounded-full border border-[var(--border)] bg-[var(--elevated)] hover:border-[var(--accent)] text-[var(--text-secondary)] hover:text-[var(--text)] motion-control cursor-pointer"
          >
            {chip}
          </button>
        {/each}
      </div>
    </section>

    <section class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-3">
      {#each launchers as tile}
        <button
          type="button"
          onclick={() => (appStore.workspace = tile.id)}
          class="group text-left p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] glass-surface hover:bg-[var(--elevated)] hover:border-[var(--accent)]/60 motion-control cursor-pointer"
        >
          <div class="flex items-center justify-between mb-2.5">
            <div
              class="w-8 h-8 rounded-lg flex items-center justify-center bg-[var(--accent-soft)] text-[var(--accent)]"
            >
              <tile.icon class="w-4 h-4" />
            </div>
            <ArrowUpRight
              class="w-4 h-4 text-[var(--text-muted)] group-hover:text-[var(--accent)] transition-colors"
            />
          </div>
          <div class="text-[14.5px] font-medium text-[var(--text)]">{tile.title}</div>
          <p class="text-[12.5px] text-[var(--text-secondary)] mt-1 leading-relaxed">
            {tile.desc}
          </p>
        </button>
      {/each}
    </section>

    <section class="grid grid-cols-1 lg:grid-cols-2 gap-3">
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <h2 class="text-[14px] font-semibold text-[var(--text)] mb-3">
          System State
        </h2>
        <dl class="grid grid-cols-2 gap-y-2 text-[13px]">
          <dt class="text-[var(--text-secondary)]">Available RAM</dt>
          <dd class="mono text-right text-[var(--success)]">
            {(appStore.hardware.availableRamMib / 1024).toFixed(1)} GiB / {(appStore.hardware.totalRamMib / 1024).toFixed(1)} GiB
          </dd>
          <dt class="text-[var(--text-secondary)]">Accelerator</dt>
          <dd class="mono text-right text-[var(--text)] truncate">
            {appStore.hardware.gpuName ?? 'CPU-only / No discrete GPU'}
          </dd>
          <dt class="text-[var(--text-secondary)]">Active Model</dt>
          <dd class="mono text-right text-[var(--accent)] truncate">{appStore.selectedModel}</dd>
          <dt class="text-[var(--text-secondary)]">Pending Approvals</dt>
          <dd class="mono text-right text-[var(--text)]">
            {appStore.approvals.filter((a) => a.status === 'pending').length}
          </dd>
        </dl>
      </div>

      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <h2 class="text-[14px] font-semibold text-[var(--text)] mb-3">
          Recent Conversations
        </h2>
        <div class="space-y-1.5">
          {#each appStore.conversations.slice(0, 4) as conv}
            <button
              type="button"
              onclick={() => {
                appStore.activeConversationId = conv.id;
                appStore.workspace = 'chat';
              }}
              class="w-full flex items-center justify-between gap-2 px-3 py-2 rounded-lg hover:bg-[var(--hover)] text-[13px] motion-control cursor-pointer"
            >
              <span class="truncate text-[var(--text)]">{conv.title}</span>
              <span class="flex items-center gap-2 shrink-0">
                <span class="text-[11px] px-1.5 py-0.5 rounded bg-[var(--elevated)] border border-[var(--border)] text-[var(--text-muted)]">
                  {appStore.getConversationFolder(conv.id)}
                </span>
                <span class="mono text-[11px] text-[var(--text-muted)]">
                  {conv.messages.length} msg
                </span>
              </span>
            </button>
          {/each}
        </div>
      </div>
    </section>
  </div>
</div>
