<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import {
    ArrowDown,
    Check,
    ChevronDown,
    ChevronRight,
    Copy,
    Pencil,
    Pin,
    Plus,
    RotateCcw,
    Search,
    Send,
    Square,
    Trash2
  } from 'lucide-svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import {
    emergencyStop,
    listModels,
    submitChat,
    type ChatTokenEvent,
    type DiscoveredModel
  } from '../lib/services/backend';
  import { renderSafeMarkdown } from '../lib/utils/sanitize';

  let search = $state('');
  let draft = $state('');
  let copiedId = $state<string | null>(null);
  let feedEl = $state<HTMLDivElement | null>(null);
  let isComposing = $state(false);
  let showScrollBottom = $state(false);
  let editingId = $state<string | null>(null);
  let editingTitle = $state('');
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
    streamingText += pendingChunk;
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

  function toggleDetails(id: string) {
    expandedDetails = { ...expandedDetails, [id]: !expandedDetails[id] };
  }

  function onFeedScroll() {
    if (!feedEl) return;
    const dist = feedEl.scrollHeight - feedEl.scrollTop - feedEl.clientHeight;
    showScrollBottom = dist > 120;
  }

  function scrollToBottom() {
    feedEl?.scrollTo({ top: feedEl.scrollHeight, behavior: 'smooth' });
    showScrollBottom = false;
  }

  const filteredConversations = $derived(
    appStore.conversations.filter((c) =>
      c.title.toLowerCase().includes(search.trim().toLowerCase())
    )
  );
  const pinnedConversations = $derived(filteredConversations.filter((c) => c.pinned));
  const recentConversations = $derived(filteredConversations.filter((c) => !c.pinned));

  const active = $derived(appStore.activeConversation);

  async function send(overridePrompt?: string) {
    const prompt = (overridePrompt ?? draft).trim();
    if (!prompt || appStore.busy) return;
    if (!overridePrompt) draft = '';
    const convId = active.id;
    const reqId = `chat-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 7)}`;

    appStore.pushMessage(convId, {
      id: `u-${Date.now()}`,
      role: 'user',
      content: prompt,
      timestamp: new Date().toISOString()
    });
    activeRequestId = reqId;
    activeStreamConvId = convId;
    cancelledRequestId = null;
    appStore.busy = true;
    appStore.statusText = 'Streaming';
    streamingText = '';
    pendingChunk = '';
    queueMicrotask(() => feedEl?.scrollTo({ top: feedEl.scrollHeight, behavior: 'smooth' }));

    try {
      const res = await submitChat(
        prompt,
        appStore.routingMode,
        appStore.selectedModel,
        appStore.profile,
        { requestId: reqId, conversationId: convId }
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
        id: `a-${Date.now()}`,
        role: 'assistant',
        content,
        timestamp: new Date().toISOString(),
        backend: res.backend,
        status: finalStatus,
        durationMs: res.durationMs,
        tokensUsed: res.tokensUsed ?? null,
        verification: res.verification,
        shieldEffect: res.shieldEffect
      });
      if (!wasCancelled) {
        appStore.statusText = 'Ready';
      } else {
        appStore.statusText = 'Stopped';
      }
    } catch (e) {
      const wasCancelled = cancelledRequestId === reqId;
      if (rafId) {
        cancelAnimationFrame(rafId);
        rafId = 0;
      }
      flushStreamChunk();
      appStore.pushMessage(convId, {
        id: `e-${Date.now()}`,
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
    class="w-[248px] shrink-0 flex flex-col border-r border-[var(--border)] bg-[var(--sidebar)]"
    aria-label="Conversation history"
  >
    <div class="p-3 space-y-2 border-b border-[var(--border)]">
      <button
        type="button"
        data-testid="chat-new"
        onclick={() => appStore.createConversation()}
        class="w-full h-9 px-3 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--hover)] flex items-center justify-center gap-2 text-[13px] font-medium cursor-pointer"
      >
        <Plus class="w-4 h-4 text-[var(--accent)]" />
        New Chat
      </button>
      <div class="flex items-center gap-2 h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--surface)]">
        <Search class="w-3.5 h-3.5 text-[var(--text-muted)]" />
        <input
          bind:value={search}
          data-testid="chat-search"
          placeholder="Search conversations..."
          class="flex-1 bg-transparent text-[12.5px] text-[var(--text)] placeholder:text-[var(--text-muted)] focus:outline-none"
        />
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
                class="opacity-70 group-hover:opacity-100 w-6 h-6 rounded flex items-center justify-center text-[var(--accent)] cursor-pointer"
                aria-label="Unpin conversation"
                title="Unpin"
              >
                <Pin class="w-3 h-3" />
              </button>
              <button
                type="button"
                onclick={() => startRename(conv.id, conv.title)}
                class="opacity-0 group-hover:opacity-100 w-6 h-6 rounded flex items-center justify-center hover:text-[var(--text)] cursor-pointer"
                aria-label="Rename conversation"
                title="Rename"
              >
                <Pencil class="w-3 h-3" />
              </button>
              <button
                type="button"
                onclick={() => appStore.deleteConversation(conv.id)}
                class="opacity-0 group-hover:opacity-100 w-6 h-6 rounded flex items-center justify-center hover:text-[var(--error)] cursor-pointer"
                aria-label="Delete conversation"
                title="Delete"
              >
                <Trash2 class="w-3 h-3" />
              </button>
            </div>
          {/each}
        </div>
      {/if}

      {#if recentConversations.length > 0}
        <div class="space-y-1">
          {#if pinnedConversations.length > 0}
            <div class="px-2.5 text-[10.5px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
              Recent
            </div>
          {/if}
          {#each recentConversations as conv (conv.id)}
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
                class="opacity-0 group-hover:opacity-100 w-6 h-6 rounded flex items-center justify-center hover:text-[var(--accent)] cursor-pointer"
                aria-label="Pin conversation"
                title="Pin"
              >
                <Pin class="w-3 h-3" />
              </button>
              <button
                type="button"
                onclick={() => startRename(conv.id, conv.title)}
                class="opacity-0 group-hover:opacity-100 w-6 h-6 rounded flex items-center justify-center hover:text-[var(--text)] cursor-pointer"
                aria-label="Rename conversation"
                title="Rename"
              >
                <Pencil class="w-3 h-3" />
              </button>
              <button
                type="button"
                onclick={() => appStore.deleteConversation(conv.id)}
                class="opacity-0 group-hover:opacity-100 w-6 h-6 rounded flex items-center justify-center hover:text-[var(--error)] cursor-pointer"
                aria-label="Delete conversation"
                title="Delete"
              >
                <Trash2 class="w-3 h-3" />
              </button>
            </div>
          {/each}
        </div>
      {/if}
    </div>
  </aside>

  <!-- Central Full-Height Conversation Timeline + Bottom Composer -->
  <div class="relative flex-1 min-w-0 flex flex-col overflow-hidden">
    <div bind:this={feedEl} onscroll={onFeedScroll} class="flex-1 overflow-y-auto px-6 py-6" data-testid="chat-timeline">
      <div class="max-w-[850px] mx-auto space-y-5">
        {#if active.messages.length === 0}
          <div class="pt-[14vh] text-center space-y-4">
            <div class="mx-auto w-12 h-12 rounded-2xl bg-[var(--accent-soft)] border border-[var(--accent)]/30 flex items-center justify-center">
              <svg viewBox="0 0 128 128" class="w-7 h-7" aria-hidden="true">
                <circle cx="64" cy="64" r="40" fill="none" stroke="#a78bfa" stroke-width="9" />
                <circle cx="64" cy="34" r="9" fill="#a78bfa" />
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
                  class="h-9 px-3.5 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--elevated)] hover:border-[var(--accent)]/60 text-[13px] text-[var(--text-secondary)] hover:text-[var(--text)] transition-colors cursor-pointer"
                >
                  {starter}
                </button>
              {/each}
            </div>
          </div>
        {:else}
          {#each active.messages as msg}
            {#if msg.role === 'user'}
              <div class="flex justify-end motion-message">
                <div
                  class="max-w-[80%] px-4 py-2.5 rounded-2xl bg-[var(--elevated)] border border-[var(--border)] text-[15px] leading-relaxed text-[var(--text)]"
                >
                  {msg.content}
                </div>
              </div>
            {:else}
              <div class="space-y-1.5 motion-message">
                <div class="orch-prose text-[15px] leading-relaxed text-[var(--text)]">
                  {@html renderSafeMarkdown(msg.content)}
                </div>
                <div class="flex flex-wrap items-center gap-3 text-[11.5px] text-[var(--text-muted)]">
                  {#if msg.backend}
                    <span class="mono">{msg.backend}</span>
                  {/if}
                  {#if msg.durationMs !== undefined}
                    <span class="mono">{msg.durationMs} ms</span>
                  {/if}
                  {#if msg.tokensUsed !== undefined && msg.tokensUsed !== null}
                    <span class="mono">{msg.tokensUsed} tok</span>
                  {/if}
                  {#if msg.verification}
                    <span
                      class={msg.verification.startsWith('verified')
                        ? 'text-[var(--success)]'
                        : 'text-[var(--text-muted)]'}
                    >
                      {msg.verification}
                    </span>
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
                    onclick={() => send(active.messages.findLast((m) => m.role === 'user')?.content)}
                    class="flex items-center gap-1 hover:text-[var(--text)] cursor-pointer"
                  >
                    <RotateCcw class="w-3 h-3" />
                    Retry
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
          placeholder="Message AI Orchestra... (Enter to send, Shift+Enter for newline)"
          class="w-full resize-none bg-transparent text-[15px] text-[var(--text)] placeholder:text-[var(--text-muted)] focus:outline-none leading-relaxed"
        ></textarea>
        <div class="flex items-center justify-between gap-2 pt-2">
          <div class="flex items-center gap-2">
            <select
              bind:value={appStore.routingMode}
              data-testid="chat-routing"
              class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] text-[12px] text-[var(--text-secondary)] cursor-pointer"
              aria-label="Routing mode"
            >
              <option value="automatic">Automatic (Governor)</option>
              <option value="local_only">Local Only</option>
              <option value="local_first">Local First</option>
              <option value="cloud_only">Cloud Only</option>
              <option value="cloud_supervised">Cloud-supervised Local</option>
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
                <option value="llama3.2:1b">llama3.2:1b (not pulled)</option>
              {/if}
            </select>
          </div>
          {#if appStore.busy}
            <button
              type="button"
              data-testid="chat-stop"
              onclick={stop}
              class="h-8 px-3 rounded-lg bg-[var(--error)] text-[#0b0c0f] font-medium text-[12.5px] flex items-center gap-1.5 cursor-pointer"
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
              class="h-8 px-3.5 rounded-lg bg-[var(--accent)] text-[#0b0c0f] font-medium text-[12.5px] flex items-center gap-1.5 disabled:opacity-40 cursor-pointer disabled:cursor-not-allowed"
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
