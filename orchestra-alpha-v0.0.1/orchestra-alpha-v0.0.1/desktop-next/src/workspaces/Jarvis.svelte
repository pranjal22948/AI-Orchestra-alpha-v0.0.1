<script lang="ts">
  import {
    Maximize2,
    MessageSquare,
    Mic,
    MicOff,
    Send,
    ShieldCheck,
    Square,
    Volume2,
    WifiOff,
    X
  } from 'lucide-svelte';
  import JarvisCoreCanvas from '../lib/components/JarvisCoreCanvas.svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import { emergencyStop, submitChat } from '../lib/services/backend';
  import {
    JARVIS_PRESET_LIST,
    type JarvisRuntimeState,
    type JarvisVisualPresetId
  } from '../lib/utils/jarvis-presets';

  let preset = $state<JarvisVisualPresetId>('cinematic-jarvis');
  let runtimeState = $state<JarvisRuntimeState>('IDLE');
  let offlineOnly = $state(false);
  let fullscreen = $state(false);
  let rmsLevel = $state(0);
  let bars = $state<number[]>(Array(20).fill(0));
  let transcript = $state('');
  let lastReply = $state('');
  let statusDetail = $state('Idle — click the intelligence core or type a command below.');

  let stream: MediaStream | null = null;
  let audioCtx: AudioContext | null = null;
  let raf = 0;

  async function toggleMic(): Promise<void> {
    if (runtimeState === 'LISTENING') {
      stopMic();
      return;
    }
    if (typeof navigator === 'undefined' || !navigator.mediaDevices?.getUserMedia) {
      runtimeState = 'ERROR';
      statusDetail = 'Microphone API unavailable in this environment.';
      return;
    }
    try {
      stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      audioCtx = new AudioContext();
      const src = audioCtx.createMediaStreamSource(stream);
      const analyser = audioCtx.createAnalyser();
      analyser.fftSize = 256;
      src.connect(analyser);
      const timeData = new Uint8Array(analyser.fftSize);
      const freqData = new Uint8Array(analyser.frequencyBinCount);
      runtimeState = 'LISTENING';
      statusDetail = 'Listening via real microphone input (zero simulated audio).';

      const tick = () => {
        if (runtimeState !== 'LISTENING') return;
        analyser.getByteTimeDomainData(timeData);
        analyser.getByteFrequencyData(freqData);
        let sum = 0;
        for (let i = 0; i < timeData.length; i++) {
          const v = (timeData[i] - 128) / 128;
          sum += v * v;
        }
        rmsLevel = Math.min(1, Math.sqrt(sum / timeData.length) * 4);
        const nextBars: number[] = [];
        for (let b = 0; b < 20; b++) {
          nextBars.push(Math.min(1, freqData[b * 2] / 255));
        }
        bars = nextBars;
        raf = requestAnimationFrame(tick);
      };
      raf = requestAnimationFrame(tick);
    } catch {
      runtimeState = 'ERROR';
      statusDetail = 'Microphone permission denied or no audio device detected.';
      stopMic(true);
    }
  }

  function stopMic(keepError = false): void {
    rmsLevel = 0;
    bars = Array(20).fill(0);
    if (raf) cancelAnimationFrame(raf);
    stream?.getTracks().forEach((t) => t.stop());
    stream = null;
    audioCtx?.close().catch(() => {});
    audioCtx = null;
    if (!keepError) {
      runtimeState = offlineOnly ? 'OFFLINE' : 'IDLE';
      statusDetail = offlineOnly
        ? 'Offline local-only mode active.'
        : 'Idle — click the intelligence core or type a command below.';
    }
  }

  async function askJarvis(): Promise<void> {
    const prompt = transcript.trim();
    if (!prompt) return;
    stopMic();
    runtimeState = /search|web|price|latest|news/i.test(prompt) ? 'RESEARCHING' : 'PROCESSING';
    statusDetail = `Running authorized Orchestra backend (${appStore.selectedModel})...`;
    try {
      const res = await submitChat({
        prompt,
        routingMode: offlineOnly ? 'local_only' : appStore.routingMode,
        model: appStore.selectedModel,
        profile: appStore.profile
      });
      lastReply = res.response || res.error || 'No response returned.';
      runtimeState = res.status === 'error' ? 'ERROR' : offlineOnly ? 'OFFLINE' : 'IDLE';
      statusDetail = res.status === 'error' ? lastReply : `Completed via ${res.backend ?? 'orchestra-core'}`;
    } catch (e) {
      runtimeState = 'ERROR';
      statusDetail = e instanceof Error ? e.message : 'Backend call failed.';
    }
  }

  async function handleBargeIn(): Promise<void> {
    stopMic();
    await emergencyStop().catch(() => {});
    runtimeState = 'INTERRUPTED';
    statusDetail = 'Interrupted / cancelled cleanly.';
  }

  function openInChat(): void {
    const q = transcript.trim();
    if (q) {
      appStore.createConversation();
      appStore.appendMessage('user', q);
    }
    appStore.workspace = 'chat';
  }
</script>

<div class="flex-1 overflow-y-auto p-6" data-testid="workspace-jarvis">
  <div class="max-w-[960px] mx-auto space-y-6">
    <section class="flex flex-wrap items-center justify-between gap-3">
      <div>
        <div class="inline-flex items-center gap-1.5 text-[11.5px] font-medium text-[var(--accent)] mb-1">
          <Volume2 class="w-3.5 h-3.5" />
          JARVIS Cinematic Voice Core · V17.3
        </div>
        <h1 class="text-[24px] font-semibold tracking-tight text-[var(--text)]">JARVIS</h1>
      </div>
      <div class="flex flex-wrap items-center gap-2">
        <button
          type="button"
          onclick={() => {
            offlineOnly = !offlineOnly;
            if (runtimeState === 'IDLE' || runtimeState === 'OFFLINE') {
              runtimeState = offlineOnly ? 'OFFLINE' : 'IDLE';
            }
          }}
          class="h-8 px-3 rounded-full border text-[12px] flex items-center gap-1.5 motion-control cursor-pointer {offlineOnly
            ? 'border-[var(--warning)] bg-[var(--warning)]/15 text-[var(--warning)]'
            : 'border-[var(--border)] bg-[var(--surface)] text-[var(--success)]'}"
        >
          {#if offlineOnly}
            <WifiOff class="w-3.5 h-3.5" /> Offline Local-Only
          {:else}
            <ShieldCheck class="w-3.5 h-3.5" /> Local-First Ready
          {/if}
        </button>
        <button
          type="button"
          data-testid="jarvis-fullscreen-btn"
          onclick={() => (fullscreen = true)}
          class="h-8 px-3 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--hover)] text-[12px] flex items-center gap-1.5 motion-control cursor-pointer"
        >
          <Maximize2 class="w-3.5 h-3.5" /> Full-Screen
        </button>
      </div>
    </section>

    <!-- Central Interactive Intelligence Core -->
    <section class="p-6 rounded-2xl border border-[var(--border)] bg-[var(--surface)] glass-surface flex flex-col items-center gap-5">
      <JarvisCoreCanvas {preset} {runtimeState} {rmsLevel} size={260} onclick={toggleMic} />

      <div class="flex items-end justify-center gap-1 h-10 w-full max-w-[320px]">
        {#each bars as b}
          <div
            class="flex-1 rounded-full bg-[var(--accent)] transition-[height] duration-75"
            style="height: {Math.max(10, Math.round(b * 100))}%; opacity: {runtimeState === 'LISTENING' ? 0.95 : 0.25};"
          ></div>
        {/each}
      </div>

      <div class="text-center space-y-1">
        <div class="inline-flex items-center gap-2 text-[12px] font-semibold uppercase tracking-wider px-2.5 py-0.5 rounded-full bg-[var(--elevated)] border border-[var(--border)] text-[var(--accent)]" data-testid="jarvis-state-badge">
          {runtimeState}
        </div>
        <div class="text-[13px] text-[var(--text-secondary)]">{statusDetail}</div>
      </div>

      <div class="flex flex-wrap items-center justify-center gap-2">
        <button
          type="button"
          data-testid="jarvis-real-mic-btn"
          onclick={toggleMic}
          class="h-9 px-4 rounded-full bg-[var(--accent)] text-[var(--on-accent)] text-[13px] font-medium flex items-center gap-1.5 motion-control cursor-pointer"
        >
          {#if runtimeState === 'LISTENING'}
            <MicOff class="w-4 h-4" /> Stop Listening
          {:else}
            <Mic class="w-4 h-4" /> Push-to-Talk
          {/if}
        </button>
        <button
          type="button"
          onclick={handleBargeIn}
          class="h-9 px-3.5 rounded-full border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12.5px] flex items-center gap-1.5 motion-control cursor-pointer"
        >
          <Square class="w-3.5 h-3.5" /> Barge-In / Stop
        </button>
        <button
          type="button"
          onclick={openInChat}
          class="h-9 px-3.5 rounded-full border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12.5px] flex items-center gap-1.5 motion-control cursor-pointer"
        >
          <MessageSquare class="w-3.5 h-3.5" /> Continue in Chat
        </button>
      </div>
    </section>

    <!-- 10 JARVIS Visual Personalities -->
    <section class="p-4 rounded-2xl border border-[var(--border)] bg-[var(--surface)] glass-surface space-y-2.5">
      <div class="text-[12.5px] font-semibold">JARVIS Visual Personalities ({JARVIS_PRESET_LIST.length} presets)</div>
      <div class="grid grid-cols-2 sm:grid-cols-5 gap-2">
        {#each JARVIS_PRESET_LIST as p}
          <button
            type="button"
            data-testid={`jarvis-preset-${p.id}`}
            onclick={() => (preset = p.id)}
            class="p-2 rounded-lg border text-left motion-control cursor-pointer flex items-center gap-2 {preset === p.id
              ? 'border-[var(--accent)] bg-[var(--accent-soft)]'
              : 'border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)]'}"
          >
            <span
              class="w-4 h-4 rounded-full shrink-0"
              style="background: linear-gradient(135deg, {p.primary}, {p.secondary});"
            ></span>
            <span class="text-[11.5px] font-medium truncate">{p.name}</span>
          </button>
        {/each}
      </div>
    </section>

    <!-- Editable Transcript & Direct Backend Command -->
    <section class="p-4 rounded-2xl border border-[var(--border)] bg-[var(--surface)] glass-surface space-y-3">
      <form
        onsubmit={(e) => {
          e.preventDefault();
          askJarvis();
        }}
        class="flex gap-2"
      >
        <input
          bind:value={transcript}
          placeholder="Speak or type directly to JARVIS (connected to real Orchestra backend)..."
          aria-label="JARVIS transcript input"
          class="flex-1 h-10 px-3.5 rounded-xl border border-[var(--border)] bg-[var(--elevated)] text-[13.5px] text-[var(--text)] focus:outline-none focus:border-[var(--accent)]"
        />
        <button
          type="submit"
          disabled={!transcript.trim()}
          class="h-10 px-4 rounded-xl bg-[var(--accent)] text-[var(--on-accent)] text-[13px] font-medium flex items-center gap-1.5 disabled:opacity-40 motion-control cursor-pointer"
        >
          <Send class="w-4 h-4" /> Ask
        </button>
      </form>
      {#if lastReply}
        <div class="p-3.5 rounded-xl border border-[var(--border)] bg-[var(--elevated)] text-[13px] leading-relaxed whitespace-pre-wrap">
          {lastReply}
        </div>
      {/if}
    </section>
  </div>
</div>

{#if fullscreen}
  <div
    class="fixed inset-0 z-50 flex flex-col items-center justify-center gap-6 bg-[var(--bg)]/95 glass-surface motion-overlay p-6"
    role="dialog"
    aria-label="JARVIS Full-Screen Cinematic Mode"
  >
    <button
      type="button"
      onclick={() => (fullscreen = false)}
      aria-label="Close full-screen voice mode"
      class="absolute top-5 right-5 w-10 h-10 rounded-full border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--hover)] flex items-center justify-center motion-control cursor-pointer"
    >
      <X class="w-4 h-4" />
    </button>
    <JarvisCoreCanvas {preset} {runtimeState} {rmsLevel} size={340} onclick={toggleMic} />
    <div class="text-center space-y-1">
      <div class="text-[18px] font-semibold">JARVIS · {runtimeState}</div>
      <div class="text-[13px] text-[var(--text-secondary)]">{statusDetail}</div>
    </div>
  </div>
{/if}
