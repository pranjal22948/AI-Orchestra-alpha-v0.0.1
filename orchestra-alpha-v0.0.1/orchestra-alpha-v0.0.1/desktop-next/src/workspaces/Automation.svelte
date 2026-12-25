<script lang="ts">
  import {
    SvelteFlow,
    Background,
    Controls,
    MiniMap,
    type Node,
    type Edge
  } from '@xyflow/svelte';
  import '@xyflow/svelte/dist/style.css';
  import { Download, GitBranch, Play, Plus, Redo2, Search, Trash2, Undo2, Upload } from 'lucide-svelte';
  import OrchestraNode from '../lib/components/automation/OrchestraNode.svelte';
  import { executeWorkflow } from '../lib/services/backend';
  import { parseImportedWorkflow, validateConnection } from '../lib/utils/workflow';
  import type { OrchestraWorkflowV21, WorkflowNodeData } from '../lib/types/orchestra';

  const nodeTypes = { orchestra: OrchestraNode };

  const STORAGE_KEY = 'orchestra.workflow.v21';

  const DEFAULT_NODES: Node<WorkflowNodeData>[] = [
    {
      id: 'n1-trigger',
      type: 'orchestra',
      position: { x: 40, y: 140 },
      data: { label: 'Manual Trigger', category: 'trigger', nodeType: 'manual_trigger', description: 'trigger · text', status: 'idle' }
    },
    {
      id: 'n2-upper',
      type: 'orchestra',
      position: { x: 310, y: 140 },
      data: { label: 'Uppercase Transform', category: 'logic', nodeType: 'transform_upper', description: 'logic · text -> text', status: 'idle' }
    },
    {
      id: 'n3-count',
      type: 'orchestra',
      position: { x: 580, y: 140 },
      data: { label: 'Char Count', category: 'logic', nodeType: 'transform_count_chars', description: 'logic · text -> any', status: 'idle' }
    },
    {
      id: 'n4-output',
      type: 'orchestra',
      position: { x: 850, y: 140 },
      data: { label: 'Result Preview', category: 'output', nodeType: 'save_result', description: 'output · any', status: 'idle' }
    }
  ];

  const DEFAULT_EDGES: Edge[] = [
    { id: 'e0', source: 'n1-trigger', target: 'n2-upper', animated: false },
    { id: 'e1', source: 'n2-upper', target: 'n3-count', animated: false },
    { id: 'e2', source: 'n3-count', target: 'n4-output', animated: false }
  ];

  function loadPersistedWorkflow(): { nodes: Node<WorkflowNodeData>[]; edges: Edge[]; payload: string } {
    if (typeof localStorage !== 'undefined') {
      try {
        const raw = localStorage.getItem(STORAGE_KEY);
        if (raw) {
          const parsed = parseImportedWorkflow(raw);
          if (parsed.ok && parsed.workflow.nodes.length > 0) {
            const trig = parsed.workflow.nodes.find((n) => n.node_type === 'manual_trigger');
            return {
              nodes: parsed.workflow.nodes.map((n) => ({
                id: n.id,
                type: 'orchestra',
                position: { x: n.x, y: n.y },
                data: {
                  label: n.label,
                  category: (n.category as WorkflowNodeData['category']) || 'logic',
                  nodeType: n.node_type,
                  description: `${n.category} · ${n.input_port ?? 'none'} -> ${n.output_port ?? 'none'}`,
                  status: 'idle'
                }
              })),
              edges: parsed.workflow.edges.map((ed) => ({
                id: ed.id,
                source: ed.from_node,
                target: ed.to_node,
                animated: false
              })),
              payload: typeof trig?.config?.payload === 'string' ? trig.config.payload : 'AI Orchestra 2.1'
            };
          }
        }
      } catch {
        // fallback cleanly to default graph
      }
    }
    return { nodes: structuredClone(DEFAULT_NODES), edges: structuredClone(DEFAULT_EDGES), payload: 'AI Orchestra 2.1' };
  }

  const restored = loadPersistedWorkflow();
  let nodes = $state.raw<Node<WorkflowNodeData>[]>(restored.nodes);
  let edges = $state.raw<Edge[]>(restored.edges);
  let payload = $state(restored.payload);

  $effect(() => {
    void nodes;
    void edges;
    void payload;
    if (typeof localStorage !== 'undefined') {
      try {
        localStorage.setItem(STORAGE_KEY, JSON.stringify(buildSchema()));
      } catch {
        // ignore quota errors
      }
    }
  });
  let libQuery = $state('');
  let selectedId = $state<string | null>('n1-trigger');
  let selectedEdgeId = $state<string | null>(null);
  let runSummary = $state<string | null>(null);
  let notice = $state<string | null>(null);
  let running = $state(false);
  let fileInputEl = $state<HTMLInputElement | null>(null);

  type GraphSnapshot = { nodes: Node<WorkflowNodeData>[]; edges: Edge[] };
  let undoStack = $state.raw<GraphSnapshot[]>([]);
  let redoStack = $state.raw<GraphSnapshot[]>([]);

  function pushHistory() {
    const snap: GraphSnapshot = {
      nodes: structuredClone(nodes),
      edges: structuredClone(edges)
    };
    undoStack = [...undoStack.slice(-29), snap];
    redoStack = [];
  }

  function undo() {
    if (undoStack.length === 0) return;
    const prev = undoStack[undoStack.length - 1];
    redoStack = [...redoStack, { nodes: structuredClone(nodes), edges: structuredClone(edges) }];
    undoStack = undoStack.slice(0, -1);
    nodes = prev.nodes;
    edges = prev.edges;
    notice = 'Undid last edit';
  }

  function redo() {
    if (redoStack.length === 0) return;
    const next = redoStack[redoStack.length - 1];
    undoStack = [...undoStack, { nodes: structuredClone(nodes), edges: structuredClone(edges) }];
    redoStack = redoStack.slice(0, -1);
    nodes = next.nodes;
    edges = next.edges;
    notice = 'Redid edit';
  }

  function isValidConnection(connection: { source: string; target: string }): boolean {
    const res = validateConnection(nodes, edges, connection.source, connection.target);
    if (!res.ok) {
      notice = res.reason;
      return false;
    }
    notice = null;
    return true;
  }

  const catalog: Array<{
    label: string;
    category: WorkflowNodeData['category'];
    nodeType: string;
    description: string;
    enabled: boolean;
  }> = [
    { label: 'Uppercase Transform', category: 'logic', nodeType: 'transform_upper', description: 'text -> text', enabled: true },
    { label: 'Char Count', category: 'logic', nodeType: 'transform_count_chars', description: 'text -> number', enabled: true },
    { label: 'Result Preview', category: 'output', nodeType: 'save_result', description: 'output · preview', enabled: true },
    { label: 'Shield Approval Gate', category: 'security', nodeType: 'shield_gate', description: 'requires approval', enabled: false },
    { label: 'Local Ollama Node', category: 'intelligence', nodeType: 'ollama_chat', description: 'qwen2.5:0.5b', enabled: false },
    { label: 'VEX Retrieve', category: 'memory', nodeType: 'vex_retrieve', description: 'verified experience', enabled: false }
  ];

  const filteredCatalog = $derived(
    catalog.filter((c) => c.label.toLowerCase().includes(libQuery.trim().toLowerCase()))
  );

  const selectedNode = $derived(nodes.find((n) => n.id === selectedId) ?? null);

  function addNode(item: (typeof catalog)[number]) {
    if (!item.enabled) return;
    pushHistory();
    const id = `n-${Date.now().toString(36)}`;
    nodes = [
      ...nodes,
      {
        id,
        type: 'orchestra',
        position: { x: 140 + (nodes.length % 4) * 70, y: 270 + (nodes.length % 3) * 40 },
        data: {
          label: item.label,
          category: item.category,
          nodeType: item.nodeType,
          description: item.description,
          status: 'idle'
        }
      }
    ];
    selectedId = id;
    selectedEdgeId = null;
    notice = null;
  }

  function deleteSelected() {
    if (selectedEdgeId) {
      pushHistory();
      edges = edges.filter((e) => e.id !== selectedEdgeId);
      selectedEdgeId = null;
      notice = 'Deleted connection';
      return;
    }
    if (!selectedId) return;
    pushHistory();
    nodes = nodes.filter((n) => n.id !== selectedId);
    edges = edges.filter((e) => e.source !== selectedId && e.target !== selectedId);
    selectedId = null;
    notice = 'Deleted node';
  }

  function updateSelectedLabel(label: string) {
    if (!selectedId) return;
    nodes = nodes.map((n) =>
      n.id === selectedId ? { ...n, data: { ...n.data, label } } : n
    );
  }

  async function onImportFile(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    try {
      const text = await file.text();
      const parsed = parseImportedWorkflow(text);
      if (!parsed.ok) {
        notice = parsed.error;
        return;
      }
      pushHistory();
      nodes = parsed.workflow.nodes.map((n) => ({
        id: n.id,
        type: 'orchestra',
        position: { x: n.x, y: n.y },
        data: {
          label: n.label,
          category: (n.category as WorkflowNodeData['category']) || 'logic',
          nodeType: n.node_type,
          description: `${n.category} · ${n.input_port ?? 'none'} -> ${n.output_port ?? 'none'}`,
          status: 'idle'
        }
      }));
      edges = parsed.workflow.edges.map((ed) => ({
        id: ed.id,
        source: ed.from_node,
        target: ed.to_node,
        animated: false
      }));
      const trig = parsed.workflow.nodes.find((n) => n.node_type === 'manual_trigger');
      if (trig && typeof trig.config?.payload === 'string') {
        payload = trig.config.payload;
      }
      selectedId = nodes[0]?.id ?? null;
      selectedEdgeId = null;
      notice = `Imported "${parsed.workflow.name}" (permissions disabled)`;
    } finally {
      input.value = '';
    }
  }

  function buildSchema(): OrchestraWorkflowV21 {
    return {
      schema: 'orchestra-workflow/2.1',
      id: 'desktop-next-graph',
      name: 'Studio Workflow',
      permissions_granted: false,
      nodes: nodes.map((n) => ({
        id: n.id,
        label: n.data.label,
        node_type: n.data.nodeType,
        category: n.data.category,
        x: Math.round(n.position.x),
        y: Math.round(n.position.y),
        input_port: n.data.category === 'trigger' ? null : 'any',
        output_port: n.data.category === 'output' ? null : 'any',
        enabled: true,
        requires_approval: false,
        config: n.data.nodeType === 'manual_trigger' ? { payload } : {}
      })),
      edges: edges.map((e, i) => ({
        id: e.id || `e${i}`,
        from_node: e.source,
        to_node: e.target
      }))
    };
  }

  async function runGraph() {
    running = true;
    runSummary = null;
    // Animate edges only while real execution is in flight.
    edges = edges.map((e) => ({ ...e, animated: true }));
    try {
      const res = await executeWorkflow(buildSchema());
      const byNode = new Map(res.records.map((r) => [r.node_id, r]));
      nodes = nodes.map((n) => {
        const rec = byNode.get(n.id);
        return rec
          ? {
              ...n,
              data: {
                ...n.data,
                status: rec.state === 'completed' ? 'completed' : 'failed',
                outputPreview: rec.output_preview,
                elapsedUs: rec.elapsed_us
              }
            }
          : n;
      });
      runSummary = `${res.ok ? 'Completed' : 'Failed'} · ${res.records.length} nodes · ${res.ai_tokens_used} AI tokens`;
    } finally {
      edges = edges.map((e) => ({ ...e, animated: false }));
      running = false;
    }
  }

  function exportJson() {
    const blob = new Blob([JSON.stringify(buildSchema(), null, 2)], { type: 'application/json' });
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = 'orchestra-workflow-2.1.json';
    a.click();
    URL.revokeObjectURL(a.href);
  }
</script>

<div class="flex flex-1 min-h-0 overflow-hidden">
  <!-- Searchable Node Library Sidebar -->
  <aside class="w-[230px] shrink-0 border-r border-[var(--border)] bg-[var(--sidebar)] p-3 flex flex-col gap-2.5 overflow-y-auto">
    <div class="text-[12px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
      Node Library
    </div>
    <div class="flex items-center gap-2 h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--surface)]">
      <Search class="w-3.5 h-3.5 text-[var(--text-muted)]" />
      <input
        bind:value={libQuery}
        placeholder="Filter nodes..."
        class="flex-1 bg-transparent text-[12.5px] focus:outline-none"
      />
    </div>
    <div class="space-y-1.5">
      {#each filteredCatalog as item}
        <button
          type="button"
          disabled={!item.enabled}
          onclick={() => addNode(item)}
          class="w-full text-left px-2.5 py-2 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--elevated)] disabled:opacity-45 disabled:cursor-not-allowed transition-colors cursor-pointer"
        >
          <div class="flex items-center justify-between text-[12.5px] font-medium">
            <span>{item.label}</span>
            {#if item.enabled}
              <Plus class="w-3.5 h-3.5 text-[var(--accent)]" />
            {/if}
          </div>
          <div class="text-[11px] text-[var(--text-muted)] mono">
            {item.enabled ? item.description : 'unavailable in preview'}
          </div>
        </button>
      {/each}
    </div>
  </aside>

  <!-- Full-height Svelte Flow Canvas -->
  <div class="flex-1 min-w-0 flex flex-col overflow-hidden">
    <div class="h-11 shrink-0 flex items-center justify-between px-3 border-b border-[var(--border)] bg-[var(--surface)] gap-2 overflow-x-auto">
      <div class="flex items-center gap-2 shrink-0">
        <span class="text-[13px] font-semibold whitespace-nowrap">Studio Workflow</span>
        <input
          bind:value={payload}
          aria-label="Trigger payload"
          class="h-7 w-[124px] px-2 rounded-md border border-[var(--border)] bg-[var(--bg)] mono text-[12px] focus:outline-none"
        />
      </div>
      <div class="flex items-center gap-1.5 shrink-0">
        <button
          type="button"
          data-testid="workflow-undo"
          onclick={undo}
          disabled={undoStack.length === 0}
          class="h-8 w-8 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] disabled:opacity-40 flex items-center justify-center cursor-pointer"
          aria-label="Undo"
          title="Undo"
        >
          <Undo2 class="w-3.5 h-3.5" />
        </button>
        <button
          type="button"
          data-testid="workflow-redo"
          onclick={redo}
          disabled={redoStack.length === 0}
          class="h-8 w-8 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] disabled:opacity-40 flex items-center justify-center cursor-pointer"
          aria-label="Redo"
          title="Redo"
        >
          <Redo2 class="w-3.5 h-3.5" />
        </button>
        <input
          bind:this={fileInputEl}
          type="file"
          accept="application/json,.json"
          class="hidden"
          onchange={onImportFile}
        />
        <button
          type="button"
          data-testid="workflow-new"
          onclick={() => {
            pushHistory();
            nodes = [
              {
                id: 'n1-trigger',
                type: 'orchestra',
                position: { x: 60, y: 120 },
                data: { label: 'Manual Trigger', category: 'trigger', nodeType: 'manual_trigger', description: 'trigger · text', status: 'idle' }
              }
            ];
            edges = [];
            selectedId = 'n1-trigger';
            selectedEdgeId = null;
            notice = 'Started blank workflow';
          }}
          class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12px] flex items-center gap-1 cursor-pointer"
        >
          <Plus class="w-3.5 h-3.5" />
          New
        </button>
        <button
          type="button"
          data-testid="workflow-branching-template"
          onclick={() => {
            pushHistory();
            nodes = [
              { id: 'b-trig', type: 'orchestra', position: { x: 40, y: 160 }, data: { label: 'Manual Trigger', category: 'trigger', nodeType: 'manual_trigger', description: 'trigger · text', status: 'idle' } },
              { id: 'b-upper', type: 'orchestra', position: { x: 330, y: 70 }, data: { label: 'Branch A: Uppercase', category: 'logic', nodeType: 'transform_upper', description: 'logic · text -> text', status: 'idle' } },
              { id: 'b-count', type: 'orchestra', position: { x: 330, y: 250 }, data: { label: 'Branch B: Char Count', category: 'logic', nodeType: 'transform_count_chars', description: 'logic · text -> number', status: 'idle' } },
              { id: 'b-out-a', type: 'orchestra', position: { x: 630, y: 70 }, data: { label: 'Output A', category: 'output', nodeType: 'save_result', description: 'output · upper', status: 'idle' } },
              { id: 'b-out-b', type: 'orchestra', position: { x: 630, y: 250 }, data: { label: 'Output B', category: 'output', nodeType: 'save_result', description: 'output · count', status: 'idle' } }
            ];
            edges = [
              { id: 'be1', source: 'b-trig', target: 'b-upper', animated: false },
              { id: 'be2', source: 'b-trig', target: 'b-count', animated: false },
              { id: 'be3', source: 'b-upper', target: 'b-out-a', animated: false },
              { id: 'be4', source: 'b-count', target: 'b-out-b', animated: false }
            ];
            selectedId = 'b-trig';
            selectedEdgeId = null;
            runSummary = null;
            notice = 'Loaded 2-branch parallel DAG';
          }}
          class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12px] flex items-center gap-1 cursor-pointer whitespace-nowrap shrink-0 motion-control"
        >
          <GitBranch class="w-3.5 h-3.5 text-[var(--accent)]" />
          Branching
        </button>
        <button
          type="button"
          data-testid="workflow-import"
          onclick={() => fileInputEl?.click()}
          title="Import workflow JSON"
          aria-label="Import workflow JSON"
          class="h-8 w-8 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] flex items-center justify-center cursor-pointer shrink-0 motion-control"
        >
          <Upload class="w-3.5 h-3.5" />
        </button>
        <button
          type="button"
          data-testid="workflow-export"
          onclick={exportJson}
          title="Export workflow JSON"
          aria-label="Export workflow JSON"
          class="h-8 w-8 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] flex items-center justify-center cursor-pointer shrink-0 motion-control"
        >
          <Download class="w-3.5 h-3.5" />
        </button>
        <button
          type="button"
          data-testid="workflow-delete"
          onclick={deleteSelected}
          disabled={!selectedId && !selectedEdgeId}
          title={selectedEdgeId ? 'Delete selected edge' : 'Delete selected node'}
          aria-label={selectedEdgeId ? 'Delete selected edge' : 'Delete selected node'}
          class="h-8 w-8 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] disabled:opacity-40 flex items-center justify-center cursor-pointer shrink-0 motion-control"
        >
          <Trash2 class="w-3.5 h-3.5" />
        </button>
        <button
          type="button"
          data-testid="workflow-run"
          onclick={runGraph}
          disabled={running}
          class="h-8 px-3.5 rounded-lg bg-[var(--accent)] text-[#0b0c0f] font-medium text-[12.5px] flex items-center gap-1.5 cursor-pointer whitespace-nowrap shrink-0 motion-control"
        >
          <Play class="w-3.5 h-3.5" />
          Run Graph
        </button>
      </div>
    </div>

    <div class="relative flex-1 min-h-0">
      {#if notice || runSummary}
        <div
          class="absolute top-3 left-1/2 -translate-x-1/2 z-10 px-3 py-1 rounded-full border border-[var(--border)] bg-[var(--elevated)]/95 mono text-[11.5px] shadow-md whitespace-nowrap motion-overlay {notice
            ? 'text-[var(--warning)]'
            : 'text-[var(--success)]'}"
        >
          {notice ?? runSummary}
        </div>
      {/if}
      <SvelteFlow
        bind:nodes
        bind:edges
        {nodeTypes}
        {isValidConnection}
        fitView
        fitViewOptions={{ padding: 0.18, maxZoom: 1.05 }}
        colorMode="dark"
        onnodeclick={(ev) => {
          selectedId = ev.node.id;
          selectedEdgeId = null;
        }}
        onedgeclick={(ev) => {
          selectedEdgeId = ev.edge.id;
          selectedId = null;
        }}
      >
        <Background gap={22} size={1.2} />
        <Controls />
        <MiniMap bgColor="#101116" nodeColor="#a78bfa" maskColor="rgba(11, 12, 15, 0.72)" />
      </SvelteFlow>
    </div>
  </div>

  <!-- Structured Node Inspector -->
  {#if selectedNode}
    <aside class="w-[260px] shrink-0 border-l border-[var(--border)] bg-[var(--sidebar)] p-3.5 space-y-3 overflow-y-auto">
      <div class="text-[12px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
        Node Inspector
      </div>
      <div class="space-y-1">
        <div class="text-[11px] text-[var(--text-muted)]">ID</div>
        <div class="mono text-[12px]">{selectedNode.id}</div>
      </div>
      <div class="space-y-1">
        <div class="text-[11px] text-[var(--text-muted)]">Label</div>
        <input
          value={selectedNode.data.label}
          oninput={(e) => updateSelectedLabel((e.currentTarget as HTMLInputElement).value)}
          class="w-full h-8 px-2 rounded-md border border-[var(--border)] bg-[var(--surface)] text-[13px] font-medium focus:outline-none focus:border-[var(--accent)]"
        />
      </div>
      <div class="space-y-1">
        <div class="text-[11px] text-[var(--text-muted)]">Category / Type</div>
        <div class="mono text-[12px]">{selectedNode.data.category} · {selectedNode.data.nodeType}</div>
      </div>
      <div class="space-y-1">
        <div class="text-[11px] text-[var(--text-muted)]">Status</div>
        <div class="mono text-[12px] text-[var(--success)]">{selectedNode.data.status}</div>
      </div>
      {#if selectedNode.data.outputPreview}
        <div class="space-y-1">
          <div class="text-[11px] text-[var(--text-muted)]">Output Preview</div>
          <pre class="p-2 rounded-lg bg-[var(--code-bg)] border border-[var(--border)] mono text-[11.5px] overflow-x-auto">{selectedNode.data.outputPreview}</pre>
        </div>
      {/if}
    </aside>
  {/if}
</div>
