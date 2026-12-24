<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import Graph from 'graphology';
  import Sigma from 'sigma';
  import { Maximize2, Search } from 'lucide-svelte';

  let container = $state<HTMLDivElement | null>(null);
  let sigma: Sigma | null = null;
  let search = $state('');
  let categoryFilter = $state('all');
  let selected = $state<{ id: string; label: string; category: string; detail: string } | null>(null);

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
      g.addEdge(s, t, { label: lbl, size: 1.5, color: '#3b4052' });
    }
    return g;
  }

  onMount(() => {
    if (!container) return;
    const graph = buildGraph();
    sigma = new Sigma(graph, container, {
      renderLabels: true,
      labelColor: { color: '#f1f2f5' },
      labelSize: 12,
      defaultEdgeColor: '#3b4052'
    });
    sigma.on('clickNode', ({ node }) => {
      const attrs = graph.getNodeAttributes(node);
      selected = {
        id: node,
        label: String(attrs.label),
        category: String(attrs.category),
        detail: String(attrs.detail)
      };
    });
    sigma.setSetting('nodeReducer', (node, data) => {
      const q = search.trim().toLowerCase();
      const catOk = categoryFilter === 'all' || data.category === categoryFilter;
      const qOk = !q || String(data.label).toLowerCase().includes(q);
      if (!catOk || !qOk) {
        return { ...data, color: '#242731', label: '' };
      }
      return data;
    });
  });

  $effect(() => {
    void search;
    void categoryFilter;
    sigma?.refresh();
  });

  onDestroy(() => {
    sigma?.kill();
    sigma = null;
  });
</script>

<div class="flex flex-1 min-h-0 overflow-hidden">
  <div class="flex-1 min-w-0 flex flex-col overflow-hidden">
    <div class="h-11 shrink-0 flex items-center justify-between px-4 border-b border-[var(--border)] bg-[var(--surface)] gap-3">
      <div class="flex items-center gap-2">
        <span class="text-[13px] font-semibold">Atlas Architecture Graph</span>
        <span class="text-[11px] px-2 py-0.5 rounded bg-[var(--elevated)] border border-[var(--border)] text-[var(--text-muted)]">
          Sigma.js + Graphology · Actual modules
        </span>
      </div>
      <div class="flex items-center gap-2">
        <div class="flex items-center gap-1.5 h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)]">
          <Search class="w-3.5 h-3.5 text-[var(--text-muted)]" />
          <input
            bind:value={search}
            placeholder="Search nodes..."
            class="w-[150px] bg-transparent text-[12px] focus:outline-none"
          />
        </div>
        <select
          bind:value={categoryFilter}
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
        </select>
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

    <div bind:this={container} class="flex-1 min-h-0 bg-[var(--bg)]"></div>
  </div>

  <aside class="w-[270px] shrink-0 border-l border-[var(--border)] bg-[var(--sidebar)] p-4 overflow-y-auto">
    <div class="text-[12px] font-semibold uppercase tracking-wider text-[var(--text-muted)] mb-3">
      Node Inspector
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
      </div>
    {:else}
      <p class="text-[12.5px] text-[var(--text-secondary)]">
        Click any node on the Sigma.js graph to inspect its verified role and dependencies.
      </p>
    {/if}
  </aside>
</div>
