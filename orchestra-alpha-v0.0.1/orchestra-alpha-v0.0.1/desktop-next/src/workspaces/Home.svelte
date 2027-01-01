<script lang="ts">
  import {
    ArrowUp,
    ArrowUpRight,
    Code2,
    Cpu,
    MessageSquare,
    Mic,
    Network,
    Palette,
    ShieldCheck,
    Sparkles,
    Workflow
  } from 'lucide-svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import { appearanceStore } from '../lib/stores/appearance.svelte';
  import OrchestraLogo from '../lib/components/OrchestraLogo.svelte';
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
      desc: 'Clean local-first conversations with citations, math, code blocks, and instant streaming.',
      icon: MessageSquare
    },
    {
      id: 'jarvis',
      title: 'JARVIS Voice',
      desc: 'Interactive 10-preset cinematic voice core with live audio spectrum and direct backend control.',
      icon: Mic
    },
    {
      id: 'knowledge',
      title: 'Memory & Wiki',
      desc: 'Explore persistent memories, knowledge graphs, and personal notes with verified provenance.',
      icon: Network
    },
    {
      id: 'automation',
      title: 'Automation Studio',
      desc: 'Visual workflow editor for repeatable multi-step local tasks and routines.',
      icon: Workflow
    },
    {
      id: 'developer',
      title: 'Forge Workspace',
      desc: 'Code editor, colorized Git diffs, and Shield-approved file changes.',
      icon: Code2
    },
    {
      id: 'compute',
      title: 'Models & Compute',
      desc: 'Manage local GGUF models, memory headroom, and hardware-aware routing.',
      icon: Cpu
    }
  ];
</script>

<div class="flex-1 overflow-y-auto px-6 py-8">
  <div class="max-w-[980px] mx-auto space-y-8">
    <!-- Consumer-First Hero & Floating Liquid-Glass Composer -->
    <section class="p-7 sm:p-8 rounded-3xl border border-[var(--border)] bg-[var(--surface)]/80 glass-surface shadow-sm space-y-5">
      <div class="flex flex-wrap items-start justify-between gap-4">
        <div class="flex items-center gap-3.5">
          <div class="w-12 h-12 rounded-2xl border border-[var(--border)] bg-[var(--elevated)]/80 flex items-center justify-center shrink-0 shadow-sm">
            <OrchestraLogo size={38} variant="iridescent" animated />
          </div>
          <div class="space-y-0.5">
            <div class="inline-flex items-center gap-1.5 text-[11.5px] font-medium text-[var(--accent)]">
              <Sparkles class="w-3.5 h-3.5" />
              AI Orchestra · Omega Infinity
            </div>
            <h1 class="text-[28px] font-semibold tracking-tight text-[var(--text)] leading-tight">
              {greeting}
            </h1>
            <p class="text-[13.5px] text-[var(--text-secondary)]">
              Private, local-first assistance across chat, voice, research, and memory.
            </p>
          </div>
        </div>
        <div class="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onclick={() => (appStore.workspace = 'jarvis')}
            class="h-9 px-4 rounded-full bg-[var(--accent)] text-[var(--on-accent)] font-medium text-[13px] flex items-center gap-1.5 hover:opacity-90 motion-control cursor-pointer"
          >
            <Mic class="w-3.5 h-3.5" />
            Talk to JARVIS
          </button>
          <button
            type="button"
            onclick={() => (appStore.workspace = 'settings')}
            class="h-9 px-4 rounded-full border border-[var(--border)] bg-[var(--elevated)]/80 hover:bg-[var(--hover)] text-[13px] font-medium flex items-center gap-1.5 motion-control cursor-pointer"
          >
            <Palette class="w-3.5 h-3.5" />
            Appearance
          </button>
        </div>
      </div>

      <form
        onsubmit={(e) => {
          e.preventDefault();
          launchQuickPrompt();
        }}
        class="flex items-center gap-2 p-2 rounded-2xl border border-[var(--border)] bg-[var(--elevated)]/85 glass-surface focus-within:border-[var(--accent)] transition-colors shadow-sm"
      >
        <input
          bind:value={quickPrompt}
          placeholder="Ask Orchestra anything, research the web, or start a coding task..."
          aria-label="Quick prompt"
          class="flex-1 bg-transparent px-3.5 py-2 text-[14.5px] text-[var(--text)] placeholder:text-[var(--text-muted)] focus:outline-none"
        />
        <button
          type="submit"
          aria-label="Start conversation"
          class="w-10 h-10 rounded-xl bg-[var(--accent)] text-[var(--on-accent)] flex items-center justify-center motion-control cursor-pointer shrink-0"
        >
          <ArrowUp class="w-4 h-4" />
        </button>
      </form>

      <div class="flex flex-wrap gap-2 text-[12px]">
        {#each ['Summarize my saved memory', 'Research latest laptop GPUs', 'Write a Rust unit test', 'Open JARVIS Voice'] as chip}
          <button
            type="button"
            onclick={() =>
              chip === 'Open JARVIS Voice'
                ? (appStore.workspace = 'jarvis')
                : launchQuickPrompt(chip)}
            class="px-3.5 py-1.5 rounded-full border border-[var(--border)] bg-[var(--elevated)]/70 hover:border-[var(--accent)] text-[var(--text-secondary)] hover:text-[var(--text)] motion-control cursor-pointer"
          >
            {chip}
          </button>
        {/each}
      </div>
    </section>

    <!-- Clean Consumer Workspace Grid -->
    <section class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3.5">
      {#each launchers as tile}
        <button
          type="button"
          onclick={() => (appStore.workspace = tile.id)}
          class="group text-left p-5 rounded-2xl border border-[var(--border)] bg-[var(--surface)]/80 glass-surface hover:bg-[var(--elevated)]/90 hover:border-[var(--accent)]/60 motion-control cursor-pointer"
        >
          <div class="flex items-center justify-between mb-3">
            <div class="w-9 h-9 rounded-xl flex items-center justify-center bg-[var(--accent-soft)] text-[var(--accent)]">
              <tile.icon class="w-4.5 h-4.5" />
            </div>
            <ArrowUpRight class="w-4 h-4 text-[var(--text-muted)] group-hover:text-[var(--accent)] transition-colors" />
          </div>
          <div class="text-[15px] font-medium text-[var(--text)]">{tile.title}</div>
          <p class="text-[12.5px] text-[var(--text-secondary)] mt-1 leading-relaxed">
            {tile.desc}
          </p>
        </button>
      {/each}
    </section>

    <!-- Recent Conversations (Clean, Distraction-Free) -->
    <section class="p-5 rounded-2xl border border-[var(--border)] bg-[var(--surface)]/80 glass-surface space-y-3">
      <div class="flex items-center justify-between">
        <h2 class="text-[14px] font-semibold text-[var(--text)]">Recent Conversations</h2>
        <button
          type="button"
          onclick={() => (appStore.workspace = 'security')}
          class="text-[12px] text-[var(--text-muted)] hover:text-[var(--accent)] flex items-center gap-1 cursor-pointer"
        >
          <ShieldCheck class="w-3.5 h-3.5 text-[var(--success)]" />
          Local-first · {appStore.selectedModel}
        </button>
      </div>
      <div class="grid grid-cols-1 sm:grid-cols-2 gap-2">
        {#each appStore.conversations.slice(0, 4) as conv}
          <button
            type="button"
            onclick={() => {
              appStore.activeConversationId = conv.id;
              appStore.workspace = 'chat';
            }}
            class="w-full flex items-center justify-between gap-2 px-3.5 py-2.5 rounded-xl border border-[var(--border)]/70 bg-[var(--elevated)]/60 hover:bg-[var(--hover)] text-[13px] motion-control cursor-pointer"
          >
            <span class="truncate text-[var(--text)] font-medium">{conv.title}</span>
            <span class="mono text-[11px] text-[var(--text-muted)] shrink-0">
              {conv.messages.length} msg
            </span>
          </button>
        {/each}
      </div>
    </section>
  </div>
</div>
