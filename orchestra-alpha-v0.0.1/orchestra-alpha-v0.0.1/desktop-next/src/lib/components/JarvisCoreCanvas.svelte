<script lang="ts">
  import { onMount } from 'svelte';
  import { appearanceStore } from '../stores/appearance.svelte';
  import {
    JARVIS_PRESETS,
    type JarvisRuntimeState,
    type JarvisVisualPresetId
  } from '../utils/jarvis-presets';

  interface Props {
    preset: JarvisVisualPresetId;
    runtimeState: JarvisRuntimeState;
    rmsLevel: number;
    size?: number;
    onclick?: () => void;
  }

  let { preset, runtimeState, rmsLevel, size = 280, onclick }: Props = $props();
  let canvasEl: HTMLCanvasElement | null = $state(null);

  const cfg = $derived(JARVIS_PRESETS[preset] ?? JARVIS_PRESETS['cinematic-jarvis']);
  const quality = $derived(appearanceStore.config.quality);

  onMount(() => {
    let raf = 0;
    let running = true;
    let angle = 0;

    // Precompute Fibonacci sphere points once (zero per-frame allocation)
    const maxNodes = 60;
    const spherePts = Array.from({ length: maxNodes }, (_, i) => {
      const phi = Math.acos(1 - (2 * (i + 0.5)) / maxNodes);
      const theta = Math.PI * (1 + Math.sqrt(5)) * i;
      return {
        x: Math.sin(phi) * Math.cos(theta),
        y: Math.sin(phi) * Math.sin(theta),
        z: Math.cos(phi)
      };
    });

    const draw = () => {
      if (!running) return;
      const canvas = canvasEl;
      if (!canvas) {
        raf = requestAnimationFrame(draw);
        return;
      }
      const ctx = canvas.getContext('2d');
      if (!ctx) return;

      const reduced =
        typeof window !== 'undefined' &&
        window.matchMedia('(prefers-reduced-motion: reduce)').matches;
      if (document.hidden) {
        raf = requestAnimationFrame(draw);
        return;
      }

      const dpr = Math.min(window.devicePixelRatio || 1, quality === 'eco' ? 1 : 2);
      const targetPx = Math.round(size * dpr);
      if (canvas.width !== targetPx || canvas.height !== targetPx) {
        canvas.width = targetPx;
        canvas.height = targetPx;
      }
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, size, size);

      const cx = size / 2;
      const cy = size / 2;
      const amp = reduced ? 0 : Math.min(1, Math.max(0, rmsLevel));
      const speedMult =
        runtimeState === 'PROCESSING' || runtimeState === 'RESEARCHING'
          ? 2.2
          : runtimeState === 'LISTENING' || runtimeState === 'SPEAKING'
            ? 1.6
            : runtimeState === 'OFFLINE' || runtimeState === 'ERROR'
              ? 0.35
              : 0.7;

      if (!reduced && quality !== 'eco') {
        angle += 0.012 * speedMult;
      }

      const activePrimary =
        runtimeState === 'ERROR'
          ? '#f87171'
          : runtimeState === 'OFFLINE'
            ? '#94a3b8'
            : runtimeState === 'LISTENING'
              ? '#34d399'
              : cfg.primary;

      const baseR = size * 0.25;
      const coreR = baseR * (1 + amp * 0.24);

      // 1. Volumetric ambient halo
      const halo = ctx.createRadialGradient(cx, cy, coreR * 0.2, cx, cy, size * 0.48);
      halo.addColorStop(0, activePrimary);
      halo.addColorStop(0.45, cfg.glow);
      halo.addColorStop(1, 'transparent');
      ctx.globalAlpha = 0.45 + amp * 0.35;
      ctx.fillStyle = halo;
      ctx.beginPath();
      ctx.arc(cx, cy, size * 0.48, 0, Math.PI * 2);
      ctx.fill();
      ctx.globalAlpha = 1;

      // 2. Rotating tilted orbital holographic rings
      const rings = quality === 'eco' ? Math.min(1, cfg.ringCount) : cfg.ringCount;
      for (let r = 0; r < rings; r++) {
        ctx.save();
        ctx.translate(cx, cy);
        ctx.rotate(angle * (r % 2 === 0 ? 1 : -0.8) + r * 0.7);
        ctx.scale(1, 0.38 + (r % 3) * 0.18);
        ctx.strokeStyle = r % 2 === 0 ? activePrimary : cfg.secondary;
        ctx.globalAlpha = 0.42 + amp * 0.3;
        ctx.lineWidth = r === 0 ? 2 : 1.3;
        ctx.beginPath();
        ctx.arc(0, 0, baseR * (1.28 + r * 0.16 + amp * 0.1), 0, Math.PI * 2);
        ctx.stroke();
        ctx.restore();
      }
      ctx.globalAlpha = 1;

      // 3. 3D-projected Fibonacci neural particle sphere
      const nodeCount = quality === 'eco' ? 0 : Math.min(cfg.nodeCount, quality === 'balanced' ? 36 : 60);
      if (nodeCount > 0) {
        const cosA = Math.cos(angle);
        const sinA = Math.sin(angle);
        const projected: Array<{ x: number; y: number; z: number }> = [];
        for (let i = 0; i < nodeCount; i++) {
          const p = spherePts[i];
          const rx = p.x * cosA - p.z * sinA;
          const rz = p.x * sinA + p.z * cosA;
          const ry = p.y;
          const scale = (1.6 + rz * 0.45) * 0.55;
          projected.push({
            x: cx + rx * coreR * 1.12,
            y: cy + ry * coreR * 1.12,
            z: scale
          });
        }
        if (cfg.connectNodes && quality !== 'eco') {
          ctx.strokeStyle = cfg.secondary;
          ctx.lineWidth = 0.65;
          for (let i = 0; i < projected.length; i++) {
            for (let j = i + 1; j < projected.length; j++) {
              const dx = projected[i].x - projected[j].x;
              const dy = projected[i].y - projected[j].y;
              if (dx * dx + dy * dy < (coreR * 0.52) ** 2) {
                ctx.globalAlpha = 0.18;
                ctx.beginPath();
                ctx.moveTo(projected[i].x, projected[i].y);
                ctx.lineTo(projected[j].x, projected[j].y);
                ctx.stroke();
              }
            }
          }
        }
        for (const pt of projected) {
          ctx.globalAlpha = Math.min(1, 0.35 + pt.z * 0.65);
          ctx.fillStyle = pt.z > 0.85 ? '#ffffff' : activePrimary;
          ctx.beginPath();
          ctx.arc(pt.x, pt.y, Math.max(1.2, pt.z * 2.4), 0, Math.PI * 2);
          ctx.fill();
        }
        ctx.globalAlpha = 1;
      }

      // 4. Inner liquid-glass core sphere
      const coreGrad = ctx.createRadialGradient(
        cx - coreR * 0.25,
        cy - coreR * 0.25,
        coreR * 0.08,
        cx,
        cy,
        coreR
      );
      coreGrad.addColorStop(0, 'rgba(255,255,255,0.85)');
      coreGrad.addColorStop(0.45, activePrimary);
      coreGrad.addColorStop(1, 'rgba(15, 23, 42, 0.25)');
      ctx.fillStyle = coreGrad;
      ctx.beginPath();
      ctx.arc(cx, cy, coreR * 0.72, 0, Math.PI * 2);
      ctx.fill();

      raf = requestAnimationFrame(draw);
    };

    raf = requestAnimationFrame(draw);
    return () => {
      running = false;
      if (raf) cancelAnimationFrame(raf);
    };
  });
</script>

<button
  type="button"
  data-testid="jarvis-cinematic-core"
  onclick={onclick}
  aria-label="Interact with JARVIS Intelligence Core ({cfg.name}, state {runtimeState})"
  class="relative rounded-full focus:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)] cursor-pointer motion-control"
  style="width: {size}px; height: {size}px;"
>
  <canvas bind:this={canvasEl} style="width: {size}px; height: {size}px;" class="block"></canvas>
</button>
