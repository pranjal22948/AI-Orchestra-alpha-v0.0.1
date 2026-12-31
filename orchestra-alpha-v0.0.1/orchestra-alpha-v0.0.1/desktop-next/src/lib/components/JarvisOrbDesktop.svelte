<script lang="ts">
  // V17.1 Real Web Audio API audio-reactive JARVIS orb + Full-Screen Voice Mode
  // NEVER simulates audio amplitude or fake frequency bars when idle.
  import { Maximize2, Mic, MicOff, X } from 'lucide-svelte';

  let listening = $state(false);
  let fullscreen = $state(false);
  let level = $state(0);
  let bars = $state<number[]>(Array(20).fill(0));
  let statusText = $state('Ready (click to listen via real microphone)');
  let stream: MediaStream | null = null;
  let audioCtx: AudioContext | null = null;
  let raf = 0;

  async function toggleMic(): Promise<void> {
    if (listening) {
      stopMic();
      return;
    }
    if (typeof navigator === 'undefined' || !navigator.mediaDevices?.getUserMedia) {
      statusText = 'Microphone API unavailable in this environment.';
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
      listening = true;
      statusText = 'Listening (real microphone input active)';

      const tick = () => {
        if (!listening) return;
        analyser.getByteTimeDomainData(timeData);
        analyser.getByteFrequencyData(freqData);
        let sum = 0;
        for (let i = 0; i < timeData.length; i++) {
          const v = (timeData[i] - 128) / 128;
          sum += v * v;
        }
        level = Math.min(1, Math.sqrt(sum / timeData.length) * 4);
        const nextBars: number[] = [];
        for (let b = 0; b < 20; b++) {
          nextBars.push(Math.min(1, freqData[b * 2] / 255));
        }
        bars = nextBars;
        raf = requestAnimationFrame(tick);
      };
      raf = requestAnimationFrame(tick);
    } catch {
      statusText = 'Microphone permission denied or no audio device detected.';
      stopMic();
    }
  }

  function stopMic(): void {
    listening = false;
    level = 0;
    bars = Array(20).fill(0);
    if (raf) cancelAnimationFrame(raf);
    stream?.getTracks().forEach((t) => t.stop());
    stream = null;
    audioCtx?.close().catch(() => {});
    audioCtx = null;
    if (!statusText.includes('denied') && !statusText.includes('unavailable')) {
      statusText = 'Ready (click to listen via real microphone)';
    }
  }
</script>

<div class="flex items-center gap-3 p-3 rounded-xl border border-[var(--border)] bg-[var(--surface)] glass-surface">
  <button
    type="button"
    data-testid="jarvis-real-mic-btn"
    onclick={toggleMic}
    aria-label={listening ? 'Stop JARVIS microphone' : 'Start JARVIS microphone'}
    class="relative w-12 h-12 rounded-full flex items-center justify-center motion-control cursor-pointer shrink-0"
    style="background: radial-gradient(circle at 35% 35%, var(--accent), var(--grad-b, #38bdf8)); transform: scale({1 + level * 0.22}); box-shadow: 0 0 {8 + level * 28}px var(--accent-soft);"
  >
    {#if listening}
      <MicOff class="w-5 h-5 text-white" />
    {:else}
      <Mic class="w-5 h-5 text-white" />
    {/if}
  </button>
  <div class="min-w-0 flex-1">
    <div class="text-[13px] font-semibold">JARVIS Voice Orb</div>
    <div class="text-[11.5px] text-[var(--text-secondary)] truncate">{statusText}</div>
    <div class="mt-1.5 flex items-end gap-0.5 h-3">
      {#each bars as b}
        <div
          class="flex-1 rounded-full bg-[var(--accent)] transition-[height] duration-75"
          style="height: {Math.max(12, Math.round(b * 100))}%; opacity: {listening ? 0.9 : 0.25};"
        ></div>
      {/each}
    </div>
  </div>
  <button
    type="button"
    data-testid="jarvis-fullscreen-btn"
    onclick={() => (fullscreen = true)}
    title="Full-screen voice mode"
    aria-label="Open full-screen JARVIS voice mode"
    class="w-8 h-8 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] flex items-center justify-center motion-control cursor-pointer shrink-0"
  >
    <Maximize2 class="w-3.5 h-3.5" />
  </button>
</div>

{#if fullscreen}
  <div
    class="fixed inset-0 z-50 flex flex-col items-center justify-center gap-8 bg-[var(--bg)]/95 glass-surface motion-overlay p-6"
    role="dialog"
    aria-label="JARVIS Full-Screen Voice Mode"
  >
    <button
      type="button"
      onclick={() => (fullscreen = false)}
      aria-label="Close full-screen voice mode"
      class="absolute top-5 right-5 w-10 h-10 rounded-full border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--hover)] flex items-center justify-center motion-control cursor-pointer"
    >
      <X class="w-4 h-4" />
    </button>

    <button
      type="button"
      onclick={toggleMic}
      aria-label={listening ? 'Stop listening' : 'Start listening'}
      class="w-40 h-40 rounded-full flex items-center justify-center motion-control cursor-pointer"
      style="background: radial-gradient(circle at 35% 35%, var(--accent), var(--grad-b, #38bdf8)); transform: scale({1 + level * 0.28}); box-shadow: 0 0 {24 + level * 80}px var(--accent-soft);"
    >
      {#if listening}
        <MicOff class="w-12 h-12 text-white" />
      {:else}
        <Mic class="w-12 h-12 text-white" />
      {/if}
    </button>

    <div class="flex items-end justify-center gap-1.5 h-16 w-full max-w-[360px]">
      {#each bars as b}
        <div
          class="flex-1 rounded-full bg-[var(--accent)] transition-[height] duration-75"
          style="height: {Math.max(8, Math.round(b * 100))}%; opacity: {listening ? 0.95 : 0.25};"
        ></div>
      {/each}
    </div>

    <div class="text-center space-y-1">
      <div class="text-[18px] font-semibold">JARVIS Offline Voice</div>
      <div class="text-[13px] text-[var(--text-secondary)]">{statusText}</div>
    </div>
  </div>
{/if}
