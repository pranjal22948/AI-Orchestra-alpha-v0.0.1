<script lang="ts">
  // Real Web Audio API audio-reactive JARVIS orb — NEVER simulates audio amplitude.
  import { Mic, MicOff } from 'lucide-svelte';

  let listening = $state(false);
  let level = $state(0);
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
      const data = new Uint8Array(analyser.fftSize);
      listening = true;
      statusText = 'Listening (real microphone input active)';

      const tick = () => {
        if (!listening) return;
        analyser.getByteTimeDomainData(data);
        let sum = 0;
        for (let i = 0; i < data.length; i++) {
          const v = (data[i] - 128) / 128;
          sum += v * v;
        }
        level = Math.min(1, Math.sqrt(sum / data.length) * 4);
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
    <div class="mt-1.5 h-1.5 w-full rounded-full bg-[var(--elevated)] overflow-hidden">
      <div
        class="h-full rounded-full bg-[var(--accent)] transition-[width] duration-75"
        style="width: {Math.round(level * 100)}%;"
      ></div>
    </div>
  </div>
</div>
