<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import Graph from 'graphology';
  import Sigma from 'sigma';
  import { Download, Maximize2, RefreshCw, Search } from 'lucide-svelte';

  let container = $state<HTMLDivElement | null>(null);
  let sigma: Sigma | null = null;
  let graph: Graph | null = null;
  let search = $state('');
  let categoryFilter = $state('all');
  let relationFilter = $state('all');
  let selected = $state<{
    id: string;
    label: string;
    category: string;
    detail: string;
    incoming: Array<{ from: string; rel: string }>;
    outgoing: Array<{ to: string; rel: string }>;
  } | null>(null);
  let draggedNode: string | null = null;
  let isDragging = false;

  const realNodes = [
    { id: 'governor', label: 'Intelligence Governor', category: 'core', x: 0, y: 0, color: '#a78bfa', detail: 'Hardware-aware task routing & deterministic admission' },
    { id: 'shield', label: 'Shield Policy Engine', category: 'security', x: -1.8, y: 1.0, color: '#fbbf24', detail: 'Default-deny authorization & SHA-256 audit chain' },
    { id: 'ollama', label: 'Ollama Adapter (qwen2.5:0.5b)', category: 'backend', x: 1.9, y: 0.9, color: '#34d399', detail: 'Loopback-only local inference (456 MB loaded)' },
    { id: 'vex', label: 'VEX Experience Store', category: 'memory', x: -1.6, y: -1.2, color: '#60a5fa', detail: 'SQLite verified experience provenance' },
    { id: 'aie', label: 'AIE Memory Planner', category: 'compute', x: 1.7, y: -1.2, color: '#f472b6', detail: 'Discrete vs unified memory placement (simulated)' },
    { id: 'studio', label: 'Workflow Studio (v2.1)', category: 'automation', x: 0, y: -2.0, color: '#a78bfa', detail: 'Zero-LLM branching DAG executor' },
    { id: 'app', label: 'Desktop Next (Tauri + Svelte)', category: 'ui', x: 0, y: 2.0, color: '#e7e9ee', detail: 'Typed IPC shell with DOMPurify & CSP' }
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
        size: n.id === 'governor' ? 16 : 11,
        color: n.color,
        category: n.category,
        detail: n.detail
      });
    }
    for (const [s, t, lbl] of realEdges) {
      g.addEdge(s, t, { label: lbl, rel: lbl, size: 1.5, color: '#3b4052' });
    }
    return g;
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

  function runBoundedLayout() {
    if (!graph) return;
    const ids = graph.nodes();
    const k = 1.6;
    const steps = 60;
    for (let s = 0; s < steps; s++) {
      const disp = new Map<string, { dx: number; dy: number }>();
      for (const id of ids) disp.set(id, { dx: 0, dy: 0 });
      for (let i = 0; i < ids.length; i++) {
        for (let j = i + 1; j < ids.length; j++) {
          const a = ids[i];
          const b = ids[j];
          const ax = Number(graph.getNodeAttribute(a, 'x'));
          const ay = Number(graph.getNodeAttribute(a, 'y'));
          const bx = Number(graph.getNodeAttribute(b, 'x'));
          const by = Number(graph.getNodeAttribute(b, 'y'));
          const dx = ax - bx;
          const dy = ay - by;
          const dist = Math.max(0.05, Math.hypot(dx, dy));
          const f = (k * k) / dist;
          const fx = (dx / dist) * f;
          const fy = (dy / dist) * f;
          disp.get(a)!.dx += fx;
          disp.get(a)!.dy += fy;
          disp.get(b)!.dx -= fx;
          disp.get(b)!.dy -= fy;
        }
      }
      graph.forEachEdge((_e, _a, src, tgt) => {
        const sx = Number(graph!.getNodeAttribute(src, 'x'));
        const sy = Number(graph!.getNodeAttribute(src, 'y'));
        const tx = Number(graph!.getNodeAttribute(tgt, 'x'));
        const ty = Number(graph!.getNodeAttribute(tgt, 'y'));
        const dx = sx - tx;
        const dy = sy - ty;
        const dist = Math.max(0.05, Math.hypot(dx, dy));
        const f = (dist * dist) / k;
        const fx = (dx / dist) * f;
        const fy = (dy / dist) * f;
        disp.get(src)!.dx -= fx;
        disp.get(src)!.dy -= fy;
        disp.get(tgt)!.dx += fx;
        disp.get(tgt)!.dy += fy;
      });
      const temp = 0.25 * (1 - s / steps);
      for (const id of ids) {
        const d = disp.get(id)!;
        const len = Math.max(0.01, Math.hypot(d.dx, d.dy));
        const nx = Number(graph.getNodeAttribute(id, 'x')) + (d.dx / len) * Math.min(len, temp);
        const ny = Number(graph.getNodeAttribute(id, 'y')) + (d.dy / len) * Math.min(len, temp);
        graph.setNodeAttribute(id, 'x', nx);
        graph.setNodeAttribute(id, 'y', ny);
      }
    }
    sigma?.refresh();
    sigma?.getCamera().animatedReset({ duration: 250 });
  }

  function exportGraph() {
    if (!graph) return;
    const data = graph.export();
    const blob = new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' });
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = 'orchestra-atlas-graph.json';
    a.click();
    URL.revokeObjectURL(a.href);
  }

  onMount(() => {
    if (!container) return;
    graph = buildGraph();
    sigma = new Sigma(graph, container, {
      renderLabels: true,
      labelColor: { color: '#f1f2f5' },
      labelSize: 12,
      defaultEdgeColor: '#3b4052'
    });

    sigma.on('downNode', (e) => {
      isDragging = true;
      draggedNode = e.node;
      graph?.setNodeAttribute(e.node, 'highlighted', true);
    });
    sigma.getMouseCaptor().on('mousemovebody', (e) => {
      if (!isDragging || !draggedNode || !sigma || !graph) return;
      const pos = sigma.viewportToGraph(e);
      graph.setNodeAttribute(draggedNode, 'x', pos.x);
      graph.setNodeAttribute(draggedNode, 'y', pos.y);
      e.preventSigmaDefault();
      e.original.preventDefault();
      e.original.stopPropagation();
    });
    const endDrag = () => {
      if (draggedNode && graph) {
        graph.removeNodeAttribute(draggedNode, 'highlighted');
      }
      isDragging = false;
      draggedNode = null;
    };
    sigma.getMouseCaptor().on('mouseup', endDrag);
    sigma.getMouseCaptor().on('mousedown', () => {
      if (sigma && !sigma.getCustomBBox()) sigma.setCustomBBox(sigma.getBBox());
    });

    sigma.on('clickNode', ({ node }) => selectNode(node));
    sigma.on('clickStage', () => {
      selected = null;
    });

    sigma.setSetting('nodeReducer', (node, data) => {
      const q = search.trim().toLowerCase();
      const catOk = categoryFilter === 'all' || data.category === categoryFilter;
      const qOk = !q || String(data.label).toLowerCase().includes(q);
      const neighborOk =
        !selected ||
        node === selected.id ||
        Boolean(graph?.areNeighbors(node, selected.id));
      if (!catOk || !qOk || !neighborOk) {
        return { ...data, color: '#242731', label: '' };
      }
      return data;
    });
    sigma.setSetting('edgeReducer', (edge, data) => {
      const relOk = relationFilter === 'all' || data.rel === relationFilter;
      if (!relOk) return { ...data, hidden: true };
      if (selected && graph) {
        const [s, t] = graph.extremities(edge);
        if (s !== selected.id && t !== selected.id) {
          return { ...data, color: '#1b1e26' };
        }
        return { ...data, color: '#a78bfa', size: 2.2 };
      }
      return data;
    });
  });

  $effect(() => {
    void search;
    void categoryFilter;
    void relationFilter;
    void selected;
    sigma?.refresh();
  });

  onDestroy(() => {
    sigma?.kill();
    sigma = null;
    graph = null;
  });
</script>

<div class="flex flex-1 min-h-0 overflow-hidden">
  <div class="flex-1 min-w-0 flex flex-col overflow-hidden">
    <div class="h-11 shrink-0 flex items-center justify-between px-4 border-b border-[var(--border)] bg-[var(--surface)] gap-2 flex-wrap">
      <div class="flex items-center gap-2">
        <span class="text-[13px] font-semibold">Atlas Architecture Graph</span>
        <span class="text-[11px] px-2 py-0.5 rounded bg-[var(--elevated)] border border-[var(--border)] text-[var(--text-muted)]">
          Sigma.js · Actual modules
        </span>
      </div>
      <div class="flex items-center gap-1.5">
        <div class="flex items-center gap-1.5 h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)]">
          <Search class="w-3.5 h-3.5 text-[var(--text-muted)]" />
          <input
            bind:value={search}
            data-testid="atlas-search"
            placeholder="Search nodes..."
            class="w-[130px] bg-transparent text-[12px] focus:outline-none"
          />
        </div>
        <select
          bind:value={categoryFilter}
          data-testid="atlas-category"
          class="h-8 px-2 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[12px] text-[var(--text-secondary)]"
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
          class="h-8 px-2 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[12px] text-[var(--text-secondary)]"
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
          class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12px] flex items-center gap-1 cursor-pointer"
          title="Run bounded force layout (60 steps)"
        >
          <RefreshCw class="w-3.5 h-3.5" />
          Layout
        </button>
        <button
          type="button"
          data-testid="atlas-export"
          onclick={exportGraph}
          class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12px] flex items-center gap-1 cursor-pointer"
        >
          <Download class="w-3.5 h-3.5" />
          Export
        </button>
        <button
          type="button"
          onclick={() => sigma?.getCamera().animatedReset({ duration: 250 })}
          class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12px] flex items-center gap-1 cursor-pointer"
        >
          <Maximize2 class="w-3.5 h-3.5" />
          Fit
        </button>
      </div>
    </div>

    <div bind:this={container} class="flex-1 min-h-0 bg-[var(--bg)]" data-testid="atlas-canvas"></div>
  </div>

  <aside class="w-[280px] shrink-0 border-l border-[var(--border)] bg-[var(--sidebar)] p-4 overflow-y-auto">
    <div class="text-[12px] font-semibold uppercase tracking-wider text-[var(--text-muted)] mb-3">
      Node & Relationship Inspector
    </div>
    {#if selected}
      <div class="space-y-3">
        <div>
          <div class="text-[11px] text-[var(--text-muted)]">Label</div>
          <div class="text-[14px] font-medium">{selected.label}</div>
        </div>
        <div>
          <div class="text-[11px] text-[var(--text-muted)]">Category</div>
          <div class="mono text-[12px] text-[var(--accent)]">{selected.category}</div>
        </div>
        <div>
          <div class="text-[11px] text-[var(--text-muted)]">Provenance</div>
          <div class="text-[12.5px] text-[var(--text-secondary)] leading-relaxed">{selected.detail}</div>
        </div>
        {#if selected.incoming.length > 0}
          <div>
            <div class="text-[11px] text-[var(--text-muted)] mb-1">Incoming ({selected.incoming.length})</div>
            <div class="space-y-1">
              {#each selected.incoming as inc}
                <div class="text-[11.5px] px-2 py-1 rounded bg-[var(--surface)] border border-[var(--border)]">
                  <span class="text-[var(--text)]">{inc.from}</span>
                  <span class="mono text-[var(--text-muted)]"> · {inc.rel}</span>
                </div>
              {/each}
            </div>
          </div>
        {/if}
        {#if selected.outgoing.length > 0}
          <div>
            <div class="text-[11px] text-[var(--text-muted)] mb-1">Outgoing ({selected.outgoing.length})</div>
            <div class="space-y-1">
              {#each selected.outgoing as out}
                <div class="text-[11.5px] px-2 py-1 rounded bg-[var(--surface)] border border-[var(--border)]">
                  <span class="mono text-[var(--accent)]">{out.rel}</span>
                  <span class="text-[var(--text)]"> → {out.to}</span>
                </div>
              {/each}
            </div>
          </div>
        {/if}
      </div>
    {:else}
      <p class="text-[12.5px] text-[var(--text-secondary)] leading-relaxed">
        Click any node to highlight neighbors and inspect its verified role and relationships. Drag nodes to rearrange the graph.
      </p>
    {/if}
  </aside>
</div>
