<script lang="ts">
  import { onMount } from 'svelte';
  import OrchestraLogo from './OrchestraLogo.svelte';
  import { appearanceStore } from '../stores/appearance.svelte';

  let visible = $state(false);
  let fading = $state(false);

  function dismiss() {
    fading = true;
    setTimeout(() => {
      visible = false;
    }, 180);
  }

  onMount(() => {
    const reduced =
      typeof window !== 'undefined' &&
      window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    const seen =
      typeof sessionStorage !== 'undefined' && sessionStorage.getItem('orchestra.v17.6.revealed') === '1';
    if (reduced || seen || appearanceStore.config.quality === 'eco') {
      return;
    }
    if (typeof sessionStorage !== 'undefined') {
      sessionStorage.setItem('orchestra.v17.6.revealed', '1');
    }
    visible = true;
    // Ultra-fast non-blocking reveal (950ms total, immediately interruptible by click or key)
    const t1 = setTimeout(() => {
      fading = true;
    }, 750);
    const t2 = setTimeout(() => {
      visible = false;
    }, 950);
    const onKey = () => dismiss();
    window.addEventListener('keydown', onKey, { once: true });
    return () => {
      clearTimeout(t1);
      clearTimeout(t2);
      window.removeEventListener('keydown', onKey);
    };
  });
</script>

{#if visible}
  <div
    role="presentation"
    onclick={dismiss}
    data-testid="brand-launch-reveal"
    class="fixed inset-0 z-[100] flex flex-col items-center justify-center gap-4 bg-[var(--bg)]/95 transition-opacity duration-200 cursor-pointer select-none {fading
      ? 'opacity-0 pointer-events-none'
      : 'opacity-100'}"
  >
    <div class="relative flex items-center justify-center">
      <div class="absolute w-36 h-36 rounded-full bg-[var(--accent)]/20 blur-2xl"></div>
      <OrchestraLogo size={88} variant="iridescent" animated />
    </div>
    <div class="text-center space-y-1">
      <div class="text-[20px] font-semibold tracking-[0.22em] text-[var(--text)]">AI ORCHESTRA</div>
      <div class="text-[11px] tracking-[0.34em] uppercase text-[var(--text-muted)]">Omega Infinity</div>
    </div>
  </div>
{/if}
