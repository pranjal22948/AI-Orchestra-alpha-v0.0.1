<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import {
    ArrowDown,
    Check,
    ChevronDown,
    ChevronRight,
    Copy,
    Folder,
    FolderPlus,
    Mic,
    Pencil,
    Pin,
    Plus,
    RotateCcw,
    Search,
    Send,
    Square,
    Trash2,
    X
  } from 'lucide-svelte';
  import {
    appStore,
    filterConversations,
    groupConversationsByFolder
  } from '../lib/stores/app.svelte';
  import {
    emergencyStop,
    listModels,
    submitChat,
    type ChatTokenEvent,
    type DiscoveredModel
  } from '../lib/services/backend';
  import { renderSafeMarkdown } from '../lib/utils/sanitize';
  import { computeVirtualWindow } from '../lib/utils/motion';

  const MAX_STREAM_CHARS = 128 * 1024;
  let feedScrollTop = $state(0);
  let feedViewportH = $state(720);
  let draggingConvId = $state<string | null>(null);

  let search = $state('');
  let folderFilter = $state<string>('ALL');
  let newFolderOpen = $state(false);
  let newFolderName = $state('');
  let draft = $state('');
  let copiedId = $state<string | null>(null);
  let feedEl = $state<HTMLDivElement | null>(null);
  let isComposing = $state(false);
  let showScrollBottom = $state(false);
  let editingId = $state<string | null>(null);
  let editingTitle = $state('');
  let editingMsgId = $state<string | null>(null);
  let editingMsgText = $state('');
  let expandedDetails = $state<Record<string, boolean>>({});
  let discoveredModels = $state<DiscoveredModel[]>([]);
  let streamingText = $state('');
  let activeRequestId = $state<string | null>(null);
  let activeStreamConvId = $state<string | null>(null);
  let cancelledRequestId: string | null = null;
  let pendingChunk = '';
  let rafId = 0;
  let copyTimer: ReturnType<typeof setTimeout> | null = null;
  let disposed = false;
  let unlistenToken: (() => void) | null = null;

  function flushStreamChunk() {
    rafId = 0;
    if (!pendingChunk) return;
    if (streamingText.length < MAX_STREAM_CHARS) {
      const remaining = MAX_STREAM_CHARS - streamingText.length;
      streamingText += pendingChunk.slice(0, remaining);
    }
    pendingChunk = '';
    if (!showScrollBottom && active.id === activeStreamConvId) {
      feedEl?.scrollTo({ top: feedEl.scrollHeight });
    }
  }

  onMount(() => {
    disposed = false;
    listModels()
      .then((models) => {
        if (disposed) return;
        discoveredModels = models;
        if (models.length > 0 && !models.some((m) => m.name === appStore.selectedModel)) {
          appStore.selectedModel = models[0].name;
        }
      })
      .catch(() => {});

    if (typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {
      import('@tauri-apps/api/event')
        .then(({ listen }) =>
          listen<ChatTokenEvent>('chat-token', (ev) => {
            if (disposed || !ev.payload?.text) return;
            if (!activeRequestId || ev.payload.requestId !== activeRequestId) return;
            if (ev.payload.conversationId && ev.payload.conversationId !== activeStreamConvId) {
              return;
            }
            pendingChunk += ev.payload.text;
            if (!rafId) rafId = requestAnimationFrame(flushStreamChunk);
          })
        )
        .then((un) => {
          if (disposed) {
            un();
          } else {
            unlistenToken = un;
          }
        })
        .catch(() => {});
    }
  });

  onDestroy(() => {
    disposed = true;
    if (rafId) {
      cancelAnimationFrame(rafId);
      rafId = 0;
    }
    if (copyTimer) {
      clearTimeout(copyTimer);
      copyTimer = null;
    }
    unlistenToken?.();
    unlistenToken = null;
  });

  function startRename(id: string, currentTitle: string) {
    editingId = id;
    editingTitle = currentTitle;
  }

  function commitRename() {
    if (editingId && editingTitle.trim()) {
      appStore.renameConversation(editingId, editingTitle);
    }
    editingId = null;
    editingTitle = '';
  }

  function addFolder() {
    const trimmed = newFolderName.trim();
    if (trimmed) {
      const created = appStore.createProjectFolder(trimmed);
      folderFilter = created;
    }
    newFolderName = '';
    newFolderOpen = false;
  }

  function startEditMessage(msgId: string, content: string) {
    if (appStore.busy) return;
    editingMsgId = msgId;
    editingMsgText = content;
  }

  function cancelEditMessage() {
    editingMsgId = null;
    editingMsgText = '';
  }

  async function saveAndResendMessage(msgId: string) {
    if (appStore.busy) return;
    const text = editingMsgText.trim();
    if (!text) return;
    const ok = appStore.editUserMessageForResend(active.id, msgId, text);
    editingMsgId = null;
    editingMsgText = '';
    if (ok) {
      await send(text, { skipUserPush: true });
    }
  }

  async function regenerateAssistant(assistantMsgId: string) {
    if (appStore.busy) return;
    const prompt = appStore.prepareRegenerateAssistant(active.id, assistantMsgId);
    if (prompt) {
      await send(prompt, { skipUserPush: true });
    }
  }

  function toggleDetails(id: string) {
    expandedDetails = { ...expandedDetails, [id]: !expandedDetails[id] };
  }

  function onFeedScroll() {
    if (!feedEl) return;
    feedScrollTop = feedEl.scrollTop;
    feedViewportH = feedEl.clientHeight || 720;
    const dist = feedEl.scrollHeight - feedEl.scrollTop - feedEl.clientHeight;
    showScrollBottom = dist > 120;
  }

  const virtualWin = $derived(
    computeVirtualWindow(active.messages.length, feedScrollTop, feedViewportH, 108, 10)
  );
  const renderedMessages = $derived(
    active.messages.slice(virtualWin.start, virtualWin.end)
  );

  function scrollToBottom() {
    feedEl?.scrollTo({ top: feedEl.scrollHeight, behavior: 'smooth' });
    showScrollBottom = false;
  }

  const filteredConversations = $derived(
    filterConversations(
      appStore.conversations,
      appStore.conversationFolders,
      search,
      folderFilter
    )
  );
  const pinnedConversations = $derived(filteredConversations.filter((c) => c.pinned));
  const recentConversations = $derived(filteredConversations.filter((c) => !c.pinned));
  const groupedRecent = $derived(
    groupConversationsByFolder(recentConversations, appStore.conversationFolders)
  );

  const active = $derived(appStore.activeConversation);
  const activeFolder = $derived(appStore.getConversationFolder(active.id));

  async function send(overridePrompt?: string, opts?: { skipUserPush?: boolean }) {
    const prompt = (overridePrompt ?? draft).trim();
    if (!prompt || appStore.busy) return;
    if (!overridePrompt && !opts?.skipUserPush) draft = '';
    const convId = active.id;
    const reqId = `chat-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 7)}`;

    if (!opts?.skipUserPush) {
      appStore.pushMessage(convId, {
        id: `u-${Date.now()}-${Math.random().toString(36).slice(2, 5)}`,
        role: 'user',
        content: prompt,
        timestamp: new Date().toISOString()
      });
    }
    activeRequestId = reqId;
    activeStreamConvId = convId;
    cancelledRequestId = null;
    const lowerPrompt = prompt.toLowerCase();
    appStore.busy = true;
    appStore.statusText =
      lowerPrompt.includes('web') || lowerPrompt.includes('rtx 5090') || lowerPrompt.includes('price')
        ? 'Searching the web…'
        : lowerPrompt.includes('remember') || lowerPrompt.includes('preferred')
          ? 'Updating persistent memory…'
          : 'Preparing your response…';
    streamingText = '';
    pendingChunk = '';
    queueMicrotask(() => {
      if (active.id === convId) {
        feedEl?.scrollTo({ top: feedEl.scrollHeight, behavior: 'smooth' });
      }
    });

    try {
      const recentHistory = active.messages
        .slice(-7, -1)
        .map((m) => ({ role: m.role, content: m.content.slice(0, 800) }));
      const res = await submitChat(
        prompt,
        appStore.routingMode,
        appStore.selectedModel,
        appStore.profile,
        { requestId: reqId, conversationId: convId, history: recentHistory }
      );
      if (rafId) {
        cancelAnimationFrame(rafId);
        rafId = 0;
      }
      flushStreamChunk();
      const wasCancelled = res.status === 'cancelled' || cancelledRequestId === reqId;
      const finalStatus = wasCancelled ? 'cancelled' : res.status;
      const partialOrAnswer = streamingText || res.answer;
      const content = wasCancelled
        ? partialOrAnswer || 'Generation stopped by user.'
        : res.answer || streamingText || `(${res.status}) ${res.verification}`;

      appStore.pushMessage(convId, {
        id: `a-${Date.now()}-${Math.random().toString(36).slice(2, 5)}`,
        role: 'assistant',
        content,
        timestamp: new Date().toISOString(),
        backend: res.backend,
        status: finalStatus,
        durationMs: res.durationMs,
        tokensUsed: res.tokensUsed ?? null,
        verification: res.verification,
        shieldEffect: res.shieldEffect,
        intent: res.intent,
        tokenBudget: res.tokenBudget,
        truncated: res.truncated,
        toolCalls: res.toolCalls,
        sources: res.sources,
        admission: res.admission,
        memoriesUsed: res.memoriesUsed
      });
      appStore.statusText = wasCancelled ? 'Stopped' : 'Ready';
    } catch (e) {
      const wasCancelled = cancelledRequestId === reqId;
      if (rafId) {
        cancelAnimationFrame(rafId);
        rafId = 0;
      }
      flushStreamChunk();
      appStore.pushMessage(convId, {
        id: `e-${Date.now()}-${Math.random().toString(36).slice(2, 5)}`,
        role: 'assistant',
        content: wasCancelled
          ? streamingText || 'Generation stopped by user.'
          : `Error: ${e instanceof Error ? e.message : String(e)}`,
        timestamp: new Date().toISOString(),
        status: wasCancelled ? 'cancelled' : 'error',
        tokensUsed: null,
        verification: wasCancelled ? 'unverified (cancelled mid-stream)' : 'not performed'
      });
      appStore.statusText = wasCancelled ? 'Stopped' : 'Error';
    } finally {
      if (activeRequestId === reqId) {
        activeRequestId = null;
        activeStreamConvId = null;
        streamingText = '';
        pendingChunk = '';
        appStore.busy = false;
      }
      if (active.id === convId) {
        queueMicrotask(() => feedEl?.scrollTo({ top: feedEl.scrollHeight, behavior: 'smooth' }));
      }
    }
  }

  async function stop() {
    const reqId = activeRequestId;
    cancelledRequestId = reqId;
    if (rafId) {
      cancelAnimationFrame(rafId);
      rafId = 0;
    }
    flushStreamChunk();
    appStore.statusText = 'Stopped';
    await emergencyStop(reqId ?? undefined);
    appStore.busy = false;
    appStore.statusText = 'Stopped';
  }

  async function copy(id: string, text: string) {
    try {
      await navigator.clipboard.writeText(text);
      copiedId = id;
      if (copyTimer) clearTimeout(copyTimer);
      copyTimer = setTimeout(() => {
        copyTimer = null;
        if (copiedId === id) copiedId = null;
      }, 1500);
    } catch {
      // ignore clipboard errors in headless mode
    }
  }

  function onComposerKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey && !isComposing) {
      e.preventDefault();
      send();
    }
  }
</script>

<div class="flex flex-1 min-h-0 overflow-hidden">
  <!-- Contextual Conversation Sidebar (248px) -->
  <aside
    class="w-[244px] xl:w-[264px] shrink-0 flex flex-col border-r border-[var(--border)] bg-[var(--sidebar)]"
    aria-label="Conversation history"
  >
    <div class="p-3 space-y-2 border-b border-[var(--border)]">
      <div class="flex items-center gap-1.5">
        <button
          type="button"
          data-testid="chat-new"
          onclick={() => appStore.createConversation(undefined, folderFilter === 'ALL' ? undefined : folderFilter)}
          class="flex-1 h-9 px-3 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--hover)] flex items-center justify-center gap-2 text-[13px] font-medium motion-control cursor-pointer"
        >
          <Plus class="w-4 h-4 text-[var(--accent)]" />
          New Chat
        </button>
        <button
          type="button"
          data-testid="chat-new-folder-toggle"
          onclick={() => (newFolderOpen = !newFolderOpen)}
          class="w-9 h-9 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--hover)] flex items-center justify-center text-[var(--text-secondary)] motion-control cursor-pointer"
          title="New project folder"
          aria-label="New project folder"
        >
          <FolderPlus class="w-4 h-4" />
        </button>
      </div>

      {#if newFolderOpen}
        <div class="flex items-center gap-1.5">
          <input
            bind:value={newFolderName}
            data-testid="chat-new-folder-input"
            placeholder="Folder name..."
            onkeydown={(e) => {
              if (e.key === 'Enter') addFolder();
              if (e.key === 'Escape') newFolderOpen = false;
            }}
            class="flex-1 min-w-0 h-8 px-2.5 rounded-lg border border-[var(--accent)] bg-[var(--surface)] text-[12px] focus:outline-none"
          />
          <button
            type="button"
            data-testid="chat-new-folder-save"
            onclick={addFolder}
            class="h-8 px-2.5 rounded-lg bg-[var(--accent)] text-[var(--on-accent)] text-[12px] font-medium cursor-pointer"
          >
            Add
          </button>
        </div>
      {/if}

      <div class="flex items-center gap-2 h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--surface)]">
        <Search class="w-3.5 h-3.5 text-[var(--text-muted)] shrink-0" />
        <input
          bind:value={search}
          data-testid="chat-search"
          aria-label="Search conversations"
          placeholder="Search chats &amp; messages..."
          class="flex-1 min-w-0 bg-transparent text-[12.5px] text-[var(--text)] placeholder:text-[var(--text-muted)] focus:outline-none"
        />
      </div>

      <div class="flex items-center gap-1.5 overflow-x-auto pb-0.5" role="tablist" aria-label="Project folders">
        <button
          type="button"
          role="tab"
          aria-selected={folderFilter === 'ALL'}
          onclick={() => (folderFilter = 'ALL')}
          class="h-6 px-2 rounded-md text-[11px] font-medium shrink-0 cursor-pointer {folderFilter === 'ALL'
            ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
            : 'text-[var(--text-secondary)] hover:bg-[var(--hover)]'}"
        >
          All
        </button>
        {#each appStore.projectFolders as folder}
          <button
            type="button"
            role="tab"
            aria-selected={folderFilter === folder}
            onclick={() => (folderFilter = folder)}
            class="h-6 px-2 rounded-md text-[11px] font-medium shrink-0 cursor-pointer {folderFilter === folder
              ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
              : 'text-[var(--text-secondary)] hover:bg-[var(--hover)]'}"
          >
            {folder}
          </button>
        {/each}
      </div>
    </div>

    <div class="flex-1 overflow-y-auto p-2 space-y-3">
      {#if pinnedConversations.length > 0}
        <div class="space-y-1">
          <div class="px-2.5 text-[10.5px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
            Pinned
          </div>
          {#each pinnedConversations as conv (conv.id)}
            <div
              class="group flex items-center gap-1 rounded-lg px-2 h-9 transition-colors {conv.id === active.id
                ? 'bg-[var(--accent-soft)] text-[var(--text)]'
                : 'text-[var(--text-secondary)] hover:bg-[var(--hover)]'}"
            >
              {#if editingId === conv.id}
                <input
                  bind:value={editingTitle}
                  onblur={commitRename}
                  onkeydown={(e) => {
                    if (e.key === 'Enter') commitRename();
                    if (e.key === 'Escape') editingId = null;
                  }}
                  class="flex-1 min-w-0 bg-[var(--surface)] border border-[var(--accent)] rounded px-1.5 py-0.5 text-[12.5px] text-[var(--text)] focus:outline-none"
                />
              {:else}
                <button
                  type="button"
                  onclick={() => (appStore.activeConversationId = conv.id)}
                  ondblclick={() => startRename(conv.id, conv.title)}
                  class="flex-1 min-w-0 text-left truncate text-[13px] cursor-pointer"
                >
                  {conv.title}
                </button>
              {/if}
              <button
                type="button"
                onclick={() => appStore.togglePinConversation(conv.id)}
                class="opacity-80 group-hover:opacity-100 w-6 h-6 rounded flex items-center justify-center text-[var(--accent)] cursor-pointer"
                aria-label="Unpin conversation"
                title="Unpin"
              >
                <Pin class="w-3 h-3" />
              </button>
              <button
                type="button"
                onclick={() => startRename(conv.id, conv.title)}
                class="opacity-0 group-hover:opacity-100 focus-visible:opacity-100 w-6 h-6 rounded flex items-center justify-center hover:text-[var(--text)] cursor-pointer"
                aria-label="Rename conversation"
                title="Rename"
              >
                <Pencil class="w-3 h-3" />
              </button>
              <button
                type="button"
                onclick={() => appStore.deleteConversation(conv.id)}
                class="opacity-0 group-hover:opacity-100 focus-visible:opacity-100 w-6 h-6 rounded flex items-center justify-center hover:text-[var(--error)] cursor-pointer"
                aria-label="Delete conversation"
                title="Delete"
              >
                <Trash2 class="w-3 h-3" />
              </button>
            </div>
          {/each}
        </div>
      {/if}

      {#each groupedRecent as group (group.folder)}
        <div class="space-y-1">
          <div class="px-2.5 flex items-center gap-1.5 text-[10.5px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
            <Folder class="w-3 h-3" />
            <span class="truncate">{group.folder}</span>
          </div>
          {#each group.items as conv (conv.id)}
            <div
              draggable="true"
              ondragstart={() => (draggingConvId = conv.id)}
              ondragover={(e) => e.preventDefault()}
              ondrop={() => {
                if (draggingConvId && draggingConvId !== conv.id) {
                  appStore.reorderConversation(draggingConvId, conv.id);
                }
                draggingConvId = null;
              }}
              onkeydown={(e) => {
                if (e.altKey && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) {
                  e.preventDefault();
                  const idx = appStore.conversations.findIndex((c) => c.id === conv.id);
                  const targetIdx = e.key === 'ArrowUp' ? idx - 1 : idx + 1;
                  if (idx >= 0 && targetIdx >= 0 && targetIdx < appStore.conversations.length) {
                    appStore.reorderConversation(conv.id, appStore.conversations[targetIdx].id);
                  }
                }
              }}
              role="listitem"
              class="group flex items-center gap-1 rounded-lg px-2 h-9 transition-colors {conv.id === active.id
                ? 'bg-[var(--accent-soft)] text-[var(--text)]'
                : 'text-[var(--text-secondary)] hover:bg-[var(--hover)]'}"
            >
              {#if editingId === conv.id}
                <input
                  bind:value={editingTitle}
                  onblur={commitRename}
                  onkeydown={(e) => {
                    if (e.key === 'Enter') commitRename();
                    if (e.key === 'Escape') editingId = null;
                  }}
                  class="flex-1 min-w-0 bg-[var(--surface)] border border-[var(--accent)] rounded px-1.5 py-0.5 text-[12.5px] text-[var(--text)] focus:outline-none"
                />
              {:else}
                <button
                  type="button"
                  onclick={() => (appStore.activeConversationId = conv.id)}
                  ondblclick={() => startRename(conv.id, conv.title)}
                  class="flex-1 min-w-0 text-left truncate text-[13px] cursor-pointer"
                >
                  {conv.title}
                </button>
              {/if}
              <button
                type="button"
                onclick={() => appStore.togglePinConversation(conv.id)}
                class="opacity-0 group-hover:opacity-100 focus-visible:opacity-100 w-6 h-6 rounded flex items-center justify-center hover:text-[var(--accent)] cursor-pointer"
                aria-label="Pin conversation"
                title="Pin"
              >
                <Pin class="w-3 h-3" />
              </button>
              <button
                type="button"
                onclick={() => startRename(conv.id, conv.title)}
                class="opacity-0 group-hover:opacity-100 focus-visible:opacity-100 w-6 h-6 rounded flex items-center justify-center hover:text-[var(--text)] cursor-pointer"
                aria-label="Rename conversation"
                title="Rename"
              >
                <Pencil class="w-3 h-3" />
              </button>
              <button
                type="button"
                onclick={() => appStore.deleteConversation(conv.id)}
                class="opacity-0 group-hover:opacity-100 focus-visible:opacity-100 w-6 h-6 rounded flex items-center justify-center hover:text-[var(--error)] cursor-pointer"
                aria-label="Delete conversation"
                title="Delete"
              >
                <Trash2 class="w-3 h-3" />
              </button>
            </div>
          {/each}
        </div>
      {/each}

      {#if filteredConversations.length === 0}
        <div class="px-3 py-6 text-center text-[12px] text-[var(--text-muted)]">
          No matching conversations.
        </div>
      {/if}
    </div>
  </aside>

  <!-- Central Full-Height Conversation Timeline + Bottom Composer -->
  <div class="relative flex-1 min-w-0 flex flex-col overflow-hidden">
    <!-- Conversation header with folder assignment -->
    <div class="h-10 shrink-0 px-6 border-b border-[var(--border)] bg-[var(--surface)] flex items-center justify-between gap-3">
      <div class="flex items-center gap-2 min-w-0">
        <span class="text-[13px] font-medium truncate text-[var(--text)]">{active.title}</span>
        {#if appStore.busy && activeStreamConvId && activeStreamConvId !== active.id}
          <span class="text-[11px] px-2 py-0.5 rounded bg-[var(--accent-soft)] text-[var(--accent)] shrink-0">
            Streaming in another conversation
          </span>
        {/if}
      </div>
      <div class="flex items-center gap-2 shrink-0">
        <label class="text-[11.5px] text-[var(--text-muted)] flex items-center gap-1.5">
          <Folder class="w-3.5 h-3.5" />
          <span>Folder</span>
          <select
            value={activeFolder}
            onchange={(e) => appStore.setConversationFolder(active.id, e.currentTarget.value)}
            data-testid="chat-active-folder"
            aria-label="Conversation project folder"
            class="h-7 px-2 rounded-md border border-[var(--border)] bg-[var(--elevated)] text-[11.5px] text-[var(--text)] cursor-pointer"
          >
            {#each appStore.projectFolders as folder}
              <option value={folder}>{folder}</option>
            {/each}
          </select>
        </label>
      </div>
    </div>

    <div bind:this={feedEl} onscroll={onFeedScroll} class="flex-1 overflow-y-auto px-6 py-6" data-testid="chat-timeline">
      <div class="max-w-[850px] mx-auto space-y-5">
        {#if active.messages.length === 0}
          <div class="pt-[12vh] text-center space-y-4">
            <div class="mx-auto w-12 h-12 rounded-2xl bg-[var(--accent-soft)] border border-[var(--accent)]/30 flex items-center justify-center">
              <svg viewBox="0 0 128 128" class="w-7 h-7" aria-hidden="true">
                <circle cx="64" cy="64" r="40" fill="none" stroke="currentColor" stroke-width="9" class="text-[var(--accent)]" />
                <circle cx="64" cy="34" r="9" fill="currentColor" class="text-[var(--accent)]" />
                <circle cx="38" cy="80" r="9" fill="currentColor" />
                <circle cx="90" cy="80" r="9" fill="currentColor" />
              </svg>
            </div>
            <h1 class="text-[26px] font-semibold tracking-tight text-[var(--text)]">
              How can I help today?
            </h1>
            <p class="text-[14.5px] text-[var(--text-secondary)] max-w-[460px] mx-auto leading-relaxed">
              Ask a question, run a verified calculation, or switch models locally with private hardware-aware routing.
            </p>
            <div class="flex flex-wrap justify-center gap-2 pt-2">
              {#each ['Compute 42 * 13', 'What is 15% of 240', 'Answer with only the capital city of France.'] as starter}
                <button
                  type="button"
                  onclick={() => send(starter)}
                  class="h-9 px-3.5 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--elevated)] hover:border-[var(--accent)]/60 text-[13px] text-[var(--text-secondary)] hover:text-[var(--text)] motion-control cursor-pointer"
                >
                  {starter}
                </button>
              {/each}
            </div>
          </div>
        {:else}
          {#if virtualWin.virtualized}
            <div class="text-center text-[11px] text-[var(--text-muted)] pb-1" data-testid="chat-virtualized-status">
              Windowed virtualization active · rendering {renderedMessages.length} of {active.messages.length} messages (rows {virtualWin.start + 1}–{virtualWin.end})
            </div>
          {/if}
          {#if virtualWin.topPadPx > 0}
            <div style="height: {virtualWin.topPadPx}px;" aria-hidden="true"></div>
          {/if}
          {#each renderedMessages as msg (msg.id)}
            {#if msg.role === 'user'}
              <div class="flex flex-col items-end gap-1.5 motion-message">
                {#if editingMsgId === msg.id}
                  <div class="w-full max-w-[85%] rounded-2xl border border-[var(--accent)] bg-[var(--surface)] p-3 space-y-2">
                    <textarea
                      bind:value={editingMsgText}
                      rows="3"
                      aria-label="Edit message"
                      data-testid={`chat-edit-input-${msg.id}`}
                      class="w-full resize-y bg-transparent text-[14.5px] text-[var(--text)] focus:outline-none leading-relaxed"
                    ></textarea>
                    <div class="flex items-center justify-end gap-2">
                      <button
                        type="button"
                        onclick={cancelEditMessage}
                        class="h-7 px-2.5 rounded-md border border-[var(--border)] text-[12px] text-[var(--text-secondary)] hover:bg-[var(--hover)] flex items-center gap-1 cursor-pointer"
                      >
                        <X class="w-3 h-3" />
                        Cancel
                      </button>
                      <button
                        type="button"
                        onclick={() => saveAndResendMessage(msg.id)}
                        disabled={!editingMsgText.trim() || appStore.busy}
                        data-testid={`chat-edit-save-${msg.id}`}
                        class="h-7 px-3 rounded-md bg-[var(--accent)] text-[var(--on-accent)] text-[12px] font-medium flex items-center gap-1 disabled:opacity-40 cursor-pointer"
                      >
                        <Send class="w-3 h-3" />
                        Save &amp; Resend
                      </button>
                    </div>
                  </div>
                {:else}
                  <div class="group max-w-[80%] flex flex-col items-end gap-1">
                    <div
                      class="px-4 py-2.5 rounded-2xl bg-[var(--elevated)] border border-[var(--border)] text-[15px] leading-relaxed text-[var(--text)] whitespace-pre-wrap"
                    >
                      {msg.content}
                    </div>
                    <button
                      type="button"
                      onclick={() => startEditMessage(msg.id, msg.content)}
                      disabled={appStore.busy}
                      data-testid={`chat-edit-msg-${msg.id}`}
                      class="opacity-70 group-hover:opacity-100 focus-visible:opacity-100 text-[11.5px] text-[var(--text-muted)] hover:text-[var(--text)] flex items-center gap-1 disabled:opacity-40 cursor-pointer"
                    >
                      <Pencil class="w-3 h-3" />
                      Edit &amp; Resend
                    </button>
                  </div>
                {/if}
              </div>
            {:else}
              <div class="space-y-1.5 motion-message">
                {#if msg.toolCalls && msg.toolCalls.length > 0}
                  <div class="flex flex-wrap gap-1.5 text-[11px] mono">
                    {#each msg.toolCalls as tc}
                      <span
                        class="px-2 py-0.5 rounded-md border border-[var(--border)] bg-[var(--surface)] text-[var(--text-secondary)]"
                        title={tc.detail}
                      >
                        {tc.tool}: <span class={tc.status === 'ok' ? 'text-[var(--success)]' : 'text-[var(--warning)]'}>{tc.status}</span>
                        {#if tc.duration_ms !== undefined} ({tc.duration_ms}ms){/if}
                      </span>
                    {/each}
                  </div>
                {/if}
                <div class="orch-prose text-[15px] leading-relaxed text-[var(--text)]">
                  {@html renderSafeMarkdown(msg.content)}
                </div>
                {#if msg.sources && msg.sources.length > 0}
                  <div class="p-2 rounded-lg border border-[var(--border)] bg-[var(--surface)] space-y-1 text-[11.5px]">
                    <div class="font-medium text-[var(--text-secondary)]">Verified Live Sources ({msg.sources.length})</div>
                    {#each msg.sources as src}
                      <div class="truncate">
                        <a href={src.url} target="_blank" rel="noopener noreferrer" class="text-[var(--accent)] hover:underline">
                          {src.title}
                        </a>
                        {#if src.provider}
                          <span class="mono text-[10.5px] text-[var(--text-muted)]"> · {src.provider}</span>
                        {/if}
                      </div>
                    {/each}
                  </div>
                {/if}
                {#if msg.truncated}
                  <div class="flex items-center gap-2 text-[11.5px] text-[var(--warning)]">
                    <span>Response reached task token budget ({msg.tokenBudget ?? 'bounded'}).</span>
                    <button
                      type="button"
                      disabled={appStore.busy}
                      onclick={() => send('Continue from where you stopped.')}
                      class="px-2 py-0.5 rounded border border-[var(--accent)] text-[var(--accent)] hover:bg-[var(--accent-soft)] cursor-pointer"
                    >
                      Continue
                    </button>
                  </div>
                {/if}
                <div class="flex flex-wrap items-center gap-3 text-[11.5px] text-[var(--text-muted)]">
                  {#if msg.verification}
                    <span
                      class={msg.verification.startsWith('verified')
                        ? 'text-[var(--success)]'
                        : 'text-[var(--text-muted)]'}
                    >
                      {msg.verification}
                    </span>
                  {/if}
                  {#if msg.status === 'blocked'}
                    <button
                      type="button"
                      disabled={appStore.busy}
                      onclick={() => regenerateAssistant(msg.id)}
                      class="px-2 py-0.5 rounded border border-[var(--accent)] text-[var(--accent)] hover:bg-[var(--accent-soft)] cursor-pointer"
                    >
                      Retry
                    </button>
                  {/if}
                  <button
                    type="button"
                    onclick={() => copy(msg.id, msg.content)}
                    class="flex items-center gap-1 hover:text-[var(--text)] cursor-pointer"
                  >
                    {#if copiedId === msg.id}
                      <Check class="w-3 h-3 text-[var(--success)]" />
                    {:else}
                      <Copy class="w-3 h-3" />
                    {/if}
                    Copy
                  </button>
                  <button
                    type="button"
                    disabled={appStore.busy}
                    onclick={() => regenerateAssistant(msg.id)}
                    data-testid={`chat-regen-msg-${msg.id}`}
                    class="flex items-center gap-1 hover:text-[var(--text)] disabled:opacity-40 cursor-pointer"
                  >
                    <RotateCcw class="w-3 h-3" />
                    Regenerate
                  </button>
                  <button
                    type="button"
                    onclick={() => toggleDetails(msg.id)}
                    class="flex items-center gap-0.5 hover:text-[var(--text)] cursor-pointer"
                    data-testid="chat-msg-details-toggle"
                  >
                    {#if expandedDetails[msg.id]}
                      <ChevronDown class="w-3 h-3" />
                    {:else}
                      <ChevronRight class="w-3 h-3" />
                    {/if}
                    Details
                  </button>
                </div>
                {#if expandedDetails[msg.id]}
                  <div class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--surface)] grid grid-cols-2 sm:grid-cols-3 gap-x-4 gap-y-1.5 text-[11px] mono text-[var(--text-secondary)]">
                    <div><span class="text-[var(--text-muted)]">status:</span> {msg.status ?? 'n/a'}</div>
                    <div><span class="text-[var(--text-muted)]">shield:</span> {msg.shieldEffect ?? 'n/a'}</div>
                    <div><span class="text-[var(--text-muted)]">backend:</span> {msg.backend ?? 'n/a'}</div>
                    <div><span class="text-[var(--text-muted)]">duration:</span> {msg.durationMs !== undefined ? `${msg.durationMs} ms` : 'n/a'}</div>
                    <div><span class="text-[var(--text-muted)]">tokens:</span> {msg.tokensUsed ?? 'n/a'}</div>
                    <div><span class="text-[var(--text-muted)]">time:</span> {msg.timestamp.slice(11, 19)}</div>
                  </div>
                {/if}
              </div>
            {/if}
          {/each}
          {#if virtualWin.bottomPadPx > 0}
            <div style="height: {virtualWin.bottomPadPx}px;" aria-hidden="true"></div>
          {/if}
          {#if appStore.busy && active.id === activeStreamConvId}
            <div class="space-y-1.5 motion-message" data-testid="chat-streaming-bubble">
              <div class="orch-prose text-[15px] leading-relaxed text-[var(--text)]">
                {#if streamingText}
                  {@html renderSafeMarkdown(streamingText)}
                {:else}
                  <span class="text-[var(--text-muted)]">Waiting for local stream...</span>
                {/if}
                <span class="inline-block w-2 h-4 ml-1 align-middle bg-[var(--accent)] animate-pulse"></span>
              </div>
            </div>
          {/if}
        {/if}
      </div>
    </div>

    {#if showScrollBottom}
      <button
        type="button"
        onclick={scrollToBottom}
        class="self-center mb-1 h-7 px-3 rounded-full border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[11.5px] text-[var(--text-secondary)] flex items-center gap-1 shadow-md cursor-pointer"
        data-testid="chat-scroll-bottom"
      >
        <ArrowDown class="w-3 h-3" />
        Latest messages
      </button>
    {/if}

    <!-- Bottom-Anchored Composer -->
    <div class="shrink-0 px-6 pb-4 pt-2">
      <div
        class="max-w-[850px] mx-auto rounded-2xl border border-[var(--border)] bg-[var(--surface)] p-3 focus-within:border-[var(--accent)] transition-colors"
      >
        <textarea
          bind:value={draft}
          onkeydown={onComposerKeydown}
          oncompositionstart={() => (isComposing = true)}
          oncompositionend={() => (isComposing = false)}
          rows="2"
          data-testid="chat-composer"
          aria-label="Message AI Orchestra"
          placeholder="Message AI Orchestra... (Enter to send, Shift+Enter for newline)"
          class="w-full resize-none bg-transparent text-[15px] text-[var(--text)] placeholder:text-[var(--text-muted)] focus:outline-none leading-relaxed"
        ></textarea>
        <div class="flex flex-wrap items-center justify-between gap-2 pt-2">
          <div class="flex flex-wrap items-center gap-2">
            <select
              bind:value={appStore.routingMode}
              data-testid="chat-routing"
              class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] text-[12px] text-[var(--text-secondary)] cursor-pointer"
              aria-label="Routing mode"
              title="Operational local/deterministic routing modes only; cloud APIs are unconfigured."
            >
              <option value="automatic">Automatic (Governor)</option>
              <option value="local_only">Local Only</option>
              <option value="local_first">Local First</option>
              <option value="cloud_only" disabled>Cloud Only (unavailable: no cloud API configured)</option>
              <option value="cloud_supervised" disabled>Cloud-supervised (unavailable: no cloud API configured)</option>
            </select>
            <select
              bind:value={appStore.selectedModel}
              data-testid="chat-model"
              class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] text-[12px] text-[var(--text-secondary)] mono cursor-pointer"
              aria-label="Model"
            >
              {#if discoveredModels.length > 0}
                {#each discoveredModels as m}
                  <option value={m.name}>{m.name} (installed)</option>
                {/each}
              {:else}
                <option value="qwen2.5:0.5b">qwen2.5:0.5b (local)</option>
                <option value="llama3.2:1b" disabled>llama3.2:1b (not pulled)</option>
              {/if}
            </select>
          </div>
          <div class="flex items-center gap-1.5">
            <button
              type="button"
              data-testid="chat-jarvis-mic"
              onclick={() => (appStore.workspace = 'jarvis')}
              title="Open JARVIS Voice Mode"
              aria-label="Open JARVIS Voice Mode"
              class="w-8 h-8 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] hover:text-[var(--accent)] flex items-center justify-center motion-control cursor-pointer"
            >
              <Mic class="w-3.5 h-3.5" />
            </button>
            {#if appStore.busy}
              <button
                type="button"
                data-testid="chat-stop"
                onclick={stop}
                class="h-8 px-3 rounded-lg bg-[var(--error)] text-[var(--on-error)] font-medium text-[12.5px] flex items-center gap-1.5 motion-control cursor-pointer"
              >
                <Square class="w-3.5 h-3.5" />
                Stop
              </button>
            {:else}
              <button
                type="button"
                data-testid="chat-send"
                onclick={() => send()}
                disabled={!draft.trim()}
                class="h-8 px-3.5 rounded-lg bg-[var(--accent)] text-[var(--on-accent)] font-medium text-[12.5px] flex items-center gap-1.5 disabled:opacity-40 motion-control cursor-pointer disabled:cursor-not-allowed"
              >
                <Send class="w-3.5 h-3.5" />
                Send
              </button>
            {/if}
          </div>
        </div>
      </div>
    </div>
  </div>
</div>
