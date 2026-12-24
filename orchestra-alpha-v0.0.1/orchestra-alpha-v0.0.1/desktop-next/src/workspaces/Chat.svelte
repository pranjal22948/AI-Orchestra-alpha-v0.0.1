<script lang="ts">
  import {
    ArrowDown,
    Check,
    Copy,
    Plus,
    RotateCcw,
    Search,
    Send,
    Square,
    Trash2
  } from 'lucide-svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import { emergencyStop, submitChat } from '../lib/services/backend';
  import { renderSafeMarkdown } from '../lib/utils/sanitize';
  import type { RoutingMode } from '../lib/types/orchestra';

  let search = $state('');
  let draft = $state('');
  let copiedId = $state<string | null>(null);
  let feedEl = $state<HTMLDivElement | null>(null);
  let isComposing = $state(false);
  let showScrollBottom = $state(false);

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

  const active = $derived(appStore.activeConversation);

  async function send(overridePrompt?: string) {
    const prompt = (overridePrompt ?? draft).trim();
    if (!prompt || appStore.busy) return;
    if (!overridePrompt) draft = '';
    const convId = active.id;

    appStore.pushMessage(convId, {
      id: `u-${Date.now()}`,
      role: 'user',
      content: prompt,
      timestamp: new Date().toISOString()
    });
    appStore.busy = true;
    appStore.statusText = 'Thinking';
    queueMicrotask(() => feedEl?.scrollTo({ top: feedEl.scrollHeight, behavior: 'smooth' }));

    try {
      const res = await submitChat(prompt, appStore.routingMode, appStore.selectedModel, appStore.profile);
      appStore.pushMessage(convId, {
        id: `a-${Date.now()}`,
        role: 'assistant',
        content: res.answer || `(${res.status}) ${res.verification}`,
        timestamp: new Date().toISOString(),
        backend: res.backend,
        status: res.status,
        durationMs: res.durationMs,
        tokensUsed: res.tokensUsed,
        verification: res.verification,
        shieldEffect: res.shieldEffect
      });
      appStore.statusText = 'Ready';
    } catch (e) {
      appStore.pushMessage(convId, {
        id: `e-${Date.now()}`,
        role: 'assistant',
        content: `Error: ${e instanceof Error ? e.message : String(e)}`,
        timestamp: new Date().toISOString(),
        status: 'error',
        verification: 'not performed'
      });
      appStore.statusText = 'Error';
    } finally {
      appStore.busy = false;
      queueMicrotask(() => feedEl?.scrollTo({ top: feedEl.scrollHeight, behavior: 'smooth' }));
    }
  }

  async function stop() {
    await emergencyStop();
    appStore.busy = false;
    appStore.statusText = 'Stopped';
  }

  async function copy(id: string, text: string) {
    try {
      await navigator.clipboard.writeText(text);
      copiedId = id;
      setTimeout(() => {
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
          placeholder="Search conversations..."
          class="flex-1 bg-transparent text-[12.5px] text-[var(--text)] placeholder:text-[var(--text-muted)] focus:outline-none"
        />
      </div>
    </div>

    <div class="flex-1 overflow-y-auto p-2 space-y-1">
      {#each filteredConversations as conv (conv.id)}
        <div
          class="group flex items-center gap-1 rounded-lg px-2.5 h-9 transition-colors {conv.id === active.id
            ? 'bg-[var(--accent-soft)] text-[var(--text)]'
            : 'text-[var(--text-secondary)] hover:bg-[var(--hover)]'}"
        >
          <button
            type="button"
            onclick={() => (appStore.activeConversationId = conv.id)}
            class="flex-1 min-w-0 text-left truncate text-[13px] cursor-pointer"
          >
            {conv.title}
          </button>
          <button
            type="button"
            onclick={() => appStore.deleteConversation(conv.id)}
            class="opacity-0 group-hover:opacity-100 w-6 h-6 rounded flex items-center justify-center hover:text-[var(--error)] cursor-pointer"
            aria-label="Delete conversation"
            title="Delete"
          >
            <Trash2 class="w-3.5 h-3.5" />
          </button>
        </div>
      {/each}
    </div>
  </aside>

  <!-- Central Full-Height Conversation Timeline + Bottom Composer -->
  <div class="relative flex-1 min-w-0 flex flex-col overflow-hidden">
    <div bind:this={feedEl} onscroll={onFeedScroll} class="flex-1 overflow-y-auto px-6 py-6" data-testid="chat-timeline">
      <div class="max-w-[850px] mx-auto space-y-5">
        {#if active.messages.length === 0}
          <div class="pt-[16vh] text-center space-y-4">
            <h1 class="text-[28px] font-semibold tracking-tight text-[var(--text)]">
              AI Orchestra
            </h1>
            <p class="text-[14.5px] text-[var(--text-secondary)] max-w-[520px] mx-auto">
              Deterministic tasks execute with zero AI tokens and independent verification. Model-backed requests pass Shield authorization.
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
              <div class="flex justify-end">
                <div
                  class="max-w-[80%] px-4 py-2.5 rounded-2xl bg-[var(--elevated)] border border-[var(--border)] text-[15px] leading-relaxed text-[var(--text)]"
                >
                  {msg.content}
                </div>
              </div>
            {:else}
              <div class="space-y-1.5">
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
                  {#if msg.tokensUsed !== undefined}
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
                </div>
              </div>
            {/if}
          {/each}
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
              class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] text-[12px] text-[var(--text-secondary)] mono cursor-pointer"
              aria-label="Model"
            >
              <option value="qwen2.5:0.5b">qwen2.5:0.5b (local)</option>
              <option value="llama3.2:1b">llama3.2:1b (not pulled)</option>
            </select>
          </div>
          {#if appStore.busy}
            <button
              type="button"
              onclick={stop}
              class="h-8 px-3 rounded-lg bg-[var(--error)] text-[#0b0c0f] font-medium text-[12.5px] flex items-center gap-1.5 cursor-pointer"
            >
              <Square class="w-3.5 h-3.5" />
              Stop
            </button>
          {:else}
            <button
              type="button"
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
