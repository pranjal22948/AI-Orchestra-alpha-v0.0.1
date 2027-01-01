<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- V17.6 Branded First-Run Setup Wizard: official illustrations (#97–#104), real hardware/model scan, privacy & JARVIS intro. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ArrowLeft, ArrowRight, Check, Cpu, Lock, Mic, X } from 'lucide-svelte';
  import { appStore, type UiMode } from '../stores/app.svelte';
  import { listModels } from '../services/backend';
  import OrchestraLogo from './OrchestraLogo.svelte';

  let step = $state(0);
  let detectedModels = $state<string[]>([]);
  let loadingModels = $state(true);

  const STEPS = [
    {
      title: 'Welcome to AI Orchestra',
      subtitle: 'Private, local-first personal intelligence',
      image: '/brand/onboarding/onboard-097.webp'
    },
    {
      title: 'Hardware & Local Models',
      subtitle: 'Real detected RAM, GPU, and authorized Ollama models',
      image: '/brand/onboarding/onboard-098.webp'
    },
    {
      title: 'Privacy & Workspace Style',
      subtitle: 'Choose your interface density and network boundary',
      image: '/brand/onboarding/onboard-100.webp'
    },
    {
      title: 'Meet JARVIS & Memory',
      subtitle: 'Interactive voice core, persistent memory, and local security',
      image: '/brand/onboarding/onboard-103.webp'
    }
  ] as const;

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
    class="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4"
    role="dialog"
    aria-modal="true"
    aria-label="Welcome to AI Orchestra"
    data-testid="first-run-wizard"
  >
    <div class="w-full max-w-[580px] rounded-2xl border border-[var(--border)] bg-[var(--surface)] shadow-2xl overflow-hidden">
      <!-- Branded Illustration Banner -->
      <div class="relative h-44 w-full overflow-hidden border-b border-[var(--border)] bg-black">
        <img
          src={STEPS[step].image}
          alt={STEPS[step].title}
          decoding="async"
          class="w-full h-full object-cover opacity-85"
        />
        <div class="absolute inset-0 bg-gradient-to-t from-[var(--surface)] via-black/30 to-transparent"></div>
        <button
          type="button"
          onclick={finish}
          aria-label="Skip setup"
          class="absolute top-3 right-3 w-8 h-8 rounded-full bg-black/55 hover:bg-black/80 text-white/90 flex items-center justify-center cursor-pointer"
        >
          <X class="w-4 h-4" />
        </button>
        <div class="absolute bottom-3 left-5 flex items-center gap-3">
          <div class="w-10 h-10 rounded-xl bg-black/65 border border-white/15 flex items-center justify-center">
            <OrchestraLogo size={28} variant="iridescent" animated />
          </div>
          <div>
            <h2 class="text-[17px] font-semibold text-white">{STEPS[step].title}</h2>
            <p class="text-[12px] text-slate-300">{STEPS[step].subtitle}</p>
          </div>
        </div>
      </div>

      <div class="p-6 space-y-4 text-[13px] min-h-[210px]">
        {#if step === 0}
          <p class="text-[13.5px] leading-relaxed text-[var(--text-secondary)]">
            AI Orchestra Omega Infinity runs your conversations, persistent memory, tool execution, and
            JARVIS voice core directly on your own device with full hardware-aware resource safety.
          </p>
          <div class="grid grid-cols-3 gap-2.5 pt-1 text-[12px]">
            <div class="p-3 rounded-xl border border-[var(--border)] bg-[var(--bg)]">
              <div class="font-semibold text-[var(--text)]">Local-First</div>
              <div class="text-[11px] text-[var(--text-secondary)] mt-0.5">Private SQLite &amp; Wiki memory on disk</div>
            </div>
            <div class="p-3 rounded-xl border border-[var(--border)] bg-[var(--bg)]">
              <div class="font-semibold text-[var(--text)]">GPU Accelerated</div>
              <div class="text-[11px] text-[var(--text-secondary)] mt-0.5">60 FPS adaptive graphics &amp; WebGL2</div>
            </div>
            <div class="p-3 rounded-xl border border-[var(--border)] bg-[var(--bg)]">
              <div class="font-semibold text-[var(--text)]">Shield Protected</div>
              <div class="text-[11px] text-[var(--text-secondary)] mt-0.5">Explicit consent &amp; audit trail</div>
            </div>
          </div>
        {:else if step === 1}
          <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--bg)] space-y-2.5">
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
        {:else if step === 2}
          <div class="space-y-3">
            <div class="grid grid-cols-3 gap-2">
              {#each [
                ['simple', 'Simple', 'Chat, JARVIS, memory & settings'],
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
            <div class="grid grid-cols-2 gap-2">
              <button
                type="button"
                onclick={() => (appStore.routingMode = 'local_first')}
                class="p-2.5 rounded-xl border text-left cursor-pointer {appStore.routingMode !== 'local_only'
                  ? 'border-[var(--accent)] bg-[var(--accent-soft)]'
                  : 'border-[var(--border)] bg-[var(--bg)]'}"
              >
                <div class="font-medium text-[12.5px] flex items-center gap-1.5"><Lock class="w-3.5 h-3.5 text-[var(--accent)]" /> Local-First + Web</div>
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
        {:else}
          <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--bg)] space-y-2">
            <div class="flex items-center gap-2 font-medium text-[var(--text)]">
              <Mic class="w-4 h-4 text-[var(--accent)]" />
              <span>JARVIS Voice Core &amp; Official Wallpapers Ready</span>
            </div>
            <p class="text-[12.5px] text-[var(--text-secondary)] leading-relaxed">
              Explore 10 interactive JARVIS visual personalities, 15 themes, 15 procedural backgrounds,
              and 40 official wallpapers in Appearance Studio. All memories &amp; preferences stay stored
              locally in <span class="mono">~/.local/share/ai-orchestra</span>.
            </p>
          </div>
        {/if}
      </div>

      <div class="px-6 py-3.5 border-t border-[var(--border)] bg-[var(--bg)] flex items-center justify-between">
        <div class="flex items-center gap-1.5">
          {#each STEPS as _, i}
            <button
              type="button"
              onclick={() => (step = i)}
              aria-label="Step {i + 1}"
              class="h-1.5 rounded-full transition-all cursor-pointer {step === i ? 'w-6 bg-[var(--accent)]' : 'w-2 bg-[var(--border)]'}"
            ></button>
          {/each}
        </div>
        <div class="flex items-center gap-2">
          {#if step > 0}
            <button
              type="button"
              onclick={() => (step -= 1)}
              class="h-8 px-3 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--hover)] text-[12.5px] flex items-center gap-1 cursor-pointer"
            >
              <ArrowLeft class="w-3.5 h-3.5" /> Back
            </button>
          {/if}
          {#if step < STEPS.length - 1}
            <button
              type="button"
              onclick={() => (step += 1)}
              class="h-8 px-3.5 rounded-lg bg-[var(--accent)] text-[var(--on-accent)] text-[12.5px] font-medium flex items-center gap-1 cursor-pointer"
            >
              Next <ArrowRight class="w-3.5 h-3.5" />
            </button>
          {:else}
            <button
              type="button"
              onclick={finish}
              data-testid="first-run-finish"
              class="h-8 px-4 rounded-lg bg-[var(--accent)] text-[var(--on-accent)] text-[12.5px] font-medium flex items-center gap-1.5 cursor-pointer"
            >
              <Check class="w-3.5 h-3.5" /> Start Orchestra
            </button>
          {/if}
        </div>
      </div>
    </div>
  </div>
{/if}
