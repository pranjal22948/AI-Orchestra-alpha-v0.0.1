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
  import { Download, Play, Plus, Search, Trash2 } from 'lucide-svelte';
  import OrchestraNode from '../lib/components/automation/OrchestraNode.svelte';
  import { executeWorkflow } from '../lib/services/backend';
  import type { OrchestraWorkflowV21, WorkflowNodeData } from '../lib/types/orchestra';

  const nodeTypes = { orchestra: OrchestraNode };

  let nodes = $state.raw<Node<WorkflowNodeData>[]>([
    {
      id: 'n1-trigger',
      type: 'orchestra',
      position: { x: 40, y: 140 },
      data: {
        label: 'Manual Trigger',
        category: 'trigger',
        nodeType: 'manual_trigger',
        description: 'trigger · text',
        status: 'idle'
      }
    },
    {
      id: 'n2-upper',
      type: 'orchestra',
      position: { x: 310, y: 140 },
      data: {
        label: 'Uppercase Transform',
        category: 'logic',
        nodeType: 'transform_upper',
        description: 'logic · text -> text',
        status: 'idle'
      }
    },
    {
      id: 'n3-count',
      type: 'orchestra',
      position: { x: 580, y: 140 },
      data: {
        label: 'Char Count',
        category: 'logic',
        nodeType: 'transform_count_chars',
        description: 'logic · text -> any',
        status: 'idle'
      }
    },
    {
      id: 'n4-output',
      type: 'orchestra',
      position: { x: 850, y: 140 },
      data: {
        label: 'Result Preview',
        category: 'output',
        nodeType: 'save_result',
        description: 'output · any',
        status: 'idle'
      }
    }
  ]);

  let edges = $state.raw<Edge[]>([
    { id: 'e0', source: 'n1-trigger', target: 'n2-upper', animated: false },
    { id: 'e1', source: 'n2-upper', target: 'n3-count', animated: false },
    { id: 'e2', source: 'n3-count', target: 'n4-output', animated: false }
  ]);

  let payload = $state('AI Orchestra 2.1');
  let libQuery = $state('');
  let selectedId = $state<string | null>('n1-trigger');
  let runSummary = $state<string | null>(null);
  let running = $state(false);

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
  }

  function deleteSelected() {
    if (!selectedId) return;
    nodes = nodes.filter((n) => n.id !== selectedId);
    edges = edges.filter((e) => e.source !== selectedId && e.target !== selectedId);
    selectedId = null;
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
    <div class="h-11 shrink-0 flex items-center justify-between px-4 border-b border-[var(--border)] bg-[var(--surface)] gap-2">
      <div class="flex items-center gap-2 min-w-0">
        <span class="text-[13px] font-semibold">Studio Workflow</span>
        <input
          bind:value={payload}
          aria-label="Trigger payload"
          class="h-7 w-[190px] px-2.5 rounded-md border border-[var(--border)] bg-[var(--bg)] mono text-[12px] focus:outline-none"
        />
      </div>
      <div class="flex items-center gap-2">
        {#if runSummary}
          <span class="mono text-[11.5px] text-[var(--success)]">{runSummary}</span>
        {/if}
        <button
          type="button"
          onclick={exportJson}
          class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12px] flex items-center gap-1 cursor-pointer"
        >
          <Download class="w-3.5 h-3.5" />
          Export
        </button>
        <button
          type="button"
          onclick={deleteSelected}
          disabled={!selectedId}
          class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] disabled:opacity-40 text-[12px] flex items-center gap-1 cursor-pointer"
        >
          <Trash2 class="w-3.5 h-3.5" />
          Delete
        </button>
        <button
          type="button"
          onclick={runGraph}
          disabled={running}
          class="h-8 px-3.5 rounded-lg bg-[var(--accent)] text-[#0b0c0f] font-medium text-[12.5px] flex items-center gap-1.5 cursor-pointer"
        >
          <Play class="w-3.5 h-3.5" />
          Run Graph
        </button>
      </div>
    </div>

    <div class="flex-1 min-h-0">
      <SvelteFlow
        bind:nodes
        bind:edges
        {nodeTypes}
        fitView
        colorMode="dark"
        onnodeclick={(ev) => (selectedId = ev.node.id)}
      >
        <Background gap={22} size={1.2} />
        <Controls />
        <MiniMap />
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
        <div class="text-[13.5px] font-medium">{selectedNode.data.label}</div>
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
