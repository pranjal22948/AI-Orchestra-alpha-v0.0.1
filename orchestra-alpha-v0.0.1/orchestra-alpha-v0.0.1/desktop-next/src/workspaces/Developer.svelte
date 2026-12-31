<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import {
    Check,
    Code2,
    Copy,
    FileDiff,
    FileText,
    GitBranch,
    GitCommitHorizontal,
    Lock,
    Redo2,
    RefreshCw,
    Save,
    Search,
    ShieldAlert,
    ShieldCheck,
    Terminal,
    Undo2,
    X
  } from 'lucide-svelte';
  import {
    forgeGitDiff,
    forgeGitStatus,
    forgeListFiles,
    forgeReadFile,
    type ForgeGitStatus
  } from '../lib/services/backend';
  import { forgeStore } from '../lib/stores/forge.svelte';
  import {
    FORGE_DEFAULT_FILES,
    countUtf8Bytes,
    extractStageablePaths
  } from '../lib/utils/forge-controller';
  import type { ForgeTabBuffer } from '../lib/utils/forge-controller';

  let allFiles = $state<string[]>([...FORGE_DEFAULT_FILES]);
  let fileQuery = $state('');
  let gitStatus = $state<ForgeGitStatus | null>(null);
  let diffText = $state('');
  let loading = $state(false);
  let copied = $state(false);
  let copyTimer: ReturnType<typeof setTimeout> | null = null;
  let gutterEl = $state<HTMLDivElement | null>(null);
  let editorEl = $state<HTMLTextAreaElement | null>(null);
  let cursorLine = $state(1);
  let cursorCol = $state(1);
  let ipcBusy = $state(false);

  const openTabs = $derived(forgeStore.openTabs);
  const activeFile = $derived(forgeStore.activeFile);
  const buffers = $derived(forgeStore.buffers);
  const viewMode = $derived(forgeStore.viewMode);
  const tabIndentEnabled = $derived(forgeStore.tabIndentEnabled);
  const selectedStageFiles = $derived(forgeStore.selectedStageFiles);
  const commitMessage = $derived(forgeStore.commitMessage);
  const pendingApproval = $derived(forgeStore.pendingApproval);
  const forgeNotice = $derived(forgeStore.notice);

  const isTauri = () => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

  async function invokeTauri<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<T>(cmd, args);
  }

  const filteredFiles = $derived(
    allFiles.filter((f) => f.toLowerCase().includes(fileQuery.trim().toLowerCase())).slice(0, 80)
  );

  const activeBuffer = $derived<ForgeTabBuffer | null>(buffers[activeFile] ?? null);
  const isDirty = $derived(forgeStore.isTabDirty(activeFile));
  const draftBytes = $derived(activeBuffer ? countUtf8Bytes(activeBuffer.draftContent) : 0);
  const inMemoryDiff = $derived(forgeStore.getActiveDiff(3));
  const lineNumbers = $derived.by(() => {
    const count = activeBuffer ? activeBuffer.draftContent.split('\n').length : 1;
    return Array.from({ length: Math.min(count, 5000) }, (_, i) => i + 1);
  });

  const stageableChangedFiles = $derived.by(() => {
    if (!gitStatus?.changedFiles) return [];
    return extractStageablePaths(gitStatus.changedFiles);
  });

  function isTabDirty(path: string): boolean {
    return forgeStore.isTabDirty(path);
  }

  async function refreshGit() {
    gitStatus = await forgeGitStatus();
    if (gitStatus?.changedFiles) {
      forgeStore.reconcileStageableFiles(gitStatus.changedFiles);
    }
  }

  async function openFile(relPath: string) {
    const opened = forgeStore.openTab(relPath);
    if (!opened.ok) return;
    const targetPath = opened.value;
    if (forgeStore.buffers[targetPath]?.loadedFromTauri) {
      diffText = await forgeGitDiff(targetPath).catch(() => '');
      return;
    }
    loading = true;
    try {
      const [fileRes, diffRes] = await Promise.all([
        forgeReadFile(targetPath),
        forgeGitDiff(targetPath).catch(() => '')
      ]);
      forgeStore.setBufferLoaded(targetPath, {
        content: fileRes.content,
        lineCount: fileRes.lineCount,
        truncated: fileRes.truncated
      });
      diffText = diffRes;
    } catch (e) {
      const errMsg = e instanceof Error ? e.message : String(e);
      forgeStore.setBufferError(targetPath, errMsg);
      diffText = '';
    } finally {
      loading = false;
    }
  }

  function closeTab(relPath: string) {
    const prevActive = forgeStore.activeFile;
    if (forgeStore.closeTab(relPath) && prevActive === relPath) {
      void openFile(forgeStore.activeFile);
    }
  }

  function updateDraft(nextContent: string) {
    forgeStore.updateDraft(nextContent, activeFile);
  }

  function undoEdit() {
    forgeStore.undoEdit(activeFile);
  }

  function redoEdit() {
    forgeStore.redoEdit(activeFile);
  }

  function syncCursorStats() {
    if (!editorEl) return;
    const pos = editorEl.selectionStart ?? 0;
    const before = editorEl.value.slice(0, pos);
    const lines = before.split('\n');
    cursorLine = lines.length;
    cursorCol = lines[lines.length - 1].length + 1;
  }

  function syncScroll() {
    if (gutterEl && editorEl) {
      gutterEl.scrollTop = editorEl.scrollTop;
    }
  }

  function onEditorKeydown(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z') {
      e.preventDefault();
      if (e.shiftKey) redoEdit();
      else undoEdit();
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'y') {
      e.preventDefault();
      redoEdit();
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') {
      e.preventDefault();
      void initiateShieldSave();
      return;
    }
    if (e.key === 'Escape') {
      editorEl?.blur();
      return;
    }
    if (e.key === 'Tab' && tabIndentEnabled && editorEl && activeBuffer && !activeBuffer.truncated) {
      e.preventDefault();
      const start = editorEl.selectionStart;
      const end = editorEl.selectionEnd;
      const val = activeBuffer.draftContent;
      const next = `${val.slice(0, start)}  ${val.slice(end)}`;
      updateDraft(next);
      queueMicrotask(() => {
        if (editorEl) {
          editorEl.selectionStart = start + 2;
          editorEl.selectionEnd = start + 2;
          syncCursorStats();
        }
      });
    }
  }

  async function initiateShieldSave() {
    const prepared = await forgeStore.prepareWriteRequest(activeFile);
    if (!prepared.ok) return;
    const req = prepared.value;

    if (!isTauri()) {
      forgeStore.setNotice({
        tone: 'info',
        text: `Browser preview mode: Shield-gated write (${req.resource}, sha256=${req.contentSha256.slice(0, 12)}…) requires native Tauri IPC.`
      });
      return;
    }

    ipcBusy = true;
    forgeStore.clearNotice();
    try {
      const appr = await invokeTauri<{
        approval_id?: string;
        approvalId?: string;
        risk?: string;
        status?: string;
      }>('request_shield_approval', {
        action: req.action,
        resource: req.resource,
        scope: req.scope,
        contentSha256: req.contentSha256,
        reversible: req.reversible
      });
      forgeStore.setPendingApproval({
        approvalId: appr.approval_id ?? appr.approvalId ?? '',
        action: req.action,
        resource: req.resource,
        scope: req.scope,
        contentSha256: req.contentSha256,
        reversible: req.reversible,
        risk: appr.risk ?? 'medium',
        status: appr.status ?? 'pending',
        payload: req.payload
      });
    } catch (e) {
      const msg = `Shield approval request failed: ${e instanceof Error ? e.message : String(e)}`;
      forgeStore.recordAudit('shield.reject', msg, false, req.resource, req.contentSha256);
      forgeStore.setNotice({ tone: 'error', text: msg });
    } finally {
      ipcBusy = false;
    }
  }

  async function initiateShieldStage() {
    const prepared = await forgeStore.prepareStageRequest(selectedStageFiles);
    if (!prepared.ok) return;
    const req = prepared.value;

    if (!isTauri()) {
      forgeStore.setNotice({
        tone: 'info',
        text: `Browser preview mode: Shield-gated git stage (${req.payload.relPaths.length} file(s)) requires native Tauri IPC.`
      });
      return;
    }
    ipcBusy = true;
    forgeStore.clearNotice();
    try {
      const appr = await invokeTauri<{
        approval_id?: string;
        approvalId?: string;
        risk?: string;
        status?: string;
      }>('request_shield_approval', {
        action: req.action,
        resource: req.resource,
        scope: req.scope,
        contentSha256: req.contentSha256,
        reversible: req.reversible
      });
      forgeStore.setPendingApproval({
        approvalId: appr.approval_id ?? appr.approvalId ?? '',
        action: req.action,
        resource: req.resource,
        scope: req.scope,
        contentSha256: req.contentSha256,
        reversible: req.reversible,
        risk: appr.risk ?? 'medium',
        status: appr.status ?? 'pending',
        payload: req.payload
      });
    } catch (e) {
      const msg = `Shield git-stage approval failed: ${e instanceof Error ? e.message : String(e)}`;
      forgeStore.recordAudit('shield.reject', msg, false, req.resource, req.contentSha256);
      forgeStore.setNotice({ tone: 'error', text: msg });
    } finally {
      ipcBusy = false;
    }
  }

  async function initiateShieldCommit() {
    const prepared = await forgeStore.prepareCommitRequest(commitMessage);
    if (!prepared.ok) return;
    const req = prepared.value;

    if (!isTauri()) {
      forgeStore.setNotice({
        tone: 'info',
        text: 'Browser preview mode: Shield-gated git commit requires native Tauri IPC.'
      });
      return;
    }
    ipcBusy = true;
    forgeStore.clearNotice();
    try {
      const appr = await invokeTauri<{
        approval_id?: string;
        approvalId?: string;
        risk?: string;
        status?: string;
      }>('request_shield_approval', {
        action: req.action,
        resource: req.resource,
        scope: req.scope,
        contentSha256: req.contentSha256,
        reversible: req.reversible
      });
      forgeStore.setPendingApproval({
        approvalId: appr.approval_id ?? appr.approvalId ?? '',
        action: req.action,
        resource: req.resource,
        scope: req.scope,
        contentSha256: req.contentSha256,
        reversible: req.reversible,
        risk: appr.risk ?? 'medium',
        status: appr.status ?? 'pending',
        payload: req.payload
      });
    } catch (e) {
      const msg = `Shield git-commit approval failed: ${e instanceof Error ? e.message : String(e)}`;
      forgeStore.recordAudit('shield.reject', msg, false, undefined, req.contentSha256);
      forgeStore.setNotice({ tone: 'error', text: msg });
    } finally {
      ipcBusy = false;
    }
  }

  async function confirmPendingApproval() {
    const req = pendingApproval;
    if (!req || !isTauri()) return;
    ipcBusy = true;
    forgeStore.clearNotice();
    try {
      if (req.status === 'pending') {
        await invokeTauri('resolve_shield_approval', {
          approvalId: req.approvalId,
          decision: 'approve'
        });
      }
      if (req.payload.kind === 'write') {
        await invokeTauri('forge_write_file', {
          relPath: req.payload.relPath,
          content: req.payload.content,
          approvalId: req.approvalId
        });
        forgeStore.markBufferSaved(req.payload.relPath, req.payload.content, req.contentSha256);
        diffText = await forgeGitDiff(req.payload.relPath).catch(() => '');
        await refreshGit();
        forgeStore.setNotice({
          tone: 'success',
          text: `Saved ${req.payload.relPath} (approval ${req.approvalId}, sha256=${req.contentSha256.slice(0, 12)}…).`
        });
      } else if (req.payload.kind === 'stage') {
        await invokeTauri('forge_git_stage', {
          relPaths: req.payload.relPaths,
          approvalId: req.approvalId
        });
        forgeStore.recordAudit(
          'git.stage',
          `Staged ${req.payload.relPaths.length} file(s)`,
          true,
          req.resource,
          req.contentSha256
        );
        await refreshGit();
        forgeStore.setNotice({
          tone: 'success',
          text: `Staged ${req.payload.relPaths.length} file(s) with Shield approval ${req.approvalId}.`
        });
      } else if (req.payload.kind === 'commit') {
        await invokeTauri('forge_git_commit', {
          message: req.payload.message,
          approvalId: req.approvalId
        });
        forgeStore.recordAudit(
          'git.commit',
          `Committed: ${req.payload.message.slice(0, 80)}`,
          true,
          undefined,
          req.contentSha256
        );
        forgeStore.setCommitMessage('');
        forgeStore.clearStageSelection();
        await refreshGit();
        forgeStore.setNotice({
          tone: 'success',
          text: `Committed staged changes cleanly (no --amend, no force-push).`
        });
      }
      forgeStore.setPendingApproval(null);
    } catch (e) {
      const msg = `Shield-gated operation rejected: ${e instanceof Error ? e.message : String(e)}`;
      forgeStore.recordAudit('shield.reject', msg, false, req.resource, req.contentSha256);
      forgeStore.setNotice({ tone: 'error', text: msg });
    } finally {
      ipcBusy = false;
    }
  }

  async function denyPendingApproval() {
    const req = pendingApproval;
    forgeStore.setPendingApproval(null);
    if (!req) return;
    if (isTauri() && req.status === 'pending') {
      await invokeTauri('resolve_shield_approval', {
        approvalId: req.approvalId,
        decision: 'deny'
      }).catch(() => {});
    }
    forgeStore.recordAudit('shield.deny', `Denied ${req.action}`, true, req.resource, req.contentSha256);
    forgeStore.setNotice({ tone: 'info', text: `Denied ${req.action} for ${req.resource}.` });
  }

  function toggleStageSelection(path: string) {
    forgeStore.toggleStageSelection(path);
  }

  async function copyContent() {
    const txt =
      viewMode === 'diff'
        ? inMemoryDiff?.hasChanges
          ? inMemoryDiff.unifiedText
          : diffText
        : activeBuffer?.draftContent;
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
  <aside class="w-[264px] shrink-0 border-r border-[var(--border)] bg-[var(--sidebar)] p-3 flex flex-col gap-3 overflow-y-auto">
    <div class="flex items-center justify-between">
      <div class="text-[11.5px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
        Forge Explorer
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
      <Search class="w-3.5 h-3.5 text-[var(--text-muted)] shrink-0" />
      <input
        bind:value={fileQuery}
        data-testid="forge-file-filter"
        aria-label="Filter repository files"
        placeholder="Filter files..."
        class="flex-1 min-w-0 bg-transparent text-[12px] focus:outline-none"
      />
    </div>

    <div class="space-y-1 max-h-[260px] overflow-y-auto pr-0.5">
      {#each filteredFiles as f (f)}
        <button
          type="button"
          onclick={() => openFile(f)}
          title={f}
          class="w-full text-left px-2.5 h-8 rounded-lg text-[12px] mono truncate flex items-center justify-between gap-2 transition-colors cursor-pointer {activeFile === f
            ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
            : 'text-[var(--text-secondary)] hover:bg-[var(--hover)]'}"
        >
          <span class="flex items-center gap-2 min-w-0">
            <FileText class="w-3.5 h-3.5 shrink-0" />
            <span class="truncate">{f.split('/').pop()}</span>
          </span>
          {#if isTabDirty(f)}
            <span class="w-2 h-2 rounded-full bg-[var(--warning)] shrink-0" title="Unsaved changes"></span>
          {/if}
        </button>
      {/each}
    </div>

    <!-- Git Status & Shield-Gated Stage/Commit -->
    <div class="border-t border-[var(--border)] pt-3 space-y-2.5">
      <div class="flex items-center justify-between">
        <span class="text-[11.5px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
          Git &amp; Shield Commit
        </span>
        <span class="text-[10.5px] text-[var(--text-muted)]">no --amend / force</span>
      </div>
      {#if gitStatus?.available}
        <div class="p-2.5 rounded-lg bg-[var(--surface)] border border-[var(--border)] space-y-2">
          <div class="flex items-center gap-1.5 mono text-[11.5px] text-[var(--accent)]">
            <GitBranch class="w-3.5 h-3.5 shrink-0" />
            <span class="truncate">{gitStatus.branch}</span>
          </div>
          {#if stageableChangedFiles.length === 0}
            <div class="text-[11.5px] text-[var(--text-secondary)]">
              Working tree clean (protected audit/AGENTS excluded).
            </div>
          {:else}
            <div class="max-h-[120px] overflow-y-auto space-y-1 pt-1 border-t border-[var(--border)]">
              {#each stageableChangedFiles.slice(0, 20) as rel (rel)}
                <label class="flex items-center gap-2 text-[11px] mono text-[var(--text-secondary)] cursor-pointer hover:text-[var(--text)]">
                  <input
                    type="checkbox"
                    checked={selectedStageFiles.includes(rel)}
                    onchange={() => toggleStageSelection(rel)}
                    class="rounded border-[var(--border)] accent-[var(--accent)]"
                  />
                  <span class="truncate" title={rel}>{rel}</span>
                </label>
              {/each}
            </div>
            <button
              type="button"
              onclick={initiateShieldStage}
              disabled={selectedStageFiles.length === 0 || ipcBusy}
              data-testid="forge-git-stage-btn"
              class="w-full h-7 px-2.5 rounded-md border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] disabled:opacity-40 text-[11.5px] font-medium cursor-pointer"
            >
              Stage Selected ({selectedStageFiles.length})
            </button>
          {/if}

          <div class="space-y-1.5 pt-1.5 border-t border-[var(--border)]">
            <input
              value={commitMessage}
              oninput={(e) => forgeStore.setCommitMessage(e.currentTarget.value)}
              data-testid="forge-commit-message"
              aria-label="Commit message"
              placeholder="Commit message..."
              class="w-full h-7 px-2 rounded-md border border-[var(--border)] bg-[var(--code-bg)] text-[11.5px] focus:outline-none focus:border-[var(--accent)]"
            />
            <button
              type="button"
              onclick={initiateShieldCommit}
              disabled={!commitMessage.trim() || ipcBusy}
              data-testid="forge-git-commit-btn"
              class="w-full h-7 px-2.5 rounded-md bg-[var(--accent)] text-[var(--on-accent)] disabled:opacity-40 text-[11.5px] font-medium flex items-center justify-center gap-1 cursor-pointer"
            >
              <GitCommitHorizontal class="w-3.5 h-3.5" />
              Commit (Shield)
            </button>
          </div>
        </div>
      {:else}
        <div class="p-2.5 rounded-lg bg-[var(--surface)] border border-[var(--border)] text-[11.5px] text-[var(--text-muted)] leading-relaxed">
          {gitStatus?.note ?? 'Checking scoped workspace...'}
        </div>
      {/if}
    </div>
  </aside>

  <!-- Scoped Tabs + Accessible Line-Numbered Editor / Diff -->
  <div class="flex-1 min-w-0 flex flex-col overflow-hidden">
    <!-- File Tabs & Actions Bar -->
    <div class="min-h-10 shrink-0 flex flex-wrap items-center justify-between px-3 py-1.5 border-b border-[var(--border)] bg-[var(--surface)] gap-2">
      <div class="flex items-center gap-1 min-w-0 overflow-x-auto" role="tablist" aria-label="Open files">
        {#each openTabs as tab (tab)}
          <div
            class="flex items-center gap-1.5 h-7 px-2.5 rounded-md text-[12px] mono shrink-0 {activeFile === tab
              ? 'bg-[var(--elevated)] text-[var(--text)] border border-[var(--border)]'
              : 'text-[var(--text-muted)] hover:bg-[var(--hover)]'}"
          >
            <button
              type="button"
              role="tab"
              aria-selected={activeFile === tab}
              onclick={() => openFile(tab)}
              class="cursor-pointer flex items-center gap-1.5"
            >
              <span>{tab.split('/').pop()}</span>
              {#if isTabDirty(tab)}
                <span class="text-[var(--warning)]" aria-label="unsaved">●</span>
              {/if}
            </button>
            {#if openTabs.length > 1}
              <button
                type="button"
                onclick={() => closeTab(tab)}
                class="hover:text-[var(--error)] cursor-pointer"
                aria-label={`Close ${tab}`}
              >
                <X class="w-3 h-3" />
              </button>
            {/if}
          </div>
        {/each}
      </div>

      <div class="flex flex-wrap items-center gap-1.5 shrink-0">
        <button
          type="button"
          onclick={() => forgeStore.setViewMode('code')}
          class="h-7 px-2.5 rounded-md text-[11.5px] flex items-center gap-1 cursor-pointer {viewMode === 'code'
            ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
            : 'text-[var(--text-secondary)] hover:bg-[var(--hover)]'}"
        >
          <Code2 class="w-3 h-3" />
          Editor
        </button>
        <button
          type="button"
          onclick={() => forgeStore.setViewMode('diff')}
          class="h-7 px-2.5 rounded-md text-[11.5px] flex items-center gap-1 cursor-pointer {viewMode === 'diff'
            ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
            : 'text-[var(--text-secondary)] hover:bg-[var(--hover)]'}"
        >
          <FileDiff class="w-3 h-3" />
          Diff
        </button>
        <button
          type="button"
          onclick={undoEdit}
          disabled={!activeBuffer || activeBuffer.undoStack.length === 0 || viewMode !== 'code'}
          class="h-7 px-2 rounded-md border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] disabled:opacity-40 text-[11.5px] flex items-center gap-1 cursor-pointer"
          title="Undo (Ctrl+Z)"
          aria-label="Undo"
        >
          <Undo2 class="w-3 h-3" />
        </button>
        <button
          type="button"
          onclick={redoEdit}
          disabled={!activeBuffer || activeBuffer.redoStack.length === 0 || viewMode !== 'code'}
          class="h-7 px-2 rounded-md border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] disabled:opacity-40 text-[11.5px] flex items-center gap-1 cursor-pointer"
          title="Redo (Ctrl+Shift+Z)"
          aria-label="Redo"
        >
          <Redo2 class="w-3 h-3" />
        </button>
        <button
          type="button"
          onclick={() => forgeStore.setTabIndentEnabled(!tabIndentEnabled)}
          aria-pressed={tabIndentEnabled}
          class="h-7 px-2 rounded-md border border-[var(--border)] text-[11px] mono cursor-pointer {tabIndentEnabled
            ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
            : 'bg-[var(--elevated)] text-[var(--text-muted)]'}"
          title="Toggle Tab indent (Esc exits editor)"
        >
          Tab: {tabIndentEnabled ? '2sp' : 'Nav'}
        </button>
        <button
          type="button"
          data-testid="forge-save-btn"
          onclick={initiateShieldSave}
          disabled={!activeBuffer || !isDirty || ipcBusy || !activeBuffer.loadedFromTauri}
          class="h-7 px-2.5 rounded-md bg-[var(--accent)] text-[var(--on-accent)] disabled:opacity-40 text-[11.5px] font-medium flex items-center gap-1 cursor-pointer motion-control"
        >
          <Save class="w-3 h-3" />
          Save (Shield)
        </button>
        {#if activeBuffer?.loadedFromTauri}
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

    {#if pendingApproval}
      <div
        data-testid="forge-shield-approval-banner"
        class="shrink-0 mx-3 mt-2 p-3 rounded-xl border border-[var(--warning)]/60 bg-[var(--surface)] flex flex-wrap items-center justify-between gap-3"
      >
        <div class="space-y-0.5 text-[12px]">
          <div class="flex items-center gap-1.5 font-semibold text-[var(--text)]">
            <ShieldAlert class="w-4 h-4 text-[var(--warning)]" />
            Shield Approval Required · <span class="mono">{pendingApproval.action}</span>
          </div>
          <div class="text-[var(--text-secondary)] mono text-[11px]">
            target: {pendingApproval.resource} · scope: {pendingApproval.scope} · reversible: {pendingApproval.reversible ? 'yes' : 'no'} · sha256: {pendingApproval.contentSha256.slice(0, 16)}…
          </div>
        </div>
        <div class="flex items-center gap-2 shrink-0">
          <button
            type="button"
            onclick={denyPendingApproval}
            disabled={ipcBusy}
            class="h-8 px-3 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12px] cursor-pointer"
          >
            Deny
          </button>
          <button
            type="button"
            onclick={confirmPendingApproval}
            disabled={ipcBusy}
            data-testid="forge-shield-approve-exec"
            class="h-8 px-3 rounded-lg bg-[var(--success)] text-[var(--on-success)] text-[12px] font-medium flex items-center gap-1.5 cursor-pointer"
          >
            <ShieldCheck class="w-3.5 h-3.5" />
            Approve &amp; Execute
          </button>
        </div>
      </div>
    {/if}

    {#if forgeNotice}
      <div
        data-testid="forge-notice"
        class="shrink-0 mx-3 mt-2 px-3 py-2 rounded-lg border text-[12px] flex items-center justify-between gap-2 {forgeNotice.tone === 'error'
          ? 'border-[var(--error)]/60 bg-[var(--error)]/10 text-[var(--error)]'
          : forgeNotice.tone === 'success'
            ? 'border-[var(--success)]/60 bg-[var(--success)]/10 text-[var(--success)]'
            : 'border-[var(--border)] bg-[var(--surface)] text-[var(--text-secondary)]'}"
      >
        <span>{forgeNotice.text}</span>
        <button type="button" onclick={() => forgeStore.clearNotice()} aria-label="Dismiss notice" class="cursor-pointer">
          <X class="w-3.5 h-3.5" />
        </button>
      </div>
    {/if}

    <div class="flex-1 min-h-0 overflow-hidden bg-[var(--code-bg)] flex flex-col">
      {#if loading}
        <div class="p-4 text-[13px] text-[var(--text-muted)]">Loading scoped file...</div>
      {:else if viewMode === 'diff'}
        <div class="flex-1 overflow-auto p-4 space-y-4">
          {#if inMemoryDiff?.hasChanges}
            <div class="space-y-1.5" data-testid="forge-in-memory-diff">
              <div class="text-[11px] font-semibold uppercase tracking-wider text-[var(--accent)]">
                Unsaved In-Memory Draft Diff (+{inMemoryDiff.added} / -{inMemoryDiff.removed})
              </div>
              <div class="mono text-[12px] leading-relaxed">
                {#each inMemoryDiff.unifiedText.split('\n') as line}
                  <div
                    class="px-2 whitespace-pre {line.startsWith('+') && !line.startsWith('+++')
                      ? 'text-[var(--success)] bg-[var(--success)]/10'
                      : line.startsWith('-') && !line.startsWith('---')
                        ? 'text-[var(--error)] bg-[var(--error)]/10'
                        : line.startsWith('@@')
                          ? 'text-[var(--accent)] bg-[var(--accent-soft)]'
                          : line.startsWith('--- ') || line.startsWith('+++ ')
                            ? 'text-[var(--text)] font-semibold'
                            : 'text-[var(--text-secondary)]'}"
                  >
                    {line}
                  </div>
                {/each}
              </div>
            </div>
          {/if}
          {#if diffText.trim()}
            <div class="space-y-1.5">
              {#if inMemoryDiff?.hasChanges}
                <div class="text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                  Saved Repository Git Diff
                </div>
              {/if}
              <div class="mono text-[12px] leading-relaxed">
                {#each diffText.split('\n') as line}
                  <div
                    class="px-2 whitespace-pre {line.startsWith('+') && !line.startsWith('+++')
                      ? 'text-[var(--success)] bg-[var(--success)]/10'
                      : line.startsWith('-') && !line.startsWith('---')
                        ? 'text-[var(--error)] bg-[var(--error)]/10'
                        : line.startsWith('@@')
                          ? 'text-[var(--accent)] bg-[var(--accent-soft)]'
                          : line.startsWith('diff ') || line.startsWith('index ')
                            ? 'text-[var(--text)] font-semibold'
                            : 'text-[var(--text-secondary)]'}"
                  >
                    {line}
                  </div>
                {/each}
              </div>
            </div>
          {:else if !inMemoryDiff?.hasChanges}
            <div class="text-[13px] text-[var(--text-muted)]">
              No uncommitted Git diff for <span class="mono">{activeFile}</span>.
            </div>
          {/if}
        </div>
      {:else if activeBuffer?.loadedFromTauri}
        <div class="flex-1 min-h-0 flex overflow-hidden">
          <div
            bind:this={gutterEl}
            aria-hidden="true"
            class="w-12 shrink-0 overflow-hidden select-none bg-[var(--sidebar)] border-r border-[var(--border)] py-3 px-2 text-right mono text-[12px] leading-[1.6] text-[var(--text-muted)]"
          >
            {#each lineNumbers as ln}
              <div class={ln === cursorLine ? 'text-[var(--accent)] font-semibold' : ''}>{ln}</div>
            {/each}
          </div>
          <textarea
            bind:this={editorEl}
            value={activeBuffer.draftContent}
            oninput={(e) => updateDraft(e.currentTarget.value)}
            onscroll={syncScroll}
            onkeydown={onEditorKeydown}
            onclick={syncCursorStats}
            onkeyup={syncCursorStats}
            readonly={activeBuffer.truncated}
            spellcheck="false"
            aria-label={`Code editor for ${activeFile}`}
            data-testid="forge-code-editor"
            class="flex-1 min-w-0 h-full resize-none bg-transparent py-3 px-4 mono text-[12.5px] leading-[1.6] text-[var(--text)] focus:outline-none whitespace-pre overflow-auto"
          ></textarea>
        </div>
      {:else}
        <div class="p-4 overflow-auto">
          <div class="max-w-[620px] p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-2 text-[13px] text-[var(--text-secondary)]">
            <div class="font-medium text-[var(--text)] flex items-center gap-2">
              <Lock class="w-4 h-4 text-[var(--accent)]" />
              Scoped Forge Workspace Not Attached
            </div>
            <p class="leading-relaxed">
              {activeBuffer?.error ?? 'Launch Orchestra with ORCHESTRA_WORKSPACE_ROOT set to an authorized repository to browse, edit, and stage files with Shield approval.'}
            </p>
            <p class="text-[12px] text-[var(--text-muted)]">
              Browser preview never fabricates disk writes or Git commits.
            </p>
          </div>
        </div>
      {/if}
    </div>

    <!-- Honest Offline Tooling & Status Footer -->
    <div class="min-h-9 shrink-0 px-4 py-1.5 border-t border-[var(--border)] bg-[var(--surface)] flex flex-wrap items-center justify-between gap-2 text-[11.5px] text-[var(--text-muted)]">
      <div class="flex flex-wrap items-center gap-3">
        <span class="flex items-center gap-1.5">
          <Terminal class="w-3.5 h-3.5 text-[var(--warning)]" />
          <code>portable-pty</code> + <code>@xterm/xterm</code> unavailable offline (no shell bridge).
        </span>
        <span>·</span>
        <span>
          <code>monaco-editor</code> not installed in offline <code>node_modules</code> (built-in accessible editor active).
        </span>
      </div>
      {#if activeBuffer?.loadedFromTauri}
        <span class="mono text-[11px] shrink-0">
          {activeFile} · Ln {cursorLine}, Col {cursorCol} · {activeBuffer.lineCount} lines · {draftBytes} B
        </span>
      {/if}
    </div>
  </div>
</div>
