<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import Graph from 'graphology';
  import { Download, Maximize2, RefreshCw, Search } from 'lucide-svelte';
  import {
    getAuditLog,
    getChronicle,
    getMemoryFabricSummary,
    getVexExperiences,
    listModels,
    searchVexExperiences,
    type ChronicleSnapshot,
    type MemoryTierStatus,
    type VexExperience
  } from '../lib/services/backend';
  import { appStore } from '../lib/stores/app.svelte';

  let mode = $state<'graph' | 'chronicle'>('graph');
  let vexList = $state<VexExperience[]>([]);
  let vexQuery = $state('');
  let vexSearching = $state(false);
  let vexError = $state<string | null>(null);
  let memoryTiers = $state<MemoryTierStatus[]>([]);
  let chronicle = $state<ChronicleSnapshot>({ available: false, decisions: '', completed: '' });
  let chronicleSearch = $state('');

  async function runVexSearch() {
    vexSearching = true;
    vexError = null;
    try {
      vexList = await searchVexExperiences(vexQuery);
    } catch (e) {
      vexList = [];
      vexError = e instanceof Error ? e.message : String(e);
    } finally {
      vexSearching = false;
    }
  }

  let canvasEl = $state<HTMLCanvasElement | null>(null);
  let graph: Graph | null = null;
  let search = $state('');
  let categoryFilter = $state('all');
  let relationFilter = $state('all');
  let zoom = $state(1);
  let panX = $state(0);
  let panY = $state(0);
  let liveObservedCount = $state(0);
  let hoveredId = $state<string | null>(null);
  let selected = $state<{
    id: string;
    label: string;
    category: string;
    detail: string;
    incoming: Array<{ from: string; rel: string }>;
    outgoing: Array<{ to: string; rel: string }>;
  } | null>(null);

  let dragMode: 'none' | 'node' | 'pan' = 'none';
  let draggedNode: string | null = null;
  let lastPtrX = 0;
  let lastPtrY = 0;
  let pointerMoved = false;
  let width = 800;
  let height = 560;
  let resizeObs: ResizeObserver | null = null;

  const realNodes = [
    { id: 'governor', label: 'Intelligence Governor', category: 'core', x: 0, y: 0, color: '#a78bfa', detail: 'Hardware-aware task routing & deterministic admission' },
    { id: 'shield', label: 'Shield Policy Engine', category: 'security', x: -2.1, y: 0.9, color: '#fbbf24', detail: 'Default-deny authorization & SHA-256 audit chain' },
    { id: 'ollama', label: 'Ollama Adapter (qwen2.5:0.5b)', category: 'backend', x: 2.2, y: 0.8, color: '#34d399', detail: 'Loopback-only local inference (456 MB loaded)' },
    { id: 'vex', label: 'VEX Experience Store', category: 'memory', x: -1.9, y: -1.1, color: '#60a5fa', detail: 'SQLite verified experience provenance' },
    { id: 'aie', label: 'AIE Memory Planner', category: 'compute', x: 1.9, y: -1.1, color: '#f472b6', detail: 'Discrete vs unified memory placement (simulated)' },
    { id: 'studio', label: 'Workflow Studio (v2.1)', category: 'automation', x: 0, y: -1.85, color: '#c4b5fd', detail: 'Zero-LLM branching DAG executor' },
    { id: 'app', label: 'Desktop Next (Tauri + Svelte)', category: 'ui', x: 0, y: 1.85, color: '#e7e9ee', detail: 'Typed IPC shell with DOMPurify & CSP' }
  ];

  const realEdges = [
    ['app', 'governor', 'invokes'],
    ['governor', 'shield', 'authorizes'],
    ['governor', 'ollama', 'routes_local'],
    ['governor', 'vex', 'queries_verified'],
    ['governor', 'aie', 'plans_memory'],
    ['app', 'studio', 'executes_dag'],
    ['studio', 'shield', 'checks_policy']
  ] as const;

  const relationTypes = ['all', ...Array.from(new Set(realEdges.map(([, , r]) => r)))];

  function buildGraph() {
    const g = new Graph();
    for (const n of realNodes) {
      g.addNode(n.id, {
        label: n.label,
        x: n.x,
        y: n.y,
        size: n.id === 'governor' ? 20 : 14,
        color: n.color,
        category: n.category,
        detail: n.detail
      });
    }
    for (const [s, t, lbl] of realEdges) {
      g.addEdge(s, t, { label: lbl, rel: lbl, size: 1.75, color: '#454b5e' });
    }
    return g;
  }

  function graphToScreen(gx: number, gy: number): [number, number] {
    const scale = Math.min(width, height) * 0.165 * zoom;
    return [width / 2 + panX + gx * scale, height / 2 + panY - gy * scale];
  }

  function screenToGraph(sx: number, sy: number): [number, number] {
    const scale = Math.min(width, height) * 0.165 * zoom;
    return [(sx - width / 2 - panX) / scale, -(sy - height / 2 - panY) / scale];
  }

  function isNodeActive(id: string): boolean {
    if (!graph) return false;
    const data = graph.getNodeAttributes(id);
    const q = search.trim().toLowerCase();
    const catOk = categoryFilter === 'all' || data.category === categoryFilter;
    const qOk = !q || String(data.label).toLowerCase().includes(q);
    const neighborOk = !selected || id === selected.id || graph.areNeighbors(id, selected.id);
    return catOk && qOk && neighborOk;
  }

  function draw() {
    if (!canvasEl || !graph) return;
    const ctx = canvasEl.getContext('2d');
    if (!ctx) return;

    const dpr = window.devicePixelRatio || 1;
    if (canvasEl.width !== Math.round(width * dpr) || canvasEl.height !== Math.round(height * dpr)) {
      canvasEl.width = Math.round(width * dpr);
      canvasEl.height = Math.round(height * dpr);
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    // Subtle graphite background + dotted grid
    ctx.fillStyle = getComputedStyle(document.documentElement).getPropertyValue('--bg').trim() || '#0b0c0f';
    ctx.fillRect(0, 0, width, height);
    ctx.fillStyle = 'rgba(148, 163, 184, 0.12)';
    const step = 28;
    for (let x = (panX % step + step) % step; x < width; x += step) {
      for (let y = (panY % step + step) % step; y < height; y += step) {
        ctx.fillRect(x, y, 1.5, 1.5);
      }
    }

    // Draw edges with arrowheads & relationship labels
    graph.forEachEdge((_edge, eAttrs, src, tgt) => {
      const rel = String(eAttrs.rel ?? eAttrs.label);
      if (relationFilter !== 'all' && rel !== relationFilter) return;

      const sAttr = graph!.getNodeAttributes(src);
      const tAttr = graph!.getNodeAttributes(tgt);
      const [sx, sy] = graphToScreen(Number(sAttr.x), Number(sAttr.y));
      const [tx, ty] = graphToScreen(Number(tAttr.x), Number(tAttr.y));
      const active =
        (!selected || src === selected.id || tgt === selected.id) &&
        (isNodeActive(src) || isNodeActive(tgt));

      const angle = Math.atan2(ty - sy, tx - sx);
      const tr = Number(tAttr.size) * Math.min(1.25, Math.max(0.85, zoom)) + 4;
      const ax = tx - Math.cos(angle) * tr;
      const ay = ty - Math.sin(angle) * tr;

      ctx.beginPath();
      ctx.moveTo(sx, sy);
      ctx.lineTo(ax, ay);
      ctx.strokeStyle = selected && (src === selected.id || tgt === selected.id)
        ? '#a78bfa'
        : active
          ? '#4b5267'
          : '#1e222d';
      ctx.lineWidth = selected && (src === selected.id || tgt === selected.id) ? 2.4 : 1.6;
      ctx.stroke();

      // Arrowhead
      const head = 7;
      ctx.beginPath();
      ctx.moveTo(ax, ay);
      ctx.lineTo(ax - head * Math.cos(angle - 0.42), ay - head * Math.sin(angle - 0.42));
      ctx.lineTo(ax - head * Math.cos(angle + 0.42), ay - head * Math.sin(angle + 0.42));
      ctx.closePath();
      ctx.fillStyle = ctx.strokeStyle;
      ctx.fill();

      // Edge label
      if (active) {
        const mx = (sx + tx) / 2;
        const my = (sy + ty) / 2;
        ctx.font = '10.5px "JetBrains Mono", monospace';
        ctx.fillStyle = selected && (src === selected.id || tgt === selected.id) ? '#c4b5fd' : '#6f7789';
        ctx.textAlign = 'center';
        ctx.fillText(rel, mx, my - 5);
      }
    });

    // Draw nodes
    const textColor = getComputedStyle(document.documentElement).getPropertyValue('--text').trim() || '#f1f2f5';
    graph.forEachNode((id, attrs) => {
      const [sx, sy] = graphToScreen(Number(attrs.x), Number(attrs.y));
      const r = Number(attrs.size) * Math.min(1.25, Math.max(0.85, zoom));
      const active = isNodeActive(id);
      const isSel = selected?.id === id;
      const isHov = hoveredId === id;

      // Soft outer halo on selected/hovered node
      if (isSel || isHov) {
        ctx.beginPath();
        ctx.arc(sx, sy, r + 7, 0, Math.PI * 2);
        ctx.fillStyle = isSel ? 'rgba(167, 139, 250, 0.28)' : 'rgba(167, 139, 250, 0.14)';
        ctx.fill();
      }

      // Node circle
      ctx.beginPath();
      ctx.arc(sx, sy, r, 0, Math.PI * 2);
      ctx.fillStyle = active ? String(attrs.color) : '#252936';
      ctx.fill();
      ctx.lineWidth = isSel ? 2.5 : 1.5;
      ctx.strokeStyle = isSel ? '#f1f2f5' : '#0b0c0f';
      ctx.stroke();

      // Crisp pill label below node
      if (active) {
        ctx.font = isSel ? '600 12.5px Inter, system-ui, sans-serif' : '500 12px Inter, system-ui, sans-serif';
        ctx.textAlign = 'center';
        const lbl = String(attrs.label);
        const tw = ctx.measureText(lbl).width;
        ctx.fillStyle = 'rgba(11, 12, 15, 0.78)';
        ctx.beginPath();
        ctx.roundRect(sx - tw / 2 - 6, sy + r + 5, tw + 12, 20, 5);
        ctx.fill();
        ctx.fillStyle = textColor;
        ctx.fillText(lbl, sx, sy + r + 19);
      }
    });
  }

  function findNodeAt(sx: number, sy: number): string | null {
    if (!graph) return null;
    let found: string | null = null;
    graph.forEachNode((id, attrs) => {
      const [nx, ny] = graphToScreen(Number(attrs.x), Number(attrs.y));
      const r = Number(attrs.size) * Math.min(1.25, Math.max(0.85, zoom)) + 6;
      if (Math.hypot(sx - nx, sy - ny) <= r) found = id;
    });
    return found;
  }

  function selectNode(nodeId: string) {
    if (!graph) return;
    const attrs = graph.getNodeAttributes(nodeId);
    const incoming: Array<{ from: string; rel: string }> = [];
    const outgoing: Array<{ to: string; rel: string }> = [];
    graph.forEachInEdge(nodeId, (_edge, eAttrs, source) => {
      incoming.push({ from: String(graph!.getNodeAttribute(source, 'label')), rel: String(eAttrs.rel ?? eAttrs.label) });
    });
    graph.forEachOutEdge(nodeId, (_edge, eAttrs, _s, target) => {
      outgoing.push({ to: String(graph!.getNodeAttribute(target, 'label')), rel: String(eAttrs.rel ?? eAttrs.label) });
    });
    selected = {
      id: nodeId,
      label: String(attrs.label),
      category: String(attrs.category),
      detail: String(attrs.detail),
      incoming,
      outgoing
    };
  }

  function onPointerDown(e: PointerEvent) {
    if (!canvasEl) return;
    const rect = canvasEl.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;
    lastPtrX = x;
    lastPtrY = y;
    pointerMoved = false;
    const hit = findNodeAt(x, y);
    if (hit) {
      dragMode = 'node';
      draggedNode = hit;
    } else {
      dragMode = 'pan';
      draggedNode = null;
    }
    canvasEl.setPointerCapture(e.pointerId);
  }

  function onPointerMove(e: PointerEvent) {
    if (!canvasEl || !graph) return;
    const rect = canvasEl.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;
    const dx = x - lastPtrX;
    const dy = y - lastPtrY;
    if (Math.hypot(dx, dy) > 2) pointerMoved = true;

    if (dragMode === 'node' && draggedNode) {
      const [gx, gy] = screenToGraph(x, y);
      graph.setNodeAttribute(draggedNode, 'x', gx);
      graph.setNodeAttribute(draggedNode, 'y', gy);
      draw();
    } else if (dragMode === 'pan') {
      panX += dx;
      panY += dy;
      draw();
    } else {
      const hit = findNodeAt(x, y);
      if (hit !== hoveredId) {
        hoveredId = hit;
        draw();
      }
    }
    lastPtrX = x;
    lastPtrY = y;
  }

  function onPointerUp(e: PointerEvent) {
    if (!pointerMoved) {
      if (draggedNode) selectNode(draggedNode);
      else selected = null;
      draw();
    }
    dragMode = 'none';
    draggedNode = null;
    canvasEl?.releasePointerCapture(e.pointerId);
  }

  function onWheel(e: WheelEvent) {
    e.preventDefault();
    const factor = e.deltaY < 0 ? 1.12 : 0.89;
    zoom = Math.min(2.6, Math.max(0.45, zoom * factor));
    draw();
  }

  function runBoundedLayout() {
    if (!graph) return;
    const ids = graph.nodes();
    const k = 1.65;
    const steps = 60;
    for (let s = 0; s < steps; s++) {
      const disp = new Map<string, { dx: number; dy: number }>();
      for (const id of ids) disp.set(id, { dx: 0, dy: 0 });
      for (let i = 0; i < ids.length; i++) {
        for (let j = i + 1; j < ids.length; j++) {
          const a = ids[i];
          const b = ids[j];
          const dx = Number(graph.getNodeAttribute(a, 'x')) - Number(graph.getNodeAttribute(b, 'x'));
          const dy = Number(graph.getNodeAttribute(a, 'y')) - Number(graph.getNodeAttribute(b, 'y'));
          const dist = Math.max(0.05, Math.hypot(dx, dy));
          const f = (k * k) / dist;
          disp.get(a)!.dx += (dx / dist) * f;
          disp.get(a)!.dy += (dy / dist) * f;
          disp.get(b)!.dx -= (dx / dist) * f;
          disp.get(b)!.dy -= (dy / dist) * f;
        }
      }
      graph.forEachEdge((_e, _a, src, tgt) => {
        const dx = Number(graph!.getNodeAttribute(src, 'x')) - Number(graph!.getNodeAttribute(tgt, 'x'));
        const dy = Number(graph!.getNodeAttribute(src, 'y')) - Number(graph!.getNodeAttribute(tgt, 'y'));
        const dist = Math.max(0.05, Math.hypot(dx, dy));
        const f = (dist * dist) / k;
        disp.get(src)!.dx -= (dx / dist) * f;
        disp.get(src)!.dy -= (dy / dist) * f;
        disp.get(tgt)!.dx += (dx / dist) * f;
        disp.get(tgt)!.dy += (dy / dist) * f;
      });
      const temp = 0.25 * (1 - s / steps);
      for (const id of ids) {
        const d = disp.get(id)!;
        const len = Math.max(0.01, Math.hypot(d.dx, d.dy));
        graph.setNodeAttribute(id, 'x', Number(graph.getNodeAttribute(id, 'x')) + (d.dx / len) * Math.min(len, temp));
        graph.setNodeAttribute(id, 'y', Number(graph.getNodeAttribute(id, 'y')) + (d.dy / len) * Math.min(len, temp));
      }
    }
    fitView();
  }

  function fitView() {
    zoom = 1;
    panX = 0;
    panY = 0;
    draw();
  }

  function exportGraph() {
    if (!graph) return;
    const blob = new Blob([JSON.stringify(graph.export(), null, 2)], { type: 'application/json' });
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = 'orchestra-atlas-graph.json';
    a.click();
    URL.revokeObjectURL(a.href);
  }

  onMount(() => {
    graph = buildGraph();
    if (!canvasEl) return;
    const parent = canvasEl.parentElement;
    if (parent) {
      width = parent.clientWidth || 800;
      height = parent.clientHeight || 560;
      resizeObs = new ResizeObserver((entries) => {
        for (const entry of entries) {
          width = Math.max(320, entry.contentRect.width);
          height = Math.max(240, entry.contentRect.height);
          draw();
        }
      });
      resizeObs.observe(parent);
    }
    draw();

    // Merge real observed runtime records (installed Ollama models, Shield audit, VEX, Memory Fabric & Chronicle)
    Promise.all([
      listModels().catch(() => []),
      getAuditLog().catch(() => []),
      getVexExperiences().catch(() => []),
      getChronicle().catch(() => ({ available: false, decisions: '', completed: '' })),
      getMemoryFabricSummary().catch(() => [])
    ]).then(([models, audits, vexRows, chron, tiers]) => {
      vexList = vexRows;
      chronicle = chron;
      memoryTiers = tiers;
      if (!graph) return;
      if (vexRows.length > 0 && graph.hasNode('vex')) {
        graph.setNodeAttribute(
          'vex',
          'detail',
          `SQLite FTS5 verified experience store (${vexRows.length} observed records)`
        );
      }
      let added = 0;
      models.slice(0, 4).forEach((m, idx) => {
        const nid = `model-${idx}`;
        if (!graph!.hasNode(nid)) {
          graph!.addNode(nid, {
            label: `${m.name} (${(m.sizeBytes / 1e6).toFixed(0)} MB)`,
            x: 3.4,
            y: 1.4 - idx * 0.8,
            size: 11,
            color: '#34d399',
            category: 'backend',
            detail: `Observed installed model via loopback Ollama API (${m.sizeBytes} bytes)`
          });
          graph!.addEdge('ollama', nid, { label: 'hosts_model', rel: 'hosts_model', size: 1.5, color: '#34d399' });
          added++;
        }
      });
      if (audits.length > 0 && !graph.hasNode('audit-chain')) {
        graph.addNode('audit-chain', {
          label: `Audit Chain (${audits.length} events)`,
          x: -3.4,
          y: 1.2,
          size: 11,
          color: '#fbbf24',
          category: 'security',
          detail: `Observed shield-audit.jsonl · latest: ${audits[0].action} (${audits[0].effect})`
        });
        graph.addEdge('shield', 'audit-chain', { label: 'recorded_audit', rel: 'recorded_audit', size: 1.5, color: '#fbbf24' });
        added++;
      }
      appStore.conversations.slice(0, 3).forEach((conv, idx) => {
        const cid = `conv-${idx}`;
        if (!graph!.hasNode(cid)) {
          graph!.addNode(cid, {
            label: `${conv.title} (${conv.messages.length} msg)`,
            x: -2.0 + idx * 2.0,
            y: 2.35,
            size: 10,
            color: '#c4b5fd',
            category: 'ui',
            detail: `User-session conversation (${conv.messages.length} messages, updated ${conv.updatedAt.slice(0, 19)})`
          });
          graph!.addEdge('app', cid, { label: 'conversation', rel: 'conversation', size: 1.4, color: '#a78bfa' });
          added++;
        }
      });
      liveObservedCount = added;
      if (added > 0) draw();
    });
  });

  $effect(() => {
    void search;
    void categoryFilter;
    void relationFilter;
    void selected;
    draw();
  });

  onDestroy(() => {
    resizeObs?.disconnect();
    resizeObs = null;
    graph = null;
  });
</script>

<div class="flex flex-1 min-h-0 overflow-hidden">
  <div class="flex-1 min-w-0 flex flex-col overflow-hidden">
    <div class="min-h-12 shrink-0 flex items-center justify-between px-4 py-2 border-b border-[var(--border)] bg-[var(--surface)] gap-2 flex-wrap">
      <div class="flex items-center gap-2">
        <span class="text-[14px] font-semibold">Atlas & Chronicle</span>
        <div class="flex rounded-lg border border-[var(--border)] bg-[var(--bg)] p-0.5 text-[11.5px]">
          <button
            type="button"
            onclick={() => (mode = 'graph')}
            class="px-2.5 h-6 rounded-md cursor-pointer {mode === 'graph' ? 'bg-[var(--accent-soft)] text-[var(--accent)]' : 'text-[var(--text-secondary)]'}"
          >
            Graph
          </button>
          <button
            type="button"
            data-testid="atlas-chronicle-tab"
            onclick={() => (mode = 'chronicle')}
            class="px-2.5 h-6 rounded-md cursor-pointer {mode === 'chronicle' ? 'bg-[var(--accent-soft)] text-[var(--accent)]' : 'text-[var(--text-secondary)]'}"
          >
            VEX & Chronicle
          </button>
        </div>
        <span class="text-[11px] px-2 py-0.5 rounded bg-[var(--elevated)] border border-[var(--border)] text-[var(--text-muted)]">
          Graphology · Canvas2D{liveObservedCount > 0 ? ` · +${liveObservedCount} live` : ' (verified)'}
        </span>
      </div>
      <div class="flex items-center gap-1.5">
        <div class="flex items-center gap-1.5 h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)]">
          <Search class="w-3.5 h-3.5 text-[var(--text-muted)]" />
          <input
            bind:value={search}
            data-testid="atlas-search"
            placeholder="Search nodes..."
            class="w-[140px] bg-transparent text-[12.5px] focus:outline-none"
          />
        </div>
        <select
          bind:value={categoryFilter}
          data-testid="atlas-category"
          class="h-8 px-2 rounded-lg border border-[var(--border)] text-[12.5px]"
          aria-label="Category filter"
        >
          <option value="all">All categories</option>
          <option value="core">core</option>
          <option value="security">security</option>
          <option value="backend">backend</option>
          <option value="memory">memory</option>
          <option value="compute">compute</option>
          <option value="automation">automation</option>
          <option value="ui">ui</option>
        </select>
        <select
          bind:value={relationFilter}
          data-testid="atlas-relation"
          class="h-8 px-2 rounded-lg border border-[var(--border)] text-[12.5px]"
          aria-label="Relationship filter"
        >
          {#each relationTypes as rt}
            <option value={rt}>{rt === 'all' ? 'All edges' : rt}</option>
          {/each}
        </select>
        <button
          type="button"
          data-testid="atlas-relayout"
          onclick={runBoundedLayout}
          class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12.5px] flex items-center gap-1 cursor-pointer"
        >
          <RefreshCw class="w-3.5 h-3.5" />
          Layout
        </button>
        <button
          type="button"
          data-testid="atlas-export"
          onclick={exportGraph}
          class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12.5px] flex items-center gap-1 cursor-pointer"
        >
          <Download class="w-3.5 h-3.5" />
          Export
        </button>
        <button
          type="button"
          onclick={fitView}
          class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12.5px] flex items-center gap-1 cursor-pointer"
        >
          <Maximize2 class="w-3.5 h-3.5" />
          Fit
        </button>
      </div>
    </div>

    {#if mode === 'graph'}
      <div class="flex-1 min-h-0 relative overflow-hidden">
        <canvas
          bind:this={canvasEl}
          data-testid="atlas-canvas"
          onpointerdown={onPointerDown}
          onpointermove={onPointerMove}
          onpointerup={onPointerUp}
          onwheel={onWheel}
          class="w-full h-full block cursor-grab active:cursor-grabbing"
        ></canvas>
      </div>
    {:else}
      <div class="flex-1 min-h-0 overflow-y-auto p-6 space-y-5 bg-[var(--bg)]">
        <div class="flex items-center justify-between gap-3">
          <div>
            <h2 class="text-[17px] font-semibold">VEX Verified Experiences & Project Chronicle</h2>
            <p class="text-[12.5px] text-[var(--text-secondary)]">
              Read-only provenance view from local SQLite VEX and scoped <span class="mono">engineering/continuum/</span> records.
            </p>
          </div>
          <input
            bind:value={chronicleSearch}
            placeholder="Filter chronicle lines..."
            class="h-8 w-[200px] px-2.5 rounded-lg border border-[var(--border)] bg-[var(--surface)] text-[12px] focus:outline-none"
          />
        </div>

        <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-3">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <div>
              <div class="text-[13px] font-semibold">Memory Fabric Tiers (L1–L4 Honest Boundaries)</div>
              <div class="text-[11.5px] text-[var(--text-muted)]">L1/L2 remain owned by the inference runtime; L3 reflects real local data root bytes.</div>
            </div>
          </div>
          <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-2.5 text-[12px]">
            {#each memoryTiers as t}
              <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)] space-y-1">
                <div class="flex items-center justify-between">
                  <span class="mono font-semibold text-[var(--accent)]">{t.tier} · {t.label}</span>
                  <span class="mono text-[10.5px] px-1.5 py-0.5 rounded bg-[var(--elevated)] text-[var(--text-secondary)]">{t.status}</span>
                </div>
                <div class="text-[11px] text-[var(--text-muted)]">{t.owner}</div>
                <div class="text-[11.5px] text-[var(--text-secondary)] leading-snug">{t.detail}</div>
              </div>
            {/each}
          </div>
        </div>

        <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-2.5">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <div class="text-[13px] font-semibold">VEX SQLite FTS5 Experiences ({vexList.length})</div>
            <div class="flex items-center gap-1.5">
              <input
                bind:value={vexQuery}
                data-testid="vex-fts5-search"
                onkeydown={(e) => {
                  if (e.key === 'Enter') void runVexSearch();
                }}
                placeholder="SQLite FTS5 search (e.g. arithmetic)..."
                class="h-8 w-[220px] px-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[12px] focus:outline-none"
              />
              <button
                type="button"
                data-testid="vex-fts5-run"
                onclick={runVexSearch}
                disabled={vexSearching}
                class="h-8 px-3 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12px] cursor-pointer"
              >
                {vexSearching ? 'Searching...' : 'Search FTS5'}
              </button>
            </div>
          </div>
          {#if vexError}
            <div class="text-[12px] text-[var(--error)] mono" data-testid="vex-error">
              VEX search failed: {vexError}
            </div>
          {/if}
          {#if vexList.length === 0}
            <div class="text-[12.5px] text-[var(--text-secondary)]">
              {vexQuery.trim()
                ? `No VEX FTS5 matches for "${vexQuery.trim()}". Clear query to list all records.`
                : 'No SQLite vex.db entries found in this data root yet. Verified execution records appear here automatically.'}
            </div>
          {:else}
            <div class="space-y-1.5 text-[12px]">
              {#each vexList as v}
                <div class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] flex items-center justify-between gap-2">
                  <div class="min-w-0">
                    <div class="text-[var(--text)] truncate">#{v.id} · {v.task}</div>
                    <div class="mono text-[10.5px] text-[var(--text-muted)]">verifier: {v.verifier || 'none'} · {v.createdAt}</div>
                  </div>
                  <span class="mono text-[11px] text-[var(--accent)] shrink-0">{v.model} · {v.outcome}</span>
                </div>
              {/each}
            </div>
          {/if}
        </div>

        <div class="grid grid-cols-1 lg:grid-cols-2 gap-4">
          <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-2">
            <div class="text-[13px] font-semibold">Architecture Decisions (Chronicle)</div>
            {#if chronicle.available && chronicle.decisions}
              <pre class="mono text-[11.5px] text-[var(--text-secondary)] whitespace-pre-wrap leading-relaxed">{chronicle.decisions
                .split('\n')
                .filter((l) => !chronicleSearch.trim() || l.toLowerCase().includes(chronicleSearch.trim().toLowerCase()))
                .join('\n')}</pre>
            {:else}
              <div class="text-[12.5px] text-[var(--text-muted)]">Attach ORCHESTRA_WORKSPACE_ROOT to view Chronicle decisions.</div>
            {/if}
          </div>
          <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-2">
            <div class="text-[13px] font-semibold">Verified Checkpoints (Chronicle)</div>
            {#if chronicle.available && chronicle.completed}
              <pre class="mono text-[11.5px] text-[var(--text-secondary)] whitespace-pre-wrap leading-relaxed">{chronicle.completed
                .split('\n')
                .filter((l) => !chronicleSearch.trim() || l.toLowerCase().includes(chronicleSearch.trim().toLowerCase()))
                .join('\n')}</pre>
            {:else}
              <div class="text-[12.5px] text-[var(--text-muted)]">Attach ORCHESTRA_WORKSPACE_ROOT to view verified checkpoints.</div>
            {/if}
          </div>
        </div>
      </div>
    {/if}
  </div>

  <aside class="w-[290px] shrink-0 border-l border-[var(--border)] bg-[var(--sidebar)] p-4 overflow-y-auto">
    <div class="text-[12px] font-semibold uppercase tracking-wider text-[var(--text-muted)] mb-3">
      Node & Relationship Inspector
    </div>
    {#if selected}
      <div class="space-y-3.5">
        <div>
          <div class="text-[11.5px] text-[var(--text-muted)]">Label</div>
          <div class="text-[15px] font-medium">{selected.label}</div>
        </div>
        <div>
          <div class="text-[11.5px] text-[var(--text-muted)]">Category</div>
          <div class="mono text-[12.5px] text-[var(--accent)]">{selected.category}</div>
        </div>
        <div>
          <div class="text-[11.5px] text-[var(--text-muted)]">Provenance</div>
          <div class="text-[13px] text-[var(--text-secondary)] leading-relaxed">{selected.detail}</div>
        </div>
        {#if selected.incoming.length > 0}
          <div>
            <div class="text-[11.5px] text-[var(--text-muted)] mb-1">Incoming ({selected.incoming.length})</div>
            <div class="space-y-1">
              {#each selected.incoming as inc}
                <div class="text-[12px] px-2.5 py-1.5 rounded bg-[var(--surface)] border border-[var(--border)]">
                  <span class="text-[var(--text)]">{inc.from}</span>
                  <span class="mono text-[var(--text-muted)]"> · {inc.rel}</span>
                </div>
              {/each}
            </div>
          </div>
        {/if}
        {#if selected.outgoing.length > 0}
          <div>
            <div class="text-[11.5px] text-[var(--text-muted)] mb-1">Outgoing ({selected.outgoing.length})</div>
            <div class="space-y-1">
              {#each selected.outgoing as out}
                <div class="text-[12px] px-2.5 py-1.5 rounded bg-[var(--surface)] border border-[var(--border)]">
                  <span class="mono text-[var(--accent)]">{out.rel}</span>
                  <span class="text-[var(--text)]"> → {out.to}</span>
                </div>
              {/each}
            </div>
          </div>
        {/if}
      </div>
    {:else}
      <p class="text-[13px] text-[var(--text-secondary)] leading-relaxed">
        Click any node to highlight neighbors and inspect its verified role and relationships. Drag nodes to rearrange or scroll to zoom.
      </p>
    {/if}
  </aside>
</div>
