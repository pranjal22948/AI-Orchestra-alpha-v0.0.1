<script lang="ts">
  import { onMount } from 'svelte';
  import { appearanceStore } from '../stores/appearance.svelte';
  import { appStore } from '../stores/app.svelte';
  import { sharedMotionScheduler } from '../utils/motion';
  import {
    createWebGLBackground,
    detectGraphicsCapabilities,
    type WebGLBackgroundHandle
  } from '../utils/graphics-engine';

  let canvasEl: HTMLCanvasElement | null = $state(null);
  let parallaxX = $state(0);
  let parallaxY = $state(0);
  let webglFallback = $state(false);

  const cfg = $derived(appearanceStore.config);
  const isCanvas2DMode = $derived(
    cfg.backgroundMode === 'starfield' ||
      cfg.backgroundMode === 'particles' ||
      cfg.backgroundMode === 'neural' ||
      cfg.backgroundMode === 'waves'
  );
  const isShaderMode = $derived(
    !webglFallback &&
      cfg.quality === 'ultra' &&
      (cfg.backgroundMode === 'aurora' || cfg.backgroundMode === 'liquid' || cfg.backgroundMode === 'nebula') &&
      detectGraphicsCapabilities().hardwareAccelerated
  );
  const usesCanvas = $derived(isCanvas2DMode || isShaderMode);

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

  // V17.5 Coordinated GPU/Canvas2D Background Engine:
  // - Uses sharedMotionScheduler (zero redundant rAF loops)
  // - Optional WebGL2 GLSL ES 3.00 shader in ULTRA when real hardware GPU is verified
  // - Intelligently throttles competing background repaints when JARVIS workspace is active
  // - Adaptive resolution + cached CSS palette + instant pause on document.hidden
  $effect(() => {
    const canvas = canvasEl;
    const mode = cfg.backgroundMode;
    const quality = cfg.quality;
    const themeId = cfg.themeId;
    const shaderActive = isShaderMode;
    if (!canvas || !usesCanvas) return;

    void themeId;
    const style = getComputedStyle(document.documentElement);
    const accent = style.getPropertyValue('--accent').trim() || '#a78bfa';
    const gradA = style.getPropertyValue('--grad-a').trim() || '#7c3aed';
    const gradB = style.getPropertyValue('--grad-b').trim() || '#06b6d4';

    const caps = detectGraphicsCapabilities();
    const resScale =
      quality === 'eco'
        ? 0.45
        : quality === 'balanced'
          ? caps.hardwareAccelerated
            ? 0.75
            : 0.5
          : caps.hardwareAccelerated
            ? 0.9
            : 0.65;

    let w = 1;
    let h = 1;
    let t = 0;
    let frameSkipCounter = 0;

    if (shaderActive && (mode === 'aurora' || mode === 'liquid' || mode === 'nebula')) {
      const handle: WebGLBackgroundHandle | null = createWebGLBackground(
        canvas,
        mode,
        gradA,
        gradB,
        accent,
        () => {
          webglFallback = true;
        }
      );
      if (handle) {
        const resize = () => {
          w = Math.max(1, Math.round(window.innerWidth * resScale));
          h = Math.max(1, Math.round(window.innerHeight * resScale));
          handle.resize(w, h);
        };
        resize();
        window.addEventListener('resize', resize);
        handle.render(0);

        const unsub = sharedMotionScheduler.subscribe((_now, dtSec) => {
          const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
          if (reduced || quality === 'eco') return;
          if (appStore.workspace === 'jarvis' && (++frameSkipCounter % 3 !== 0)) return;
          t += dtSec * Math.max(0.25, cfg.bgSpeed);
          handle.render(t);
        });
        return () => {
          unsub();
          window.removeEventListener('resize', resize);
          handle.dispose();
        };
      }
    }

    const ctx = canvas.getContext('2d');
    if (!ctx) return;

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
          ? 120
          : quality === 'balanced'
            ? 84
            : 56
        : mode === 'neural'
          ? quality === 'ultra'
            ? 44
            : quality === 'balanced'
              ? 32
              : 24
          : quality === 'ultra'
            ? 56
            : quality === 'balanced'
              ? 38
              : 26;

    const pts = Array.from({ length: count }, (_, i) => ({
      x: ((i * 0.61803398875) % 1) * w,
      y: (((i * 0.38196601125 + 0.17) * ((i % 7) + 1)) % 1) * h,
      vx: mode === 'starfield' ? (i % 2 === 0 ? 0.08 : -0.06) : ((i % 11) - 5) * 0.08,
      vy: mode === 'starfield' ? 0.14 + (i % 5) * 0.06 : ((i % 9) - 4) * 0.08,
      r: mode === 'starfield' ? (1.0 + (i % 4) * 0.55) * resScale : (2.2 + (i % 4) * 0.9) * resScale,
      phase: i * 0.7
    }));

    const drawFrame = (dtSec: number, isInitial = false) => {
      const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
      const speed = reduced ? 0 : Math.max(0.25, cfg.bgSpeed);
      t += dtSec * 0.85 * speed;

      ctx.clearRect(0, 0, w, h);

      if (mode === 'waves') {
        const layers = [
          { yFrac: 0.42, amp: 28 * resScale, freq: 0.0055, color: gradA, alpha: 0.28, phase: t * 0.9 },
          { yFrac: 0.58, amp: 34 * resScale, freq: 0.0042, color: gradB, alpha: 0.24, phase: -t * 0.7 + 1.4 },
          { yFrac: 0.74, amp: 24 * resScale, freq: 0.0068, color: accent, alpha: 0.22, phase: t * 1.15 + 2.8 }
        ];
        for (const l of layers) {
          ctx.beginPath();
          ctx.moveTo(0, h);
          const step = Math.max(14, Math.round(w / 40));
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
        if (!isInitial) {
          const stepScale = dtSec * 60 * speed;
          for (const p of pts) {
            p.x = (p.x + p.vx * stepScale + w) % w;
            p.y = (p.y + p.vy * stepScale + h) % h;
          }
        }

        if (mode === 'particles' || mode === 'neural') {
          const maxDist = (mode === 'neural' ? 185 : 150) * resScale;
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

          ctx.fillStyle = accent;
          ctx.globalAlpha = 0.86;
          ctx.beginPath();
          for (const p of pts) {
            ctx.moveTo(p.x + p.r, p.y);
            ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
          }
          ctx.fill();
        } else {
          ctx.fillStyle = '#f1f5f9';
          ctx.globalAlpha = 0.88;
          ctx.beginPath();
          for (const p of pts) {
            ctx.moveTo(p.x + p.r, p.y);
            ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
          }
          ctx.fill();
        }
        ctx.globalAlpha = 1;
      }
    };

    drawFrame(0, true);

    if (quality === 'eco') {
      return () => {
        window.removeEventListener('resize', resize);
      };
    }

    const unsub = sharedMotionScheduler.subscribe((_now, dtSec) => {
      const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
      if (reduced) return;
      // When JARVIS core is actively rendering in foreground, throttle competing full-screen
      // background repaints (every 4th frame on software GL, every 2nd on GPU) to lock 60 FPS.
      if (appStore.workspace === 'jarvis') {
        const mod = caps.hardwareAccelerated ? 2 : 4;
        if (++frameSkipCounter % mod !== 0) return;
      }
      drawFrame(dtSec, false);
    });

    return () => {
      unsub();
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
    {#if usesCanvas}
      <canvas bind:this={canvasEl} class="w-full h-full block"></canvas>
    {:else if cfg.backgroundMode === 'aurora'}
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
      <img src={cfg.backgroundImageUrl} alt="" decoding="async" class="w-full h-full object-cover" />
    {/if}
  </div>
{/if}
