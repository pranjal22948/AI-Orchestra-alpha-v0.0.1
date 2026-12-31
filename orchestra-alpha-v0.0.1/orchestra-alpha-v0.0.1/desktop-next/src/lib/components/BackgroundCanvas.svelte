<script lang="ts">
  import { onMount } from 'svelte';
  import { appearanceStore } from '../stores/appearance.svelte';

  let canvasEl: HTMLCanvasElement | null = $state(null);
  let parallaxX = $state(0);
  let parallaxY = $state(0);

  const cfg = $derived(appearanceStore.config);
  const isCanvasMode = $derived(
    (cfg.backgroundMode === 'starfield' || cfg.backgroundMode === 'particles') &&
      cfg.quality !== 'eco'
  );

  onMount(() => {
    const onMove = (e: PointerEvent) => {
      if (!cfg.cursorParallax || cfg.quality === 'eco' || document.hidden) {
        parallaxX = 0;
        parallaxY = 0;
        return;
      }
      const nx = e.clientX / Math.max(window.innerWidth, 1) - 0.5;
      const ny = e.clientY / Math.max(window.innerHeight, 1) - 0.5;
      parallaxX = Number((nx * -14).toFixed(1));
      parallaxY = Number((ny * -14).toFixed(1));
    };
    window.addEventListener('pointermove', onMove, { passive: true });
    let raf = 0;
    let running = true;

    const startCanvas = () => {
      const canvas = canvasEl;
      if (!canvas) return;
      const ctx = canvas.getContext('2d');
      if (!ctx) return;

      const resize = () => {
        canvas.width = window.innerWidth;
        canvas.height = window.innerHeight;
      };
      resize();
      window.addEventListener('resize', resize);

      const count = cfg.quality === 'ultra' ? 48 : 28;
      const pts = Array.from({ length: count }, () => ({
        x: Math.random() * canvas.width,
        y: Math.random() * canvas.height,
        vx: (Math.random() - 0.5) * 0.35,
        vy: (Math.random() - 0.5) * 0.35,
        r: Math.random() * 1.8 + 0.6
      }));

      const draw = () => {
        if (!running) return;
        const reduced =
          typeof window !== 'undefined' &&
          window.matchMedia('(prefers-reduced-motion: reduce)').matches;
        if (document.hidden || reduced || !isCanvasMode) {
          raf = requestAnimationFrame(draw);
          return;
        }
        ctx.clearRect(0, 0, canvas.width, canvas.height);
        const speed = Math.max(0.2, cfg.bgSpeed);
        ctx.fillStyle = getComputedStyle(document.documentElement)
          .getPropertyValue('--accent')
          .trim() || '#a78bfa';
        for (const p of pts) {
          p.x = (p.x + p.vx * speed + canvas.width) % canvas.width;
          p.y = (p.y + p.vy * speed + canvas.height) % canvas.height;
          ctx.beginPath();
          ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
          ctx.fill();
        }
        raf = requestAnimationFrame(draw);
      };
      raf = requestAnimationFrame(draw);

      return () => {
        window.removeEventListener('resize', resize);
      };
    };

    const cleanup = startCanvas();
    return () => {
      running = false;
      window.removeEventListener('pointermove', onMove);
      if (raf) cancelAnimationFrame(raf);
      cleanup?.();
    };
  });
</script>

{#if cfg.backgroundMode !== 'solid'}
  <div
    class="pointer-events-none fixed inset-0 z-0 overflow-hidden select-none transition-transform duration-300 ease-out"
    aria-hidden="true"
    style="opacity: {cfg.bgOpacity}; filter: brightness({cfg.bgBrightness}) saturate({cfg.bgSaturation ?? 1}) blur({cfg.bgBlur}px); transform: translate3d({parallaxX}px, {parallaxY}px, 0);"
  >
    {#if cfg.backgroundMode === 'aurora'}
      <div class="orch-bg-aurora {cfg.quality === 'eco' ? 'orch-bg-static' : ''}"></div>
    {:else if cfg.backgroundMode === 'liquid'}
      <div class="orch-bg-liquid {cfg.quality === 'eco' ? 'orch-bg-static' : ''}"></div>
    {:else if cfg.backgroundMode === 'mesh'}
      <div class="orch-bg-mesh {cfg.quality === 'eco' ? 'orch-bg-static' : ''}"></div>
    {:else if cfg.backgroundMode === 'orbs'}
      <div class="orch-bg-orbs {cfg.quality === 'eco' ? 'orch-bg-static' : ''}"></div>
    {:else if cfg.backgroundMode === 'waves'}
      <div class="orch-bg-waves {cfg.quality === 'eco' ? 'orch-bg-static' : ''}"></div>
    {:else if cfg.backgroundMode === 'silk'}
      <div class="orch-bg-silk {cfg.quality === 'eco' ? 'orch-bg-static' : ''}"></div>
    {:else if cfg.backgroundMode === 'geometric'}
      <div class="orch-bg-geometric"></div>
    {:else if cfg.backgroundMode === 'noise'}
      <div class="orch-bg-noise"></div>
    {:else if cfg.backgroundMode === 'wallpaper'}
      <div class="orch-bg-wallpaper"></div>
    {:else if cfg.backgroundMode === 'custom-gradient'}
      <div
        class="absolute inset-0"
        style="background: linear-gradient({cfg.gradientAngle ?? 135}deg, {(cfg.gradientStops ?? []).map((s) => `${s.color} ${s.pos}%`).join(', ')});"
      ></div>
    {:else if cfg.backgroundMode === 'custom-image' && cfg.backgroundImageUrl}
      <img
        src={cfg.backgroundImageUrl}
        alt=""
        class="w-full h-full object-cover"
      />
    {:else if isCanvasMode}
      <canvas bind:this={canvasEl} class="w-full h-full block"></canvas>
    {/if}
  </div>
{/if}
