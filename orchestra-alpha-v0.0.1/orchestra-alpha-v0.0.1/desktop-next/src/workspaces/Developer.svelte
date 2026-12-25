<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { Code2, Copy, Check, FileDiff, FileText, GitBranch, Lock, RefreshCw, Search, Terminal, X } from 'lucide-svelte';
  import {
    forgeGitDiff,
    forgeGitStatus,
    forgeListFiles,
    forgeReadFile,
    type ForgeFilePreview,
    type ForgeGitStatus
  } from '../lib/services/backend';

  const fallbackFiles = [
    'rust-core/src/governor.rs',
    'desktop-next/src-tauri/src/main.rs',
    'desktop-next/src/App.svelte',
    'desktop-next/src/lib/utils/workflow.ts',
    'desktop-next/src/workspaces/Knowledge.svelte',
    'engineering/continuum/NEXT-SESSION.md',
    'engineering/continuum/MASTER-BACKLOG.md'
  ];

  let allFiles = $state<string[]>(fallbackFiles);
  let fileQuery = $state('');
  let openTabs = $state<string[]>([fallbackFiles[0]]);
  let activeFile = $state(fallbackFiles[0]);
  let viewMode = $state<'code' | 'diff'>('code');
  let gitStatus = $state<ForgeGitStatus | null>(null);
  let preview = $state<ForgeFilePreview | null>(null);
  let diffText = $state('');
  let loadError = $state<string | null>(null);
  let loading = $state(false);
  let copied = $state(false);
  let copyTimer: ReturnType<typeof setTimeout> | null = null;

  const filteredFiles = $derived(
    allFiles.filter((f) => f.toLowerCase().includes(fileQuery.trim().toLowerCase())).slice(0, 60)
  );

  async function refreshGit() {
    gitStatus = await forgeGitStatus();
  }

  async function openFile(relPath: string) {
    if (!openTabs.includes(relPath)) {
      openTabs = [...openTabs.slice(-5), relPath];
    }
    activeFile = relPath;
    loading = true;
    loadError = null;
    try {
      const [fileRes, diffRes] = await Promise.all([
        forgeReadFile(relPath),
        forgeGitDiff(relPath).catch(() => '')
      ]);
      preview = fileRes;
      diffText = diffRes;
    } catch (e) {
      preview = null;
      diffText = '';
      loadError = e instanceof Error ? e.message : String(e);
    } finally {
      loading = false;
    }
  }

  function closeTab(relPath: string) {
    if (openTabs.length <= 1) return;
    openTabs = openTabs.filter((t) => t !== relPath);
    if (activeFile === relPath) {
      void openFile(openTabs[0]);
    }
  }

  async function copyContent() {
    const txt = viewMode === 'diff' ? diffText : preview?.content;
    if (!txt) return;
    try {
      await navigator.clipboard.writeText(txt);
      copied = true;
      if (copyTimer) clearTimeout(copyTimer);
      copyTimer = setTimeout(() => {
        copyTimer = null;
        copied = false;
      }, 1400);
    } catch {
      // ignore headless clipboard errors
    }
  }

  onDestroy(() => {
    if (copyTimer) {
      clearTimeout(copyTimer);
      copyTimer = null;
    }
  });

  onMount(() => {
    void refreshGit();
    forgeListFiles()
      .then((list) => {
        if (list.length > 0) allFiles = list;
      })
      .catch(() => {});
    void openFile(activeFile);
  });
</script>

<div class="flex flex-1 min-h-0 overflow-hidden">
  <!-- Scoped Workspace Sidebar -->
  <aside class="w-[260px] shrink-0 border-r border-[var(--border)] bg-[var(--sidebar)] p-3 flex flex-col gap-3 overflow-y-auto">
    <div class="flex items-center justify-between">
      <div class="text-[11.5px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
        Forge Files (Read-Only)
      </div>
      <button
        type="button"
        onclick={refreshGit}
        class="w-6 h-6 rounded flex items-center justify-center hover:bg-[var(--hover)] text-[var(--text-muted)] hover:text-[var(--text)] cursor-pointer"
        title="Refresh Git status"
        aria-label="Refresh Git status"
      >
        <RefreshCw class="w-3.5 h-3.5" />
      </button>
    </div>

    <div class="flex items-center gap-2 h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--surface)]">
      <Search class="w-3.5 h-3.5 text-[var(--text-muted)]" />
      <input
        bind:value={fileQuery}
        placeholder="Filter files..."
        class="flex-1 bg-transparent text-[12px] focus:outline-none"
      />
    </div>

    <div class="space-y-1">
      {#each filteredFiles as f}
        <button
          type="button"
          onclick={() => openFile(f)}
          class="w-full text-left px-2.5 h-8 rounded-lg text-[12px] mono truncate flex items-center gap-2 transition-colors cursor-pointer {activeFile === f
            ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
            : 'text-[var(--text-secondary)] hover:bg-[var(--hover)]'}"
        >
          <FileText class="w-3.5 h-3.5 shrink-0" />
          <span class="truncate">{f.split('/').pop()}</span>
        </button>
      {/each}
    </div>

    <div class="border-t border-[var(--border)] pt-3 space-y-2">
      <div class="text-[11.5px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
        Git Status
      </div>
      {#if gitStatus?.available}
        <div class="px-2.5 py-2 rounded-lg bg-[var(--surface)] border border-[var(--border)] space-y-1.5">
          <div class="flex items-center gap-1.5 mono text-[11.5px] text-[var(--accent)]">
            <GitBranch class="w-3.5 h-3.5 shrink-0" />
            <span class="truncate">{gitStatus.branch}</span>
          </div>
          <div class="text-[11.5px] text-[var(--text-secondary)]">
            {gitStatus.changedFiles.length === 0
              ? 'Working tree clean'
              : `${gitStatus.changedFiles.length} modified/untracked`}
          </div>
          {#if gitStatus.changedFiles.length > 0}
            <div class="max-h-[140px] overflow-y-auto mono text-[10.5px] text-[var(--text-muted)] space-y-0.5 pt-1 border-t border-[var(--border)]">
              {#each gitStatus.changedFiles.slice(0, 12) as line}
                <div class="truncate">{line}</div>
              {/each}
            </div>
          {/if}
        </div>
      {:else}
        <div class="p-2.5 rounded-lg bg-[var(--surface)] border border-[var(--border)] text-[11.5px] text-[var(--text-muted)] leading-relaxed">
          {gitStatus?.note ?? 'Checking scoped workspace...'}
        </div>
      {/if}
    </div>
  </aside>

  <!-- Scoped Tabs + Code/Diff Preview -->
  <div class="flex-1 min-w-0 flex flex-col overflow-hidden">
    <!-- File Tabs Bar -->
    <div class="h-10 shrink-0 flex items-center justify-between px-3 border-b border-[var(--border)] bg-[var(--surface)] gap-2 overflow-x-auto">
      <div class="flex items-center gap-1 min-w-0">
        {#each openTabs as tab}
          <div
            class="flex items-center gap-1.5 h-7 px-2.5 rounded-md text-[12px] mono shrink-0 {activeFile === tab
              ? 'bg-[var(--elevated)] text-[var(--text)] border border-[var(--border)]'
              : 'text-[var(--text-muted)] hover:bg-[var(--hover)]'}"
          >
            <button type="button" onclick={() => openFile(tab)} class="cursor-pointer">
              {tab.split('/').pop()}
            </button>
            {#if openTabs.length > 1}
              <button
                type="button"
                onclick={() => closeTab(tab)}
                class="hover:text-[var(--error)] cursor-pointer"
                aria-label="Close tab"
              >
                <X class="w-3 h-3" />
              </button>
            {/if}
          </div>
        {/each}
      </div>

      <div class="flex items-center gap-1.5 shrink-0">
        <button
          type="button"
          onclick={() => (viewMode = 'code')}
          class="h-7 px-2.5 rounded-md text-[11.5px] flex items-center gap-1 cursor-pointer {viewMode === 'code'
            ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
            : 'text-[var(--text-secondary)] hover:bg-[var(--hover)]'}"
        >
          <Code2 class="w-3 h-3" />
          Source
        </button>
        <button
          type="button"
          onclick={() => (viewMode = 'diff')}
          class="h-7 px-2.5 rounded-md text-[11.5px] flex items-center gap-1 cursor-pointer {viewMode === 'diff'
            ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
            : 'text-[var(--text-secondary)] hover:bg-[var(--hover)]'}"
        >
          <FileDiff class="w-3 h-3" />
          Diff
        </button>
        <span class="text-[11px] px-2 py-0.5 rounded bg-[var(--elevated)] border border-[var(--border)] text-[var(--text-muted)] flex items-center gap-1">
          <Lock class="w-3 h-3 text-[var(--success)]" />
          Read-only
        </span>
        {#if preview}
          <button
            type="button"
            onclick={copyContent}
            class="h-7 px-2 rounded-md border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[11.5px] flex items-center gap-1 cursor-pointer motion-control"
          >
            {#if copied}
              <Check class="w-3 h-3 text-[var(--success)]" />
              Copied
            {:else}
              <Copy class="w-3 h-3" />
              Copy
            {/if}
          </button>
        {/if}
      </div>
    </div>

    <div class="flex-1 min-h-0 overflow-auto bg-[var(--code-bg)] p-4">
      {#if loading}
        <div class="text-[13px] text-[var(--text-muted)]">Loading scoped file preview...</div>
      {:else if viewMode === 'diff'}
        {#if diffText.trim()}
          <div class="mono text-[12px] leading-relaxed">
            {#each diffText.split('\n') as line}
              <div
                class="px-1.5 whitespace-pre {line.startsWith('+') && !line.startsWith('+++')
                  ? 'text-[var(--success)] bg-[var(--success)]/10'
                  : line.startsWith('-') && !line.startsWith('---')
                    ? 'text-[var(--error)] bg-[var(--error)]/10'
                    : line.startsWith('@@')
                      ? 'text-[var(--accent)]'
                      : 'text-[var(--text-secondary)]'}"
              >
                {line}
              </div>
            {/each}
          </div>
        {:else}
          <div class="text-[13px] text-[var(--text-muted)]">
            No uncommitted Git diff for <span class="mono">{activeFile}</span>.
          </div>
        {/if}
      {:else if preview}
        <div class="mono text-[12px] leading-relaxed">
          {#each preview.content.split('\n').slice(0, 350) as line, i}
            <div class="flex gap-4 hover:bg-[var(--surface)]/50 px-1 rounded">
              <span class="w-9 shrink-0 text-right select-none text-[var(--text-muted)]/60">{i + 1}</span>
              <span class="text-[var(--text-secondary)] whitespace-pre">{line}</span>
            </div>
          {/each}
        </div>
      {:else}
        <div class="max-w-[560px] p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-2 text-[13px] text-[var(--text-secondary)]">
          <div class="font-medium text-[var(--text)]">Scoped Forge Workspace Not Attached</div>
          <p class="leading-relaxed">{loadError ?? 'Launch Orchestra with ORCHESTRA_WORKSPACE_ROOT set to an authorized repository to browse files safely.'}</p>
        </div>
      {/if}
    </div>

    <div class="h-9 shrink-0 px-4 border-t border-[var(--border)] bg-[var(--surface)] flex items-center justify-between text-[12px] text-[var(--text-muted)]">
      <div class="flex items-center gap-2">
        <Terminal class="w-3.5 h-3.5 text-[var(--warning)]" />
        PTY terminal (`xterm.js`) remains detached until connected to a reviewed scoped PTY backend.
      </div>
      {#if preview}
        <span class="mono text-[11px]">{activeFile} · {preview.lineCount} lines</span>
      {/if}
    </div>
  </div>
</div>
