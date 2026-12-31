<script lang="ts">
  import { onMount } from 'svelte';
  import { appearanceStore } from '../stores/appearance.svelte';
  import {
    JARVIS_PRESETS,
    type JarvisRuntimeState,
    type JarvisVisualPresetId
  } from '../utils/jarvis-presets';
  import { SPRING_PRESETS, stepSpring, type SpringState } from '../utils/motion';

  interface Props {
    preset: JarvisVisualPresetId;
    runtimeState: JarvisRuntimeState;
    rmsLevel: number;
    freqBands?: number[];
    size?: number;
    onclick?: () => void;
  }

  let {
    preset,
    runtimeState,
    rmsLevel,
    freqBands = [],
    size = 280,
    onclick
  }: Props = $props();
  let canvasEl: HTMLCanvasElement | null = $state(null);

  const cfg = $derived(JARVIS_PRESETS[preset] ?? JARVIS_PRESETS['cinematic-jarvis']);
  const quality = $derived(appearanceStore.config.quality);

  // Interactive pointer / touch state (zero allocations per frame)
  let pointerTargetX = 0;
  let pointerTargetY = 0;
  let pointerActive = false;
  let deformTarget = 0;
  let wakeRender: (() => void) | null = null;

  function parseHex(hex: string): [number, number, number] {
    const clean = hex.replace('#', '');
    if (clean.length !== 6) return [56, 189, 248];
    return [
      parseInt(clean.slice(0, 2), 16) || 0,
      parseInt(clean.slice(2, 4), 16) || 0,
      parseInt(clean.slice(4, 6), 16) || 0
    ];
  }

  function rgbStr(c: [number, number, number], a = 1): string {
    return `rgba(${Math.round(c[0])}, ${Math.round(c[1])}, ${Math.round(c[2])}, ${a})`;
  }

  function onPointerMove(e: PointerEvent) {
    const el = e.currentTarget as HTMLElement | null;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    pointerTargetX = Math.max(-1, Math.min(1, ((e.clientX - rect.left) / Math.max(rect.width, 1)) * 2 - 1));
    pointerTargetY = Math.max(-1, Math.min(1, ((e.clientY - rect.top) / Math.max(rect.height, 1)) * 2 - 1));
    pointerActive = true;
  }

  function onPointerLeave() {
    pointerTargetX = 0;
    pointerTargetY = 0;
    pointerActive = false;
    deformTarget = 0;
  }

  function onPointerDown() {
    deformTarget = 1;
  }

  function onPointerUp() {
    deformTarget = 0;
  }

  onMount(() => {
    let raf = 0;
    let running = true;
    let angle = 0;
    let lastTs = performance.now();

    // Fluid spring states for cursor tilt, touch deformation, and audio smoothing
    let tiltX: SpringState = { value: 0, velocity: 0, settled: true };
    let tiltY: SpringState = { value: 0, velocity: 0, settled: true };
    let deform: SpringState = { value: 0, velocity: 0, settled: true };
    let smoothAmp: SpringState = { value: 0, velocity: 0, settled: true };

    // Smoothly interpolated palette RGB for fluid personality transitions
    let curPrimary: [number, number, number] = parseHex(cfg.primary);
    let curSecondary: [number, number, number] = parseHex(cfg.secondary);

    // Precompute Fibonacci sphere points once (zero per-frame allocation)
    const maxNodes = 64;
    const spherePts = Array.from({ length: maxNodes }, (_, i) => {
      const phi = Math.acos(1 - (2 * (i + 0.5)) / maxNodes);
      const theta = Math.PI * (1 + Math.sqrt(5)) * i;
      return {
        x: Math.sin(phi) * Math.cos(theta),
        y: Math.sin(phi) * Math.sin(theta),
        z: Math.cos(phi)
      };
    });
    const projX = new Float32Array(maxNodes);
    const projY = new Float32Array(maxNodes);
    const projZ = new Float32Array(maxNodes);

    const draw = (now: number) => {
      if (!running) return;
      raf = 0;
      if (document.hidden) return; // Resumed by visibilitychange (zero background spin)

      const canvas = canvasEl;
      if (!canvas) {
        raf = requestAnimationFrame(draw);
        return;
      }
      const ctx = canvas.getContext('2d');
      if (!ctx) return;

      const dtSec = Math.min(0.05, Math.max(0.001, (now - lastTs) / 1000));
      lastTs = now;

      const reduced =
        typeof window !== 'undefined' &&
        window.matchMedia('(prefers-reduced-motion: reduce)').matches;
      const isEco = quality === 'eco' || reduced;

      // Adaptive DPR cap to protect WebKitGTK PSS memory
      const maxDpr = quality === 'ultra' ? 2 : quality === 'balanced' ? 1.5 : 1;
      const dpr = Math.min(window.devicePixelRatio || 1, maxDpr);
      const targetPx = Math.round(size * dpr);
      if (canvas.width !== targetPx || canvas.height !== targetPx) {
        canvas.width = targetPx;
        canvas.height = targetPx;
      }
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, size, size);

      // Step springs for cursor tilt, touch deformation & audio reactivity
      tiltX = stepSpring(tiltX, isEco ? 0 : pointerTargetX, SPRING_PRESETS.fluid, dtSec);
      tiltY = stepSpring(tiltY, isEco ? 0 : pointerTargetY, SPRING_PRESETS.fluid, dtSec);
      deform = stepSpring(deform, isEco ? 0 : deformTarget, SPRING_PRESETS.elastic, dtSec);
      smoothAmp = stepSpring(
        smoothAmp,
        reduced ? 0 : Math.min(1, Math.max(0, rmsLevel)),
        SPRING_PRESETS.snappy,
        dtSec
      );

      // Fluid color interpolation between personalities & runtime states
      const targetPrimaryHex =
        runtimeState === 'ERROR'
          ? '#f87171'
          : runtimeState === 'OFFLINE'
            ? '#94a3b8'
            : runtimeState === 'LISTENING'
              ? '#34d399'
              : runtimeState === 'RESEARCHING'
                ? '#38bdf8'
                : runtimeState === 'EXECUTING'
                  ? '#fbbf24'
                  : cfg.primary;
      const tp = parseHex(targetPrimaryHex);
      const ts = parseHex(cfg.secondary);
      const lerpFactor = isEco ? 1 : Math.min(1, dtSec * 8);
      for (let k = 0; k < 3; k++) {
        curPrimary[k] += (tp[k] - curPrimary[k]) * lerpFactor;
        curSecondary[k] += (ts[k] - curSecondary[k]) * lerpFactor;
      }

      const cx = size / 2 + tiltX.value * 8;
      const cy = size / 2 + tiltY.value * 8;
      const amp = smoothAmp.value;
      const press = deform.value;
      const speedMult =
        runtimeState === 'PROCESSING' || runtimeState === 'RESEARCHING' || runtimeState === 'EXECUTING'
          ? 2.2
          : runtimeState === 'LISTENING' || runtimeState === 'SPEAKING'
            ? 1.6
            : runtimeState === 'OFFLINE' || runtimeState === 'ERROR'
              ? 0.35
              : 0.75;

      if (!isEco) {
        angle += dtSec * 0.9 * speedMult;
      }

      const baseR = size * 0.245;
      const coreR = baseR * (1 + amp * 0.22 - press * 0.1);

      // 1. Volumetric ambient halo
      const halo = ctx.createRadialGradient(cx, cy, coreR * 0.18, cx, cy, size * 0.48);
      halo.addColorStop(0, rgbStr(curPrimary, 0.55 + amp * 0.3));
      halo.addColorStop(0.5, rgbStr(curSecondary, 0.22 + amp * 0.18));
      halo.addColorStop(1, 'rgba(0,0,0,0)');
      ctx.fillStyle = halo;
      ctx.beginPath();
      ctx.arc(cx, cy, size * 0.48, 0, Math.PI * 2);
      ctx.fill();

      // 2. Preset-specific distinctive geometric signatures
      const pId = cfg.id;

      if (pId === 'aurora-orb') {
        // Flowing multi-layered aurora ribbons
        for (let r = 0; r < 3; r++) {
          ctx.save();
          ctx.translate(cx, cy);
          ctx.rotate(angle * (0.5 + r * 0.25) + r * 1.1 + tiltX.value * 0.4);
          ctx.strokeStyle = r % 2 === 0 ? rgbStr(curPrimary, 0.65) : rgbStr(curSecondary, 0.55);
          ctx.lineWidth = 3 - r * 0.6;
          ctx.beginPath();
          for (let a = 0; a <= 64; a++) {
            const t = (a / 64) * Math.PI * 2;
            const wave = Math.sin(t * 3 + angle * 2 + r) * (10 + amp * 14);
            const rad = baseR * (1.2 + r * 0.18) + wave;
            const px = Math.cos(t) * rad;
            const py = Math.sin(t) * rad * 0.72;
            if (a === 0) ctx.moveTo(px, py);
            else ctx.lineTo(px, py);
          }
          ctx.closePath();
          ctx.stroke();
          ctx.restore();
        }
      } else if (pId === 'minimal-voice') {
        // Precision concentric acoustic pulse rings + radial frequency ticks
        for (let r = 0; r < 3; r++) {
          ctx.strokeStyle = rgbStr(curPrimary, 0.48 - r * 0.12);
          ctx.lineWidth = r === 0 ? 1.8 : 1.0;
          ctx.beginPath();
          ctx.arc(cx, cy, baseR * (1.05 + r * 0.26 + amp * 0.15), 0, Math.PI * 2);
          ctx.stroke();
        }
        const ticks = 32;
        ctx.strokeStyle = rgbStr(curSecondary, 0.65);
        ctx.lineWidth = 1.4;
        for (let i = 0; i < ticks; i++) {
          const theta = (i / ticks) * Math.PI * 2 + angle * 0.3;
          const band = freqBands.length > 0 ? freqBands[i % freqBands.length] : amp;
          const r0 = baseR * 1.15;
          const r1 = r0 + 5 + band * 18;
          ctx.beginPath();
          ctx.moveTo(cx + Math.cos(theta) * r0, cy + Math.sin(theta) * r0);
          ctx.lineTo(cx + Math.cos(theta) * r1, cy + Math.sin(theta) * r1);
          ctx.stroke();
        }
      } else if (pId === 'cosmic-intelligence') {
        // Spiral galaxy arms
        for (let arm = 0; arm < 3; arm++) {
          const baseArm = (arm / 3) * Math.PI * 2 + angle * 0.6;
          for (let s = 0; s < 16; s++) {
            const frac = s / 16;
            const theta = baseArm + frac * 2.4;
            const rad = baseR * (0.55 + frac * 1.15 + amp * 0.12);
            const sx = cx + Math.cos(theta) * rad + tiltX.value * frac * 10;
            const sy = cy + Math.sin(theta) * rad * 0.78 + tiltY.value * frac * 10;
            ctx.fillStyle = s % 2 === 0 ? rgbStr(curPrimary, 0.85 - frac * 0.5) : rgbStr(curSecondary, 0.8 - frac * 0.5);
            ctx.beginPath();
            ctx.arc(sx, sy, Math.max(1.2, (1 - frac) * 3.2), 0, Math.PI * 2);
            ctx.fill();
          }
        }
      } else {
        // Interactive tilted orbital rings (count & dash pattern vary by preset)
        const rings = quality === 'eco' ? Math.min(2, Math.max(1, cfg.ringCount)) : Math.max(2, cfg.ringCount);
        for (let r = 0; r < rings; r++) {
          ctx.save();
          ctx.translate(cx, cy);
          const dir = r % 2 === 0 ? 1 : -0.85;
          ctx.rotate(angle * dir + r * (pId === 'quantum-rings' ? 0.55 : 0.85) + tiltX.value * 0.45);
          ctx.scale(1, (pId === 'holographic-core' ? 0.52 : 0.36) + (r % 3) * 0.16 + tiltY.value * 0.12);
          ctx.strokeStyle = r % 2 === 0 ? rgbStr(curPrimary, 0.58 + amp * 0.25) : rgbStr(curSecondary, 0.5 + amp * 0.25);
          ctx.lineWidth = r === 0 ? 2.1 : 1.3;
          if (pId === 'holographic-core' || pId === 'orchestra-omega') {
            ctx.setLineDash([12, 6]);
          }
          const ringR = baseR * (1.26 + r * 0.15 + amp * 0.1 + press * 0.08);
          ctx.beginPath();
          ctx.arc(0, 0, ringR, 0, Math.PI * 2);
          ctx.stroke();
          ctx.setLineDash([]);

          // Orbiting electron / telemetry node on each ring
          const nodeTheta = angle * (1.8 + r * 0.4) * dir;
          ctx.fillStyle = '#ffffff';
          ctx.beginPath();
          ctx.arc(Math.cos(nodeTheta) * ringR, Math.sin(nodeTheta) * ringR, 2.5 + amp * 1.4, 0, Math.PI * 2);
          ctx.fill();
          ctx.restore();
        }
      }

      // 3. 3D-projected cursor- & audio-reactive Fibonacci neural particle sphere
      const nodeCount =
        quality === 'eco'
          ? Math.min(18, cfg.nodeCount)
          : Math.min(cfg.nodeCount, quality === 'balanced' ? 40 : maxNodes);
      if (nodeCount > 0 && pId !== 'minimal-voice') {
        const yaw = angle + tiltX.value * 0.75;
        const pitch = tiltY.value * 0.65;
        const cosY = Math.cos(yaw);
        const sinY = Math.sin(yaw);
        const cosP = Math.cos(pitch);
        const sinP = Math.sin(pitch);

        for (let i = 0; i < nodeCount; i++) {
          const p = spherePts[i];
          const bandBoost =
            freqBands.length > 0 ? 1 + freqBands[i % freqBands.length] * 0.26 : 1 + amp * 0.15;
          const rx = p.x * cosY - p.z * sinY;
          const rz0 = p.x * sinY + p.z * cosY;
          const ry = p.y * cosP - rz0 * sinP;
          const rz = p.y * sinP + rz0 * cosP;
          const scale = (1.6 + rz * 0.45) * 0.55;
          const radial = coreR * 1.12 * bandBoost * (1 + press * 0.12);
          projX[i] = cx + rx * radial;
          projY[i] = cy + ry * radial;
          projZ[i] = scale;
        }

        if (cfg.connectNodes && quality !== 'eco') {
          ctx.strokeStyle = rgbStr(curSecondary, 0.24);
          ctx.lineWidth = 0.7;
          const threshSq = (coreR * 0.56) ** 2;
          ctx.beginPath();
          for (let i = 0; i < nodeCount; i++) {
            for (let j = i + 1; j < nodeCount; j++) {
              const dx = projX[i] - projX[j];
              const dy = projY[i] - projY[j];
              if (dx * dx + dy * dy < threshSq) {
                ctx.moveTo(projX[i], projY[i]);
                ctx.lineTo(projX[j], projY[j]);
              }
            }
          }
          ctx.stroke();
        }

        for (let i = 0; i < nodeCount; i++) {
          const z = projZ[i];
          ctx.fillStyle = z > 0.86 ? 'rgba(255,255,255,0.92)' : rgbStr(curPrimary, Math.min(1, 0.38 + z * 0.6));
          ctx.beginPath();
          ctx.arc(projX[i], projY[i], Math.max(1.3, z * 2.5), 0, Math.PI * 2);
          ctx.fill();
        }
      }

      // 4. Inner liquid-glass / obsidian eclipse core sphere
      if (pId === 'liquid-intelligence') {
        ctx.save();
        ctx.translate(cx, cy);
        const grad = ctx.createRadialGradient(-coreR * 0.2, -coreR * 0.2, coreR * 0.1, 0, 0, coreR * 0.9);
        grad.addColorStop(0, 'rgba(255,255,255,0.9)');
        grad.addColorStop(0.5, rgbStr(curPrimary, 0.9));
        grad.addColorStop(1, rgbStr(curSecondary, 0.35));
        ctx.fillStyle = grad;
        ctx.beginPath();
        for (let i = 0; i <= 48; i++) {
          const t = (i / 48) * Math.PI * 2;
          const wobble = Math.sin(t * 4 + angle * 2.5) * (4 + amp * 9 + press * 6) + Math.cos(t * 3 - angle * 1.7) * 3;
          const r = coreR * 0.78 + wobble;
          const px = Math.cos(t) * r;
          const py = Math.sin(t) * r;
          if (i === 0) ctx.moveTo(px, py);
          else ctx.lineTo(px, py);
        }
        ctx.closePath();
        ctx.fill();
        ctx.restore();
      } else if (pId === 'midnight-amoled') {
        // Obsidian eclipse core with glowing rim corona
        ctx.strokeStyle = rgbStr(curPrimary, 0.95);
        ctx.lineWidth = 3.2 + amp * 2.5;
        ctx.beginPath();
        ctx.arc(cx, cy, coreR * 0.72, 0, Math.PI * 2);
        ctx.stroke();
        ctx.fillStyle = '#05070b';
        ctx.beginPath();
        ctx.arc(cx, cy, coreR * 0.68, 0, Math.PI * 2);
        ctx.fill();
      } else {
        const coreGrad = ctx.createRadialGradient(
          cx - coreR * 0.25 + tiltX.value * 6,
          cy - coreR * 0.25 + tiltY.value * 6,
          coreR * 0.08,
          cx,
          cy,
          coreR
        );
        coreGrad.addColorStop(0, 'rgba(255,255,255,0.88)');
        coreGrad.addColorStop(0.45, rgbStr(curPrimary, 0.92));
        coreGrad.addColorStop(1, 'rgba(15, 23, 42, 0.25)');
        ctx.fillStyle = coreGrad;
        ctx.beginPath();
        ctx.arc(cx, cy, coreR * 0.72, 0, Math.PI * 2);
        ctx.fill();
      }

      if (!isEco || pointerActive || !deform.settled || !tiltX.settled) {
        raf = requestAnimationFrame(draw);
      }
    };

    const startLoop = () => {
      if (!running || document.hidden || raf) return;
      lastTs = performance.now();
      raf = requestAnimationFrame(draw);
    };
    wakeRender = startLoop;

    const onVisibility = () => {
      if (!document.hidden) startLoop();
    };
    document.addEventListener('visibilitychange', onVisibility);
    startLoop();

    return () => {
      running = false;
      wakeRender = null;
      if (raf) cancelAnimationFrame(raf);
      document.removeEventListener('visibilitychange', onVisibility);
    };
  });

  // Re-trigger render when preset, state, or quality changes (including ECO mode)
  $effect(() => {
    void preset;
    void runtimeState;
    void quality;
    void rmsLevel;
    wakeRender?.();
  });
</script>

<button
  type="button"
  data-testid="jarvis-cinematic-core"
  onclick={onclick}
  onpointermove={onPointerMove}
  onpointerleave={onPointerLeave}
  onpointerdown={onPointerDown}
  onpointerup={onPointerUp}
  aria-label="Interact with JARVIS Intelligence Core ({cfg.name}, state {runtimeState})"
  class="relative rounded-full focus:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent)] cursor-pointer motion-control touch-none select-none"
  style="width: {size}px; height: {size}px;"
>
  <canvas bind:this={canvasEl} style="width: {size}px; height: {size}px;" class="block"></canvas>
</button>
