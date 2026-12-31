<script lang="ts">
  import { onMount } from 'svelte';
  import { appearanceStore } from '../stores/appearance.svelte';

  let canvasEl: HTMLCanvasElement | null = $state(null);
  let parallaxX = $state(0);
  let parallaxY = $state(0);

  const cfg = $derived(appearanceStore.config);
  const isCanvasMode = $derived(
    cfg.backgroundMode === 'starfield' || cfg.backgroundMode === 'particles'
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
    return () => window.removeEventListener('pointermove', onMove);
  });

  // Reactive Svelte 5 $effect: starts & cleans up Canvas2D whenever starfield or particles mounts!
  $effect(() => {
    const canvas = canvasEl;
    const mode = cfg.backgroundMode;
    const quality = cfg.quality;
    if (!canvas || !isCanvasMode) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    let raf = 0;
    let running = true;

    const resize = () => {
      canvas.width = window.innerWidth;
      canvas.height = window.innerHeight;
    };
    resize();
    window.addEventListener('resize', resize);

    const count = mode === 'starfield' ? (quality === 'ultra' ? 110 : 75) : quality === 'ultra' ? 54 : 36;
    const pts = Array.from({ length: count }, (_, i) => ({
      x: ((i * 197.3) % 1) * canvas.width + Math.random() * 40,
      y: ((i * 311.7) % 1) * canvas.height + Math.random() * 40,
      vx: mode === 'starfield' ? (Math.random() - 0.5) * 0.15 : (Math.random() - 0.5) * 0.6,
      vy: mode === 'starfield' ? 0.12 + Math.random() * 0.25 : (Math.random() - 0.5) * 0.6,
      r: mode === 'starfield' ? Math.random() * 1.6 + 0.6 : Math.random() * 2.8 + 1.4
    }));

    const draw = () => {
      if (!running) return;
      const reduced =
        typeof window !== 'undefined' &&
        window.matchMedia('(prefers-reduced-motion: reduce)').matches;
      if (document.hidden) {
        raf = requestAnimationFrame(draw);
        return;
      }
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      const speed = reduced ? 0 : Math.max(0.2, cfg.bgSpeed);
      const accent =
        getComputedStyle(document.documentElement).getPropertyValue('--accent').trim() || '#a78bfa';

      for (const p of pts) {
        p.x = (p.x + p.vx * speed + canvas.width) % canvas.width;
        p.y = (p.y + p.vy * speed + canvas.height) % canvas.height;
      }

      if (mode === 'particles') {
        ctx.strokeStyle = accent;
        ctx.lineWidth = 0.7;
        for (let i = 0; i < pts.length; i++) {
          for (let j = i + 1; j < pts.length; j++) {
            const dx = pts[i].x - pts[j].x;
            const dy = pts[i].y - pts[j].y;
            if (dx * dx + dy * dy < 140 * 140) {
              ctx.globalAlpha = 0.22;
              ctx.beginPath();
              ctx.moveTo(pts[i].x, pts[i].y);
              ctx.lineTo(pts[j].x, pts[j].y);
              ctx.stroke();
            }
          }
        }
        ctx.fillStyle = accent;
        ctx.globalAlpha = 0.85;
      } else {
        ctx.fillStyle = '#e2e8f0';
        ctx.globalAlpha = 0.9;
      }

      for (const p of pts) {
        ctx.beginPath();
        ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
        ctx.fill();
      }
      ctx.globalAlpha = 1;
      if (!reduced && quality !== 'eco') {
        raf = requestAnimationFrame(draw);
      }
    };
    draw();

    return () => {
      running = false;
      if (raf) cancelAnimationFrame(raf);
      window.removeEventListener('resize', resize);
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
    {:else if cfg.backgroundMode === 'nebula'}
      <div class="orch-bg-nebula {cfg.quality === 'eco' ? 'orch-bg-static' : ''}"></div>
    {:else if cfg.backgroundMode === 'neural'}
      <div class="orch-bg-neural"></div>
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
      <img src={cfg.backgroundImageUrl} alt="" class="w-full h-full object-cover" />
    {:else if isCanvasMode}
      <canvas bind:this={canvasEl} class="w-full h-full block"></canvas>
    {/if}
  </div>
{/if}
