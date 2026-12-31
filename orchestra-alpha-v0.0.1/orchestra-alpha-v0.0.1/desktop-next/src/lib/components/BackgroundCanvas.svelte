<script lang="ts">
  import { onMount } from 'svelte';
  import { appearanceStore } from '../stores/appearance.svelte';

  let canvasEl: HTMLCanvasElement | null = $state(null);
  let parallaxX = $state(0);
  let parallaxY = $state(0);

  const cfg = $derived(appearanceStore.config);
  const isCanvasMode = $derived(
    cfg.backgroundMode === 'starfield' ||
      cfg.backgroundMode === 'particles' ||
      cfg.backgroundMode === 'neural' ||
      cfg.backgroundMode === 'waves'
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
      parallaxX = Number((nx * -12).toFixed(1));
      parallaxY = Number((ny * -12).toFixed(1));
    };
    window.addEventListener('pointermove', onMove, { passive: true });
    return () => window.removeEventListener('pointermove', onMove);
  });

  // Reactive Svelte 5 $effect: adaptive-resolution Canvas2D for starfield, particles, neural & waves
  // Pauses completely on document.hidden and caches CSS palette (zero per-frame style recalc).
  $effect(() => {
    const canvas = canvasEl;
    const mode = cfg.backgroundMode;
    const quality = cfg.quality;
    const themeId = cfg.themeId;
    if (!canvas || !isCanvasMode) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    let raf = 0;
    let running = true;
    let t = 0;

    // Cache CSS palette once per effect run (instead of 60x/sec getComputedStyle)
    void themeId;
    const style = getComputedStyle(document.documentElement);
    const accent = style.getPropertyValue('--accent').trim() || '#a78bfa';
    const gradA = style.getPropertyValue('--grad-a').trim() || '#7c3aed';
    const gradB = style.getPropertyValue('--grad-b').trim() || '#06b6d4';

    // Adaptive resolution scale: saves ~44% backing-store RAM in BALANCED, 75% in ECO
    const resScale = quality === 'ultra' ? 1.0 : quality === 'balanced' ? 0.75 : 0.5;
    let w = 1;
    let h = 1;

    const resize = () => {
      w = Math.max(1, Math.round(window.innerWidth * resScale));
      h = Math.max(1, Math.round(window.innerHeight * resScale));
      canvas.width = w;
      canvas.height = h;
    };
    resize();
    window.addEventListener('resize', resize);

    const count =
      mode === 'starfield'
        ? quality === 'ultra'
          ? 140
          : quality === 'balanced'
            ? 95
            : 60
        : mode === 'neural'
          ? quality === 'ultra'
            ? 52
            : quality === 'balanced'
              ? 38
              : 28
          : quality === 'ultra'
            ? 64
            : quality === 'balanced'
              ? 44
              : 30;

    // Deterministic initial distribution so frame 1 is immediately rich & balanced
    const pts = Array.from({ length: count }, (_, i) => ({
      x: ((i * 0.61803398875) % 1) * w,
      y: (((i * 0.38196601125 + 0.17) * (i % 7 + 1)) % 1) * h,
      vx: mode === 'starfield' ? (i % 2 === 0 ? 0.08 : -0.06) : ((i % 11) - 5) * 0.08,
      vy: mode === 'starfield' ? 0.14 + (i % 5) * 0.06 : ((i % 9) - 4) * 0.08,
      r: mode === 'starfield' ? (1.0 + (i % 4) * 0.55) * resScale : (2.2 + (i % 4) * 0.9) * resScale,
      phase: i * 0.7
    }));

    const draw = () => {
      if (!running) return;
      raf = 0;
      if (document.hidden) return; // Resumed by visibilitychange

      const reduced =
        typeof window !== 'undefined' &&
        window.matchMedia('(prefers-reduced-motion: reduce)').matches;
      const speed = reduced ? 0 : Math.max(0.25, cfg.bgSpeed);
      t += 0.014 * speed;

      ctx.clearRect(0, 0, w, h);

      if (mode === 'waves') {
        // Multi-layered translucent sinusoidal ocean/silk waves
        const layers = [
          { yFrac: 0.42, amp: 28 * resScale, freq: 0.0055, color: gradA, alpha: 0.28, phase: t * 0.9 },
          { yFrac: 0.58, amp: 34 * resScale, freq: 0.0042, color: gradB, alpha: 0.24, phase: -t * 0.7 + 1.4 },
          { yFrac: 0.74, amp: 24 * resScale, freq: 0.0068, color: accent, alpha: 0.22, phase: t * 1.15 + 2.8 }
        ];
        for (const l of layers) {
          ctx.beginPath();
          ctx.moveTo(0, h);
          const step = Math.max(12, Math.round(w / 48));
          for (let x = 0; x <= w + step; x += step) {
            const y =
              h * l.yFrac +
              Math.sin(x * l.freq + l.phase) * l.amp +
              Math.cos(x * l.freq * 0.5 - l.phase * 0.6) * (l.amp * 0.45);
            ctx.lineTo(x, y);
          }
          ctx.lineTo(w, h);
          ctx.closePath();
          ctx.fillStyle = l.color;
          ctx.globalAlpha = l.alpha;
          ctx.fill();
        }
        ctx.globalAlpha = 1;
      } else {
        for (const p of pts) {
          p.x = (p.x + p.vx * speed + w) % w;
          p.y = (p.y + p.vy * speed + h) % h;
        }

        if (mode === 'particles' || mode === 'neural') {
          const maxDist = (mode === 'neural' ? 190 : 155) * resScale;
          const maxDistSq = maxDist * maxDist;
          ctx.strokeStyle = mode === 'neural' ? gradB : accent;
          ctx.lineWidth = (mode === 'neural' ? 1.1 : 0.85) * resScale;
          ctx.beginPath();
          for (let i = 0; i < pts.length; i++) {
            for (let j = i + 1; j < pts.length; j++) {
              const dx = pts[i].x - pts[j].x;
              const dy = pts[i].y - pts[j].y;
              if (dx * dx + dy * dy < maxDistSq) {
                ctx.moveTo(pts[i].x, pts[i].y);
                ctx.lineTo(pts[j].x, pts[j].y);
              }
            }
          }
          ctx.globalAlpha = mode === 'neural' ? 0.34 : 0.28;
          ctx.stroke();

          for (const p of pts) {
            const pulse = 0.65 + 0.35 * Math.sin(t * 2 + p.phase);
            ctx.fillStyle = mode === 'neural' && p.phase % 2 > 1 ? gradB : accent;
            ctx.globalAlpha = 0.72 * pulse + 0.2;
            ctx.beginPath();
            ctx.arc(p.x, p.y, p.r * (mode === 'neural' ? 1.15 : 1), 0, Math.PI * 2);
            ctx.fill();
          }
        } else {
          // Starfield with subtle warm/cool starlight variation & glow
          for (let i = 0; i < pts.length; i++) {
            const p = pts[i];
            const twinkle = 0.55 + 0.45 * Math.sin(t * 2.2 + p.phase);
            ctx.fillStyle = i % 5 === 0 ? accent : i % 7 === 0 ? gradB : '#f1f5f9';
            ctx.globalAlpha = twinkle;
            ctx.beginPath();
            ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
            ctx.fill();
          }
        }
        ctx.globalAlpha = 1;
      }

      if (!reduced && quality !== 'eco') {
        raf = requestAnimationFrame(draw);
      }
    };

    const onVisibility = () => {
      if (!document.hidden && running && !raf) {
        draw();
      }
    };
    document.addEventListener('visibilitychange', onVisibility);
    draw();

    return () => {
      running = false;
      if (raf) cancelAnimationFrame(raf);
      window.removeEventListener('resize', resize);
      document.removeEventListener('visibilitychange', onVisibility);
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
    {:else if cfg.backgroundMode === 'orbs'}
      <div class="orch-bg-orbs {cfg.quality === 'eco' ? 'orch-bg-static' : ''}"></div>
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
