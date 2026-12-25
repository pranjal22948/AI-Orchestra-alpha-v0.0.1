<script lang="ts">
  import {
    SvelteFlow,
    Background,
    Controls,
    MiniMap,
    type Connection,
    type Edge,
    type Node,
    type Viewport
  } from '@xyflow/svelte';
  import '@xyflow/svelte/dist/style.css';
  import { Download, GitBranch, Play, Plus, Redo2, Search, Trash2, Undo2, Upload } from 'lucide-svelte';
  import OrchestraNode from '../lib/components/automation/OrchestraNode.svelte';
  import { executeWorkflow } from '../lib/services/backend';
  import {
    containsSecretMarker,
    defaultPortsForNodeType,
    MAX_UI_NODES,
    parseImportedWorkflow,
    pushCoalescedHistory,
    TYPED_PORTS,
    validateConnection,
    WORKFLOW_NODE_CATALOG,
    type CatalogNodeItem,
    type CoalescedHistoryEntry,
    type NodeExecStatus,
    type PortType,
    type WorkflowPort
  } from '../lib/utils/workflow';
  import type { OrchestraWorkflowV21, WorkflowNodeData } from '../lib/types/orchestra';

  const nodeTypes = { orchestra: OrchestraNode };
  const STORAGE_KEY = 'orchestra.workflow.v21';

  function mapExecToUiStatus(exec: NodeExecStatus): WorkflowNodeData['status'] {
    if (exec === 'completed') return 'completed';
    if (exec === 'failed' || exec === 'cancelled') return 'failed';
    if (exec === 'running' || exec === 'waiting_for_approval') return 'running';
    return 'idle';
  }

  function makeNodeData(opts: {
    label: string;
    category: WorkflowNodeData['category'];
    nodeType: string;
    description: string;
    inputPort: WorkflowPort | null;
    outputPort: WorkflowPort | null;
    enabled?: boolean;
    requiresApproval?: boolean;
    config?: Record<string, string>;
    execState?: NodeExecStatus;
  }): WorkflowNodeData {
    const execState = opts.execState ?? 'idle';
    return {
      label: opts.label,
      category: opts.category,
      nodeType: opts.nodeType,
      description: opts.description,
      status: mapExecToUiStatus(execState),
      execState,
      inputPort: opts.inputPort,
      outputPort: opts.outputPort,
      enabled: opts.enabled ?? true,
      requiresApproval: opts.requiresApproval ?? false,
      nodeConfig: opts.config ?? {}
    };
  }

  const DEFAULT_NODES: Node<WorkflowNodeData>[] = [
    {
      id: 'n1-trigger',
      type: 'orchestra',
      position: { x: 40, y: 140 },
      data: makeNodeData({
        label: 'Manual Trigger',
        category: 'trigger',
        nodeType: 'manual_trigger',
        description: 'trigger · emits text',
        inputPort: null,
        outputPort: 'text',
        config: { payload: 'AI Orchestra 2.1' }
      })
    },
    {
      id: 'n2-upper',
      type: 'orchestra',
      position: { x: 320, y: 140 },
      data: makeNodeData({
        label: 'Uppercase Transform',
        category: 'logic',
        nodeType: 'transform_upper',
        description: 'text → text',
        inputPort: 'text',
        outputPort: 'text'
      })
    },
    {
      id: 'n3-count',
      type: 'orchestra',
      position: { x: 600, y: 140 },
      data: makeNodeData({
        label: 'Char Count',
        category: 'logic',
        nodeType: 'transform_count_chars',
        description: 'text → number',
        inputPort: 'text',
        outputPort: 'number'
      })
    },
    {
      id: 'n4-output',
      type: 'orchestra',
      position: { x: 880, y: 140 },
      data: makeNodeData({
        label: 'Result Preview',
        category: 'output',
        nodeType: 'save_result',
        description: 'number → output',
        inputPort: 'number',
        outputPort: null
      })
    }
  ];

  const DEFAULT_EDGES: Edge[] = [
    { id: 'e0', source: 'n1-trigger', target: 'n2-upper', animated: false },
    { id: 'e1', source: 'n2-upper', target: 'n3-count', animated: false },
    { id: 'e2', source: 'n3-count', target: 'n4-output', animated: false }
  ];

  function workflowToFlowNodes(wf: OrchestraWorkflowV21): Node<WorkflowNodeData>[] {
    return wf.nodes.map((n) => {
      const defaults = defaultPortsForNodeType(n.node_type);
      const inPort = (n.input_port !== undefined ? n.input_port : defaults.inputPort) as WorkflowPort | null;
      const outPort = (n.output_port !== undefined ? n.output_port : defaults.outputPort) as WorkflowPort | null;
      const cfg: Record<string, string> = {};
      if (n.config && typeof n.config === 'object') {
        for (const [k, v] of Object.entries(n.config)) {
          if (typeof v === 'string' || typeof v === 'number' || typeof v === 'boolean') {
            cfg[k] = String(v);
          }
        }
      }
      return {
        id: n.id,
        type: 'orchestra',
        position: { x: n.x, y: n.y },
        data: makeNodeData({
          label: n.label,
          category: (n.category as WorkflowNodeData['category']) || 'logic',
          nodeType: n.node_type,
          description: `${n.category} · ${inPort ?? 'none'} → ${outPort ?? 'none'}`,
          inputPort: inPort,
          outputPort: outPort,
          enabled: n.enabled,
          requiresApproval: n.requires_approval,
          config: cfg
        })
      };
    });
  }

  function loadPersistedWorkflow(): { nodes: Node<WorkflowNodeData>[]; edges: Edge[]; payload: string } {
    if (typeof localStorage !== 'undefined') {
      try {
        const raw = localStorage.getItem(STORAGE_KEY);
        if (raw) {
          const parsed = parseImportedWorkflow(raw);
          if (parsed.ok && parsed.workflow.nodes.length > 0) {
            const trig = parsed.workflow.nodes.find((n) => n.node_type === 'manual_trigger');
            return {
              nodes: workflowToFlowNodes(parsed.workflow),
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
    return {
      nodes: structuredClone(DEFAULT_NODES),
      edges: structuredClone(DEFAULT_EDGES),
      payload: 'AI Orchestra 2.1'
    };
  }

  const restored = loadPersistedWorkflow();
  let nodes = $state.raw<Node<WorkflowNodeData>[]>(restored.nodes);
  let edges = $state.raw<Edge[]>(restored.edges);
  let viewport = $state<Viewport>({ x: 0, y: 0, zoom: 1 });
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
  let selectedId = $state<string | null>(restored.nodes[0]?.id ?? 'n1-trigger');
  let selectedEdgeId = $state<string | null>(null);
  let runSummary = $state<string | null>(null);
  let notice = $state<string | null>(null);
  let running = $state(false);
  let fileInputEl = $state<HTMLInputElement | null>(null);
  let flowContainerEl = $state<HTMLDivElement | null>(null);
  let dragOverCanvas = $state(false);

  type GraphSnapshot = { nodes: Node<WorkflowNodeData>[]; edges: Edge[]; payload: string };
  let undoStack = $state.raw<CoalescedHistoryEntry<GraphSnapshot>[]>([]);
  let redoStack = $state.raw<CoalescedHistoryEntry<GraphSnapshot>[]>([]);

  function captureSnapshot(): GraphSnapshot {
    return {
      nodes: structuredClone(nodes),
      edges: structuredClone(edges),
      payload
    };
  }

  function pushHistory(coalesceKey?: string) {
    undoStack = pushCoalescedHistory(undoStack, captureSnapshot(), { coalesceKey });
    redoStack = [];
  }

  function undo() {
    if (undoStack.length === 0) return;
    const prev = undoStack[undoStack.length - 1];
    redoStack = [...redoStack.slice(-39), { snapshot: captureSnapshot(), timestampMs: Date.now() }];
    undoStack = undoStack.slice(0, -1);
    nodes = prev.snapshot.nodes;
    edges = prev.snapshot.edges;
    payload = prev.snapshot.payload;
    notice = 'Undid last edit';
  }

  function redo() {
    if (redoStack.length === 0) return;
    const next = redoStack[redoStack.length - 1];
    undoStack = [...undoStack.slice(-39), { snapshot: captureSnapshot(), timestampMs: Date.now() }];
    redoStack = redoStack.slice(0, -1);
    nodes = next.snapshot.nodes;
    edges = next.snapshot.edges;
    payload = next.snapshot.payload;
    notice = 'Redid edit';
  }

  function toNodeRefs(list: readonly Node<WorkflowNodeData>[]) {
    return list.map((n) => {
      const defaults = defaultPortsForNodeType(n.data.nodeType);
      return {
        id: n.id,
        inputPort: (n.data.inputPort !== undefined ? n.data.inputPort : defaults.inputPort) as WorkflowPort | null,
        outputPort: (n.data.outputPort !== undefined ? n.data.outputPort : defaults.outputPort) as WorkflowPort | null
      };
    });
  }

  function isValidConnection(connection: { source: string; target: string }): boolean {
    const res = validateConnection(toNodeRefs(nodes), edges, connection.source, connection.target);
    if (!res.ok) {
      notice = res.reason;
      return false;
    }
    notice = null;
    return true;
  }

  function onBeforeConnect(connection: Connection): Edge | false {
    if (!isValidConnection({ source: connection.source, target: connection.target })) {
      return false;
    }
    pushHistory(`connect:${connection.source}->${connection.target}`);
    return {
      id: `e-${connection.source}-${connection.target}-${Date.now().toString(36)}`,
      source: connection.source,
      target: connection.target,
      sourceHandle: connection.sourceHandle ?? undefined,
      targetHandle: connection.targetHandle ?? undefined,
      animated: false
    };
  }

  const filteredCatalog = $derived(
    WORKFLOW_NODE_CATALOG.filter((c) =>
      c.label.toLowerCase().includes(libQuery.trim().toLowerCase()) ||
      c.description.toLowerCase().includes(libQuery.trim().toLowerCase())
    )
  );

  const selectedNode = $derived(nodes.find((n) => n.id === selectedId) ?? null);

  function addCatalogNodeAt(item: CatalogNodeItem, pos?: { x: number; y: number }) {
    if (!item.enabled) return;
    if (nodes.length >= MAX_UI_NODES) {
      notice = `Node limit reached (${MAX_UI_NODES}).`;
      return;
    }
    pushHistory();
    const id = `n-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 5)}`;
    const position = pos ?? {
      x: 140 + (nodes.length % 4) * 70,
      y: 260 + (nodes.length % 3) * 45
    };
    nodes = [
      ...nodes,
      {
        id,
        type: 'orchestra',
        position,
        data: makeNodeData({
          label: item.label,
          category: item.category,
          nodeType: item.nodeType,
          description: item.description,
          inputPort: item.inputPort,
          outputPort: item.outputPort,
          requiresApproval: item.requiresApproval,
          config: item.defaultConfig ? { ...item.defaultConfig } : {}
        })
      }
    ];
    selectedId = id;
    selectedEdgeId = null;
    notice = `Added ${item.label} (${item.inputPort ?? 'none'} → ${item.outputPort ?? 'none'})`;
  }

  function onLibraryDragStart(e: DragEvent, item: CatalogNodeItem) {
    if (!item.enabled || !e.dataTransfer) return;
    e.dataTransfer.setData('application/orchestra-node', JSON.stringify(item));
    e.dataTransfer.effectAllowed = 'copy';
  }

  function onCanvasDragOver(e: DragEvent) {
    if (e.dataTransfer?.types.includes('application/orchestra-node')) {
      e.preventDefault();
      e.dataTransfer.dropEffect = 'copy';
      dragOverCanvas = true;
    }
  }

  function onCanvasDrop(e: DragEvent) {
    dragOverCanvas = false;
    const raw = e.dataTransfer?.getData('application/orchestra-node');
    if (!raw) return;
    e.preventDefault();
    try {
      const item = JSON.parse(raw) as CatalogNodeItem;
      const rect = flowContainerEl?.getBoundingClientRect();
      const pos = rect
        ? {
            x: Math.round((e.clientX - rect.left - viewport.x) / (viewport.zoom || 1) - 110),
            y: Math.round((e.clientY - rect.top - viewport.y) / (viewport.zoom || 1) - 36)
          }
        : undefined;
      addCatalogNodeAt(item, pos);
    } catch {
      notice = 'Failed to drop node onto canvas.';
    }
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

  function updateSelectedData(patch: Partial<WorkflowNodeData>, coalesceKey?: string) {
    if (!selectedId) return;
    pushHistory(coalesceKey);
    nodes = nodes.map((n) =>
      n.id === selectedId ? { ...n, data: { ...n.data, ...patch } } : n
    );
  }

  function updateSelectedConfig(key: string, value: string) {
    if (!selectedId) return;
    if (containsSecretMarker(value)) {
      notice = 'Rejected: secret or credential patterns are forbidden in workflow configs.';
      return;
    }
    notice = null;
    pushHistory(`cfg:${selectedId}:${key}`);
    nodes = nodes.map((n) => {
      if (n.id !== selectedId) return n;
      const curCfg = (n.data.nodeConfig as Record<string, string> | undefined) ?? {};
      return {
        ...n,
        data: {
          ...n.data,
          nodeConfig: { ...curCfg, [key]: value }
        }
      };
    });
    if (selectedNode?.data.nodeType === 'manual_trigger' && key === 'payload') {
      payload = value;
    }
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
      nodes = workflowToFlowNodes(parsed.workflow);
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
      runSummary = null;
      // Security invariant: never auto-execute imported workflows.
      notice = `Imported "${parsed.workflow.name}" (permissions disabled · idle)`;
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
      nodes: nodes.map((n) => {
        const defaults = defaultPortsForNodeType(n.data.nodeType);
        const inputPort =
          n.data.inputPort !== undefined ? (n.data.inputPort as string | null) : defaults.inputPort;
        const outputPort =
          n.data.outputPort !== undefined ? (n.data.outputPort as string | null) : defaults.outputPort;
        const cfg = { ...((n.data.nodeConfig as Record<string, unknown> | undefined) ?? {}) };
        if (n.data.nodeType === 'manual_trigger') {
          cfg.payload = payload;
        }
        return {
          id: n.id,
          label: n.data.label,
          node_type: n.data.nodeType,
          category: n.data.category,
          x: Math.round(n.position.x),
          y: Math.round(n.position.y),
          input_port: inputPort,
          output_port: outputPort,
          enabled: n.data.enabled !== false,
          requires_approval: Boolean(n.data.requiresApproval),
          config: cfg
        };
      }),
      edges: edges.map((e, i) => ({
        id: e.id || `e${i}`,
        from_node: e.source,
        to_node: e.target
      }))
    };
  }

  async function runGraph() {
    if (containsSecretMarker(payload) || nodes.some((n) => containsSecretMarker(n.data.label))) {
      notice = 'Execution blocked: secret pattern detected in node label or payload.';
      return;
    }
    const refs = toNodeRefs(nodes);
    for (const e of edges) {
      const src = refs.find((r) => r.id === e.source);
      const dst = refs.find((r) => r.id === e.target);
      if (src && dst && src.outputPort && dst.inputPort && src.outputPort !== dst.inputPort && src.outputPort !== 'any' && dst.inputPort !== 'any') {
        notice = `Incompatible port connection (${e.source} ${src.outputPort} → ${e.target} ${dst.inputPort}).`;
        return;
      }
    }

    running = true;
    runSummary = null;
    notice = null;
    nodes = nodes.map((n) => ({
      ...n,
      data: {
        ...n.data,
        execState: n.data.enabled === false ? 'skipped' : 'queued',
        status: 'idle',
        errorText: undefined
      }
    }));
    edges = edges.map((e) => ({ ...e, animated: true }));
    try {
      const res = await executeWorkflow(buildSchema());
      const byNode = new Map(res.records.map((r) => [r.node_id, r]));
      nodes = nodes.map((n) => {
        const rec = byNode.get(n.id);
        if (!rec) return n;
        const execState = (rec.state || 'idle') as NodeExecStatus;
        return {
          ...n,
          data: {
            ...n.data,
            execState,
            status: mapExecToUiStatus(execState),
            outputPreview: rec.output_preview,
            errorText: rec.error ?? undefined,
            elapsedUs: rec.elapsed_us
          }
        };
      });
      if (!res.ok && res.errors.length > 0) {
        runSummary = `Validation failed · ${res.errors[0]}`;
      } else {
        runSummary = `${res.ok ? 'Completed' : 'Halted'} · ${res.records.length} nodes · ${res.ai_tokens_used} AI tokens`;
      }
    } catch (e) {
      notice = e instanceof Error ? e.message : String(e);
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
  <!-- Searchable Node Library Sidebar (click or drag onto canvas) -->
  <aside class="w-[244px] shrink-0 border-r border-[var(--border)] bg-[var(--sidebar)] p-3 flex flex-col gap-2.5 overflow-y-auto">
    <div class="flex items-center justify-between">
      <span class="text-[12px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
        Node Library
      </span>
      <span class="mono text-[10px] text-[var(--text-muted)]">{nodes.length}/{MAX_UI_NODES}</span>
    </div>
    <div class="flex items-center gap-2 h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--surface)]">
      <Search class="w-3.5 h-3.5 text-[var(--text-muted)]" />
      <input
        bind:value={libQuery}
        placeholder="Filter nodes or port..."
        class="flex-1 bg-transparent text-[12.5px] focus:outline-none"
      />
    </div>
    <div class="text-[10.5px] text-[var(--text-muted)]">
      Drag onto canvas or click to add. Typed ports enforced.
    </div>
    <div class="space-y-1.5">
      {#each filteredCatalog as item}
        <button
          type="button"
          draggable={item.enabled}
          ondragstart={(e) => onLibraryDragStart(e, item)}
          disabled={!item.enabled}
          onclick={() => addCatalogNodeAt(item)}
          data-testid="catalog-{item.nodeType}"
          class="w-full text-left px-2.5 py-2 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--elevated)] disabled:opacity-45 disabled:cursor-not-allowed transition-colors cursor-grab active:cursor-grabbing"
        >
          <div class="flex items-center justify-between text-[12.5px] font-medium">
            <span class="truncate">{item.label}</span>
            {#if item.enabled}
              <Plus class="w-3.5 h-3.5 text-[var(--accent)] shrink-0" />
            {/if}
          </div>
          <div class="text-[11px] text-[var(--text-muted)] mono truncate">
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
          class="h-7 w-[132px] px-2 rounded-md border border-[var(--border)] bg-[var(--bg)] mono text-[12px] focus:outline-none"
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
                data: makeNodeData({
                  label: 'Manual Trigger',
                  category: 'trigger',
                  nodeType: 'manual_trigger',
                  description: 'trigger · emits text',
                  inputPort: null,
                  outputPort: 'text',
                  config: { payload }
                })
              }
            ];
            edges = [];
            selectedId = 'n1-trigger';
            selectedEdgeId = null;
            runSummary = null;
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
              {
                id: 'b-trig',
                type: 'orchestra',
                position: { x: 40, y: 160 },
                data: makeNodeData({
                  label: 'Manual Trigger',
                  category: 'trigger',
                  nodeType: 'manual_trigger',
                  description: 'trigger · emits text',
                  inputPort: null,
                  outputPort: 'text',
                  config: { payload }
                })
              },
              {
                id: 'b-upper',
                type: 'orchestra',
                position: { x: 340, y: 60 },
                data: makeNodeData({
                  label: 'Branch A: Uppercase',
                  category: 'logic',
                  nodeType: 'transform_upper',
                  description: 'text → text',
                  inputPort: 'text',
                  outputPort: 'text'
                })
              },
              {
                id: 'b-count',
                type: 'orchestra',
                position: { x: 340, y: 250 },
                data: makeNodeData({
                  label: 'Branch B: Char Count',
                  category: 'logic',
                  nodeType: 'transform_count_chars',
                  description: 'text → number',
                  inputPort: 'text',
                  outputPort: 'number'
                })
              },
              {
                id: 'b-out-a',
                type: 'orchestra',
                position: { x: 660, y: 60 },
                data: makeNodeData({
                  label: 'Output A (Text)',
                  category: 'output',
                  nodeType: 'save_result',
                  description: 'text → output',
                  inputPort: 'text',
                  outputPort: null
                })
              },
              {
                id: 'b-out-b',
                type: 'orchestra',
                position: { x: 660, y: 250 },
                data: makeNodeData({
                  label: 'Output B (Number)',
                  category: 'output',
                  nodeType: 'save_result',
                  description: 'number → output',
                  inputPort: 'number',
                  outputPort: null
                })
              }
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
            notice = 'Loaded 2-branch typed DAG';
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
          class="h-8 px-3.5 rounded-lg bg-[var(--accent)] text-[var(--on-accent)] font-medium text-[12.5px] flex items-center gap-1.5 cursor-pointer whitespace-nowrap shrink-0 motion-control"
        >
          <Play class="w-3.5 h-3.5" />
          Run Graph
        </button>
      </div>
    </div>

    <div
      bind:this={flowContainerEl}
      role="application"
      aria-label="Workflow studio canvas"
      ondragover={onCanvasDragOver}
      ondragleave={() => (dragOverCanvas = false)}
      ondrop={onCanvasDrop}
      class="relative flex-1 min-h-0 {dragOverCanvas ? 'ring-2 ring-inset ring-[var(--accent)]/60' : ''}"
    >
      {#if notice || runSummary}
        <div
          data-testid="workflow-banner"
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
        bind:viewport
        {nodeTypes}
        {isValidConnection}
        onbeforeconnect={onBeforeConnect}
        fitView
        fitViewOptions={{ padding: 0.18, maxZoom: 1.05 }}
        colorMode="dark"
        onnodedragstart={({ targetNode }) => pushHistory(`drag:${targetNode?.id ?? 'node'}`)}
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
    <aside class="w-[272px] shrink-0 border-l border-[var(--border)] bg-[var(--sidebar)] p-3.5 space-y-3 overflow-y-auto">
      <div class="text-[12px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
        Node Inspector
      </div>
      <div class="space-y-1">
        <div class="text-[11px] text-[var(--text-muted)]">ID</div>
        <div class="mono text-[12px] truncate">{selectedNode.id}</div>
      </div>
      <div class="space-y-1">
        <label class="text-[11px] text-[var(--text-muted)]" for="inspector-label">Label</label>
        <input
          id="inspector-label"
          value={selectedNode.data.label}
          oninput={(e) =>
            updateSelectedData(
              { label: (e.currentTarget as HTMLInputElement).value },
              `label:${selectedNode.id}`
            )}
          class="w-full h-8 px-2 rounded-md border border-[var(--border)] bg-[var(--surface)] text-[13px] font-medium focus:outline-none focus:border-[var(--accent)]"
        />
      </div>
      <div class="space-y-1">
        <div class="text-[11px] text-[var(--text-muted)]">Category / Type</div>
        <div class="mono text-[12px]">{selectedNode.data.category} · {selectedNode.data.nodeType}</div>
      </div>
      <div class="space-y-1">
        <div class="text-[11px] text-[var(--text-muted)]">Typed Ports</div>
        <div class="mono text-[11.5px] text-[var(--accent)]">
          in: {String(selectedNode.data.inputPort ?? 'none')} · out: {String(selectedNode.data.outputPort ?? 'none')}
        </div>
        {#if selectedNode.data.nodeType === 'save_result'}
          <select
            aria-label="Output sink input port type"
            value={String(selectedNode.data.inputPort ?? 'text')}
            onchange={(e) => {
              const p = (e.currentTarget as HTMLSelectElement).value as PortType;
              updateSelectedData({
                inputPort: p,
                description: `${p} → output`
              });
            }}
            class="w-full h-8 px-2 rounded-md border border-[var(--border)] text-[12px]"
          >
            {#each TYPED_PORTS as p}
              <option value={p}>accept: {p}</option>
            {/each}
          </select>
        {/if}
      </div>
      <div class="flex items-center justify-between gap-2 pt-1">
        <label class="text-[12px] text-[var(--text-secondary)] flex items-center gap-2 cursor-pointer">
          <input
            type="checkbox"
            checked={selectedNode.data.enabled !== false}
            onchange={(e) =>
              updateSelectedData({ enabled: (e.currentTarget as HTMLInputElement).checked })}
          />
          Enabled
        </label>
        <label class="text-[12px] text-[var(--text-secondary)] flex items-center gap-2 cursor-pointer">
          <input
            type="checkbox"
            checked={Boolean(selectedNode.data.requiresApproval)}
            onchange={(e) =>
              updateSelectedData({ requiresApproval: (e.currentTarget as HTMLInputElement).checked })}
          />
          Approval Gate
        </label>
      </div>
      {#if selectedNode.data.nodeType === 'number_gt' || selectedNode.data.nodeType === 'math_threshold'}
        <div class="space-y-1">
          <label class="text-[11px] text-[var(--text-muted)]" for="inspector-threshold">
            Threshold (&gt; N)
          </label>
          <input
            id="inspector-threshold"
            value={String((selectedNode.data.nodeConfig as Record<string, string> | undefined)?.threshold ?? '10')}
            oninput={(e) =>
              updateSelectedConfig('threshold', (e.currentTarget as HTMLInputElement).value)}
            class="w-full h-8 px-2 rounded-md border border-[var(--border)] bg-[var(--surface)] mono text-[12px]"
          />
        </div>
      {/if}
      <div class="space-y-1">
        <div class="text-[11px] text-[var(--text-muted)]">Execution State</div>
        <div class="mono text-[12px] text-[var(--success)]">
          {String(selectedNode.data.execState ?? selectedNode.data.status)}
          {#if typeof selectedNode.data.elapsedUs === 'number'}
            <span class="text-[var(--text-muted)]"> · {selectedNode.data.elapsedUs} µs</span>
          {/if}
        </div>
      </div>
      {#if selectedNode.data.outputPreview}
        <div class="space-y-1">
          <div class="text-[11px] text-[var(--text-muted)]">Output Preview</div>
          <pre class="p-2 rounded-lg bg-[var(--code-bg)] border border-[var(--border)] mono text-[11.5px] overflow-x-auto">{selectedNode.data.outputPreview}</pre>
        </div>
      {/if}
      {#if typeof selectedNode.data.errorText === 'string' && selectedNode.data.errorText}
        <div class="space-y-1">
          <div class="text-[11px] text-[var(--error)]">Error / Halted Reason</div>
          <pre class="p-2 rounded-lg bg-[var(--code-bg)] border border-[var(--error)]/40 mono text-[11.5px] text-[var(--error)] overflow-x-auto whitespace-pre-wrap">{selectedNode.data.errorText}</pre>
        </div>
      {/if}
    </aside>
  {/if}
</div>
