<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Guided First-Run Setup Wizard: hardware detection, Ollama models, privacy & interface mode. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { Check, Cpu, Lock, Sparkles, X } from 'lucide-svelte';
  import { appStore, type UiMode } from '../stores/app.svelte';
  import { listModels } from '../services/backend';

  let detectedModels = $state<string[]>([]);
  let loadingModels = $state(true);

  onMount(async () => {
    try {
      const models = await listModels();
      detectedModels = models.map((m) => m.name);
      if (detectedModels.length > 0 && !detectedModels.includes(appStore.selectedModel)) {
        const preferred =
          detectedModels.find((n) => n.includes('qwen2.5-coder:1.5b')) ??
          detectedModels.find((n) => n.includes('qwen2.5')) ??
          detectedModels[0];
        if (preferred) appStore.selectedModel = preferred;
      }
    } catch {
      detectedModels = [];
    } finally {
      loadingModels = false;
    }
  });

  function chooseMode(mode: UiMode) {
    appStore.setUiMode(mode);
  }

  function finish() {
    appStore.completeFirstRun();
  }
</script>

{#if !appStore.firstRunDone}
  <div
    class="fixed inset-0 z-50 bg-black/60 backdrop-blur-xs flex items-center justify-center p-4"
    role="dialog"
    aria-modal="true"
    aria-label="Welcome to AI Orchestra"
    data-testid="first-run-wizard"
  >
    <div class="w-full max-w-[540px] rounded-2xl border border-[var(--border)] bg-[var(--surface)] shadow-2xl overflow-hidden">
      <div class="px-6 py-4 border-b border-[var(--border)] flex items-center justify-between">
        <div class="flex items-center gap-2.5">
          <div class="w-8 h-8 rounded-lg bg-[var(--accent-soft)] text-[var(--accent)] flex items-center justify-center">
            <Sparkles class="w-4 h-4" />
          </div>
          <div>
            <h2 class="text-[16px] font-semibold text-[var(--text)]">Welcome to AI Orchestra</h2>
            <p class="text-[12px] text-[var(--text-secondary)]">Private, local-first personal intelligence</p>
          </div>
        </div>
        <button
          type="button"
          onclick={finish}
          aria-label="Skip setup"
          class="w-7 h-7 rounded-md flex items-center justify-center text-[var(--text-muted)] hover:bg-[var(--hover)] cursor-pointer"
        >
          <X class="w-4 h-4" />
        </button>
      </div>

      <div class="p-6 space-y-5 text-[13px]">
        <!-- 1. Detected Hardware & Models -->
        <div class="p-3.5 rounded-xl border border-[var(--border)] bg-[var(--bg)] space-y-2">
          <div class="flex items-center gap-2 font-medium text-[var(--text)]">
            <Cpu class="w-4 h-4 text-[var(--accent)]" />
            <span>Detected Hardware &amp; Local Models</span>
          </div>
          <div class="text-[12px] text-[var(--text-secondary)]">
            RAM: <span class="mono text-[var(--text)]">{(appStore.hardware.availableRamMib / 1024).toFixed(1)} GiB free / {(appStore.hardware.totalRamMib / 1024).toFixed(1)} GiB</span>
            {#if appStore.hardware.gpuName}
              · GPU: <span class="mono text-[var(--text)]">{appStore.hardware.gpuName}</span>
            {/if}
          </div>
          <div class="text-[12px] text-[var(--text-secondary)]">
            {#if loadingModels}
              Scanning local Ollama models…
            {:else if detectedModels.length > 0}
              <label class="flex items-center gap-2">
                <span>Default local model:</span>
                <select
                  bind:value={appStore.selectedModel}
                  class="px-2 py-1 rounded-md border border-[var(--border)] bg-[var(--surface)] text-[var(--text)] mono text-[12px]"
                >
                  {#each detectedModels as m}
                    <option value={m}>{m}</option>
                  {/each}
                </select>
              </label>
            {:else}
              No local Ollama daemon detected yet. Deterministic math, memory, and web intelligence still work immediately.
            {/if}
          </div>
        </div>

        <!-- 2. Interface Mode -->
        <div class="space-y-2">
          <div class="font-medium text-[var(--text)]">Choose your workspace style</div>
          <div class="grid grid-cols-3 gap-2">
            {#each [
              ['simple', 'Simple', 'Chat, web search, memory & settings'],
              ['professional', 'Professional', 'Adds research, agents & automation'],
              ['engineering', 'Engineering', 'Full telemetry, compute & code tools']
            ] as [id, title, desc]}
              <button
                type="button"
                onclick={() => chooseMode(id as UiMode)}
                class="p-2.5 rounded-xl border text-left transition cursor-pointer {appStore.uiMode === id
                  ? 'border-[var(--accent)] bg-[var(--accent-soft)]'
                  : 'border-[var(--border)] bg-[var(--bg)] hover:bg-[var(--hover)]'}"
              >
                <div class="font-medium text-[12.5px] text-[var(--text)]">{title}</div>
                <div class="text-[11px] text-[var(--text-secondary)] mt-0.5 leading-snug">{desc}</div>
              </button>
            {/each}
          </div>
        </div>

        <!-- 3. Privacy Mode -->
        <div class="space-y-2">
          <div class="flex items-center gap-1.5 font-medium text-[var(--text)]">
            <Lock class="w-3.5 h-3.5 text-[var(--accent)]" />
            <span>Privacy &amp; Web Access</span>
          </div>
          <div class="grid grid-cols-2 gap-2">
            <button
              type="button"
              onclick={() => (appStore.routingMode = 'local_first')}
              class="p-2.5 rounded-xl border text-left cursor-pointer {appStore.routingMode !== 'local_only'
                ? 'border-[var(--accent)] bg-[var(--accent-soft)]'
                : 'border-[var(--border)] bg-[var(--bg)]'}"
            >
              <div class="font-medium text-[12.5px]">Local-First + Web</div>
              <div class="text-[11px] text-[var(--text-secondary)]">Local models with live verified web search when asked.</div>
            </button>
            <button
              type="button"
              onclick={() => (appStore.routingMode = 'local_only')}
              class="p-2.5 rounded-xl border text-left cursor-pointer {appStore.routingMode === 'local_only'
                ? 'border-[var(--accent)] bg-[var(--accent-soft)]'
                : 'border-[var(--border)] bg-[var(--bg)]'}"
            >
              <div class="font-medium text-[12.5px]">Strict Offline</div>
              <div class="text-[11px] text-[var(--text-secondary)]">Zero outbound network requests; 100% on-device.</div>
            </button>
          </div>
        </div>
      </div>

      <div class="px-6 py-3.5 border-t border-[var(--border)] bg-[var(--bg)] flex items-center justify-between">
        <span class="text-[11.5px] text-[var(--text-muted)]">
          Memories &amp; settings are saved locally in ~/.local/share/ai-orchestra
        </span>
        <button
          type="button"
          onclick={finish}
          data-testid="first-run-start"
          class="h-9 px-4 rounded-lg bg-[var(--accent)] text-[var(--on-accent)] font-medium text-[13px] flex items-center gap-1.5 cursor-pointer"
        >
          <Check class="w-4 h-4" />
          Start Chatting
        </button>
      </div>
    </div>
  </div>
{/if}
