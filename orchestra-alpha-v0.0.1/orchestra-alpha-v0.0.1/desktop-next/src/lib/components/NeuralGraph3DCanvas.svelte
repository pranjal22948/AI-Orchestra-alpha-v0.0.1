<script lang="ts">
  import { onMount } from 'svelte';
  import { appearanceStore } from '../stores/appearance.svelte';
  import { sharedMotionScheduler } from '../utils/motion';
  import {
    NEURAL_NODE_STYLES,
    projectNodes,
    type NeuralEdge,
    type NeuralNode,
    type ProjectedPoint
  } from '../utils/neural-graph-3d';

  interface Props {
    nodes: NeuralNode[];
    edges: NeuralEdge[];
    viewMode: '3d' | '2d';
    selectedId: string | null;
    focusMode?: boolean;
    ambientParticles?: boolean;
    highlightQuery?: string;
    onSelect: (node: NeuralNode | null) => void;
  }

  let {
    nodes,
    edges,
    viewMode = '3d',
    selectedId = null,
    focusMode = false,
    ambientParticles = true,
    highlightQuery = '',
    onSelect
  }: Props = $props();

  let canvasEl: HTMLCanvasElement | null = $state(null);
  let yaw = $state(0.42);
  let pitch = $state(0.24);
  let zoom = $state(1.0);
  let panX = $state(0);
  let panY = $state(0);
  let hoveredId = $state<string | null>(null);
  let dragging = false;
  let panDragging = false;
  let lastX = 0;
  let lastY = 0;
  let moved = false;
  let lastProjected: ProjectedPoint[] = [];

  const quality = $derived(appearanceStore.config.quality);

  function onPointerDown(e: PointerEvent) {
    dragging = true;
    panDragging = e.shiftKey || e.button === 1 || viewMode === '2d';
    lastX = e.clientX;
    lastY = e.clientY;
    moved = false;
  }

  function onPointerMove(e: PointerEvent) {
    const rect = canvasEl?.getBoundingClientRect();
    if (dragging) {
      const dx = e.clientX - lastX;
      const dy = e.clientY - lastY;
      if (Math.abs(dx) + Math.abs(dy) > 3) moved = true;
      lastX = e.clientX;
      lastY = e.clientY;
      if (panDragging) {
        panX += dx;
        panY += dy;
      } else {
        yaw += dx * 0.007;
        pitch = Math.max(-1.2, Math.min(1.2, pitch + dy * 0.007));
      }
      return;
    }
    if (!rect) return;
    const mx = e.clientX - rect.left;
    const my = e.clientY - rect.top;
    let found: string | null = null;
    for (let i = lastProjected.length - 1; i >= 0; i--) {
      const p = lastProjected[i];
      const st = NEURAL_NODE_STYLES[p.node.kind] ?? NEURAL_NODE_STYLES.entity;
      const r = st.radius * p.scale + 5;
      const dx = mx - p.sx;
      const dy = my - p.sy;
      if (dx * dx + dy * dy <= r * r) {
        found = p.node.id;
        break;
      }
    }
    hoveredId = found;
  }

  function onPointerUp(e: PointerEvent) {
    if (!moved && canvasEl) {
      const rect = canvasEl.getBoundingClientRect();
      const mx = e.clientX - rect.left;
      const my = e.clientY - rect.top;
      let hit: NeuralNode | null = null;
      for (let i = lastProjected.length - 1; i >= 0; i--) {
        const p = lastProjected[i];
        const st = NEURAL_NODE_STYLES[p.node.kind] ?? NEURAL_NODE_STYLES.entity;
        const r = st.radius * p.scale + 7;
        if ((mx - p.sx) ** 2 + (my - p.sy) ** 2 <= r * r) {
          hit = p.node;
          break;
        }
      }
      onSelect(hit);
    }
    dragging = false;
    panDragging = false;
  }

  function onWheel(e: WheelEvent) {
    e.preventDefault();
    const factor = e.deltaY < 0 ? 1.09 : 0.92;
    zoom = Math.max(0.45, Math.min(2.8, zoom * factor));
  }

  onMount(() => {
    const stars = Array.from({ length: 44 }, (_, i) => ({
      x: ((i * 0.61803398) % 1),
      y: (((i * 0.38196601) * ((i % 5) + 1)) % 1),
      r: 0.8 + (i % 3) * 0.55
    }));

    const renderFrame = (dtSec: number) => {
      const canvas = canvasEl;
      if (!canvas) return;
      const ctx = canvas.getContext('2d');
      if (!ctx) return;

      const rect = canvas.getBoundingClientRect();
      const w = Math.max(300, Math.round(rect.width));
      const h = Math.max(240, Math.round(rect.height));
      const dpr = Math.min(window.devicePixelRatio || 1, quality === 'eco' ? 1 : 1.5);
      if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
        canvas.width = Math.round(w * dpr);
        canvas.height = Math.round(h * dpr);
      }
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, w, h);

      const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
      if (!dragging && viewMode === '3d' && !reduced && quality !== 'eco') {
        yaw += dtSec * 0.14;
      }

      // Optional ambient particles (clearly decorative, disabled in ECO)
      if (ambientParticles && quality !== 'eco') {
        ctx.fillStyle = 'rgba(148, 163, 184, 0.25)';
        ctx.beginPath();
        for (const s of stars) {
          ctx.moveTo(s.x * w + s.r, s.y * h);
          ctx.arc(s.x * w, s.y * h, s.r, 0, Math.PI * 2);
        }
        ctx.fill();
      }

      const projected = projectNodes(nodes, w, h, yaw, pitch, zoom, panX, panY, viewMode);
      lastProjected = projected;
      const byId = new Map<string, ProjectedPoint>();
      for (const p of projected) byId.set(p.node.id, p);

      const q = highlightQuery.trim().toLowerCase();
      const activeSet = new Set<string>();
      if (selectedId) {
        activeSet.add(selectedId);
        for (const e of edges) {
          if (e.source === selectedId) activeSet.add(e.target);
          if (e.target === selectedId) activeSet.add(e.source);
        }
      }

      // 1. Draw glowing synaptic edges
      for (const e of edges) {
        const a = byId.get(e.source);
        const b = byId.get(e.target);
        if (!a || !b) continue;
        const isHighlighted =
          selectedId !== null && (e.source === selectedId || e.target === selectedId);
        if (focusMode && selectedId && !isHighlighted) continue;
        ctx.strokeStyle = isHighlighted ? '#38bdf8' : 'rgba(148, 163, 184, 0.28)';
        ctx.lineWidth = isHighlighted ? 1.8 : 0.9;
        ctx.beginPath();
        ctx.moveTo(a.sx, a.sy);
        ctx.lineTo(b.sx, b.sy);
        ctx.stroke();
      }

      // 2. Draw 3D depth-sorted nodes with distinct shapes & labels
      for (const p of projected) {
        const st = NEURAL_NODE_STYLES[p.node.kind] ?? NEURAL_NODE_STYLES.entity;
        const isSel = p.node.id === selectedId;
        const isHov = p.node.id === hoveredId;
        const matchesQ = q.length > 0 && p.node.label.toLowerCase().includes(q);
        const dimmed =
          (focusMode && selectedId !== null && !activeSet.has(p.node.id)) ||
          (q.length > 0 && !matchesQ && !isSel);
        const r = Math.max(3.5, st.radius * p.scale * (isSel ? 1.35 : isHov ? 1.18 : 1));

        ctx.globalAlpha = dimmed ? 0.2 : Math.min(1, 0.55 + (p.depth + 1.2) * 0.25);

        // Glow halo for selected, hovered, or search-matched nodes
        if (isSel || isHov || matchesQ) {
          ctx.fillStyle = st.color;
          ctx.globalAlpha = 0.24;
          ctx.beginPath();
          ctx.arc(p.sx, p.sy, r * 2.1, 0, Math.PI * 2);
          ctx.fill();
          ctx.globalAlpha = 1;
        }

        ctx.fillStyle = st.color;
        ctx.strokeStyle = isSel ? '#ffffff' : 'rgba(255,255,255,0.45)';
        ctx.lineWidth = isSel ? 2.2 : 1;

        ctx.beginPath();
        if (st.shape === 'diamond') {
          ctx.moveTo(p.sx, p.sy - r);
          ctx.lineTo(p.sx + r, p.sy);
          ctx.lineTo(p.sx, p.sy + r);
          ctx.lineTo(p.sx - r, p.sy);
          ctx.closePath();
          ctx.fill();
          ctx.stroke();
        } else if (st.shape === 'hex') {
          for (let k = 0; k < 6; k++) {
            const ang = (k / 6) * Math.PI * 2;
            const hx = p.sx + Math.cos(ang) * r;
            const hy = p.sy + Math.sin(ang) * r;
            if (k === 0) ctx.moveTo(hx, hy);
            else ctx.lineTo(hx, hy);
          }
          ctx.closePath();
          ctx.fill();
          ctx.stroke();
        } else if (st.shape === 'ring') {
          ctx.arc(p.sx, p.sy, r, 0, Math.PI * 2);
          ctx.fill();
          ctx.lineWidth = 2;
          ctx.stroke();
        } else {
          ctx.arc(p.sx, p.sy, r, 0, Math.PI * 2);
          ctx.fill();
          if (isSel) ctx.stroke();
        }

        // Crisp label for prominent, hovered, selected, or small-graph nodes
        if (isSel || isHov || matchesQ || projected.length <= 36 || p.node.kind === 'cluster') {
          ctx.globalAlpha = dimmed ? 0.25 : 0.92;
          ctx.fillStyle = '#e2e8f0';
          ctx.font = `${isSel ? '600 12px' : '500 11px'} system-ui, sans-serif`;
          ctx.fillText(p.node.label.slice(0, 32), p.sx + r + 5, p.sy + 4);
        }
      }
      ctx.globalAlpha = 1;
    };

    renderFrame(0);
    const unsub = sharedMotionScheduler.subscribe((_now, dtSec) => {
      renderFrame(dtSec);
    });
    return () => unsub();
  });
</script>

<canvas
  bind:this={canvasEl}
  data-testid="neural-graph-3d-canvas"
  onpointerdown={onPointerDown}
  onpointermove={onPointerMove}
  onpointerup={onPointerUp}
  onpointerleave={() => {
    dragging = false;
    hoveredId = null;
  }}
  onwheel={onWheel}
  class="w-full h-full block cursor-grab active:cursor-grabbing touch-none select-none"
></canvas>
