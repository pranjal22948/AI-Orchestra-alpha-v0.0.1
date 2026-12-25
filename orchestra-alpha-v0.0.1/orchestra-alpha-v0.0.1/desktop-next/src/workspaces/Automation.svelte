<script lang="ts">
  import {
    SvelteFlow,
    Background,
    Controls,
    MiniMap,
    type Connection,
    type Viewport
  } from '@xyflow/svelte';
  import '@xyflow/svelte/dist/style.css';
  import { Download, GitBranch, Play, Plus, Redo2, Search, Trash2, Undo2, Upload } from 'lucide-svelte';
  import OrchestraNode from '../lib/components/automation/OrchestraNode.svelte';
  import { executeWorkflow } from '../lib/services/backend';
  import { createAutomationStore, MAX_UI_NODES } from '../lib/stores/automation.svelte';
  import {
    TYPED_PORTS,
    type CatalogNodeItem,
    type PortType
  } from '../lib/utils/automation-controller';

  const nodeTypes = { orchestra: OrchestraNode };
  const store = createAutomationStore();
  const selectedNode = $derived(store.selectedNode);

  let viewport = $state<Viewport>({ x: 0, y: 0, zoom: 1 });
  let fileInputEl = $state<HTMLInputElement | null>(null);
  let flowContainerEl = $state<HTMLDivElement | null>(null);
  let dragOverCanvas = $state(false);

  function isValidConnection(connection: { source: string; target: string }): boolean {
    return store.isValidConnection(connection);
  }

  function onBeforeConnect(connection: Connection) {
    return store.onBeforeConnect(connection);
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
      store.addCatalogNodeAt(item, pos);
    } catch {
      store.setNotice('Failed to drop node onto canvas.');
    }
  }

  async function onImportFile(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    try {
      const text = await file.text();
      store.importWorkflowJson(text);
    } finally {
      input.value = '';
    }
  }

  async function runGraph() {
    await store.runWithExecutor(executeWorkflow);
  }

  function exportJson() {
    const blob = new Blob([JSON.stringify(store.buildSchema(), null, 2)], { type: 'application/json' });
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
      <span class="mono text-[10px] text-[var(--text-muted)]">{store.nodes.length}/{MAX_UI_NODES}</span>
    </div>
    <div class="flex items-center gap-2 h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--surface)]">
      <Search class="w-3.5 h-3.5 text-[var(--text-muted)]" />
      <input
        bind:value={store.libQuery}
        placeholder="Filter nodes or port..."
        class="flex-1 bg-transparent text-[12.5px] focus:outline-none"
      />
    </div>
    <div class="text-[10.5px] text-[var(--text-muted)]">
      Drag onto canvas or click to add. Typed ports enforced.
    </div>
    <div class="space-y-1.5">
      {#each store.filteredCatalog as item}
        <button
          type="button"
          draggable={item.enabled}
          ondragstart={(e) => onLibraryDragStart(e, item)}
          disabled={!item.enabled}
          onclick={() => store.addCatalogNodeAt(item)}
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
          bind:value={store.payload}
          aria-label="Trigger payload"
          class="h-7 w-[132px] px-2 rounded-md border border-[var(--border)] bg-[var(--bg)] mono text-[12px] focus:outline-none"
        />
      </div>
      <div class="flex items-center gap-1.5 shrink-0">
        <button
          type="button"
          data-testid="workflow-undo"
          onclick={() => store.undo()}
          disabled={!store.canUndo}
          class="h-8 w-8 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] disabled:opacity-40 flex items-center justify-center cursor-pointer"
          aria-label="Undo"
          title="Undo"
        >
          <Undo2 class="w-3.5 h-3.5" />
        </button>
        <button
          type="button"
          data-testid="workflow-redo"
          onclick={() => store.redo()}
          disabled={!store.canRedo}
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
          onclick={() => store.startBlankWorkflow()}
          class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12px] flex items-center gap-1 cursor-pointer"
        >
          <Plus class="w-3.5 h-3.5" />
          New
        </button>
        <button
          type="button"
          data-testid="workflow-branching-template"
          onclick={() => store.loadBranchingTemplate()}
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
          onclick={() => store.deleteSelected()}
          disabled={!store.selectedId && !store.selectedEdgeId}
          title={store.selectedEdgeId ? 'Delete selected edge' : 'Delete selected node'}
          aria-label={store.selectedEdgeId ? 'Delete selected edge' : 'Delete selected node'}
          class="h-8 w-8 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] disabled:opacity-40 flex items-center justify-center cursor-pointer shrink-0 motion-control"
        >
          <Trash2 class="w-3.5 h-3.5" />
        </button>
        <button
          type="button"
          data-testid="workflow-run"
          onclick={runGraph}
          disabled={store.running}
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
      {#if store.notice || store.runSummary || store.storageWarning}
        <div
          data-testid="workflow-banner"
          class="absolute top-3 left-1/2 -translate-x-1/2 z-10 px-3 py-1 rounded-full border border-[var(--border)] bg-[var(--elevated)]/95 mono text-[11.5px] shadow-md whitespace-nowrap motion-overlay {store.notice || store.storageWarning
            ? 'text-[var(--warning)]'
            : 'text-[var(--success)]'}"
        >
          {store.notice ?? store.runSummary ?? store.storageWarning}
        </div>
      {/if}
      <SvelteFlow
        bind:nodes={store.nodes}
        bind:edges={store.edges}
        bind:viewport
        {nodeTypes}
        {isValidConnection}
        onbeforeconnect={onBeforeConnect}
        fitView
        fitViewOptions={{ padding: 0.18, maxZoom: 1.05 }}
        colorMode="dark"
        onnodedragstart={({ targetNode }) => store.pushHistory(`drag:${targetNode?.id ?? 'node'}`)}
        onnodeclick={(ev) => store.setSelectedNode(ev.node.id)}
        onedgeclick={(ev) => store.setSelectedEdge(ev.edge.id)}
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
            store.updateSelectedData(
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
              store.updateSelectedData({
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
              store.updateSelectedData({ enabled: (e.currentTarget as HTMLInputElement).checked })}
          />
          Enabled
        </label>
        <label class="text-[12px] text-[var(--text-secondary)] flex items-center gap-2 cursor-pointer">
          <input
            type="checkbox"
            checked={Boolean(selectedNode.data.requiresApproval)}
            onchange={(e) =>
              store.updateSelectedData({ requiresApproval: (e.currentTarget as HTMLInputElement).checked })}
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
              store.updateSelectedConfig('threshold', (e.currentTarget as HTMLInputElement).value)}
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
