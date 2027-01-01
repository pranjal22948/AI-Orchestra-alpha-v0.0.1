<script lang="ts">
  import {
    Box,
    Focus,
    Layers,
    Maximize2,
    Minimize2,
    Search,
    ShieldCheck,
    Sparkles,
    X
  } from 'lucide-svelte';
  import NeuralGraph3DCanvas from './NeuralGraph3DCanvas.svelte';
  import { appStore } from '../stores/app.svelte';
  import { ohicStore } from '../stores/ohic.svelte';
  import {
    buildLodNeuralGraph,
    NEURAL_NODE_STYLES,
    type NeuralEdge,
    type NeuralNode,
    type NeuralNodeKind
  } from '../utils/neural-graph-3d';
  import type { VexExperienceDetailed } from '../types/memory';

  interface Props {
    vexList: VexExperienceDetailed[];
    forgeFiles: string[];
    decisionCount: number;
    initialQuery?: string;
  }

  let { vexList = [], forgeFiles = [], decisionCount = 0, initialQuery = '' }: Props = $props();

  let viewMode = $state<'3d' | '2d'>('3d');
  let graphMode = $state<'memory' | 'mission'>('memory');
  let focusMode = $state(false);
  let ambientParticles = $state(true);
  let fullscreen = $state(false);
  let query = $state(initialQuery);
  let kindFilter = $state<'all' | NeuralNodeKind>('all');
  let expandedCluster = $state<string | null>(null);
  let selectedNode = $state<NeuralNode | null>(null);

  // Build graph strictly from REAL Orchestra runtime state (zero fabricated knowledge)
  const rawGraph = $derived.by(() => {
    const nodes: NeuralNode[] = [];
    const edges: NeuralEdge[] = [];

    if (graphMode === 'mission') {
      const mission = ohicStore.activeMission;
      if (mission) {
        const seen = new Set<string>();
        for (const ev of mission.topology_events) {
          const kind: NeuralNodeKind =
            ev.level === 0
              ? 'decision'
              : ev.level === 1
                ? 'project'
                : ev.level === 2
                  ? 'agent'
                  : ev.level === 5
                    ? 'memory'
                    : ev.level === 6
                      ? ev.status === 'verified'
                        ? 'document'
                        : 'conflict'
                      : 'agent';
          if (!seen.has(ev.node_id)) {
            seen.add(ev.node_id);
            nodes.push({
              id: ev.node_id,
              label: ev.label,
              kind,
              project: `L${ev.level}`,
              provenance: ev.status === 'verified' || ev.status === 'admitted' ? 'confirmed' : 'observed',
              detail: `[L${ev.level} · ${ev.status}] ${ev.detail}`,
              x: 0, y: 0, z: 0
            });
          }
          if (ev.parent_id) {
            edges.push({ source: ev.parent_id, target: ev.node_id, relation: ev.kind });
          }
        }
        return { nodes, edges };
      }
      nodes.push({
        id: 'L0_GOVERNOR_IDLE',
        label: 'Level 0 Governor (Idle)',
        kind: 'decision',
        project: 'OHIC',
        provenance: 'confirmed',
        detail: 'No active OHIC mission yet. Launch a mission from JARVIS or click "Run Live Mission".',
        x: 0, y: 0, z: 0
      });
      return { nodes, edges };
    }

    // 1. Real project folders
    for (const folder of appStore.projectFolders) {
      nodes.push({
        id: `proj:${folder}`,
        label: folder,
        kind: 'project',
        project: folder,
        provenance: 'confirmed',
        detail: `Local Orchestra project workspace "${folder}".`,
        x: 0, y: 0, z: 0
      });
    }

    // 2. Real local conversations & message provenance
    for (const conv of appStore.conversations) {
      const folder = appStore.getConversationFolder(conv.id);
      const cid = `conv:${conv.id}`;
      nodes.push({
        id: cid,
        label: conv.title,
        kind: 'conversation',
        project: folder,
        provenance: 'confirmed',
        detail: `${conv.messages.length} local turn(s) · updated ${conv.updatedAt.slice(0, 19)}`,
        x: 0, y: 0, z: 0
      });
      edges.push({ source: `proj:${folder}`, target: cid, relation: 'contains_thread' });
    }

    // 3. Real VEX / SQLite verified memories
    for (const v of vexList) {
      const vid = `mem:${v.id}`;
      nodes.push({
        id: vid,
        label: v.task_summary.slice(0, 42) || `Memory #${v.id}`,
        kind: v.outcome === 'failed' ? 'conflict' : 'memory',
        project: v.project_scope || 'General',
        provenance: v.outcome === 'success' ? 'confirmed' : 'observed',
        detail: `Model: ${v.model} · Outcome: ${v.outcome} · Scope: ${v.project_scope || 'General'}`,
        x: 0, y: 0, z: 0
      });
      const projId = `proj:${appStore.projectFolders.includes(v.project_scope || '') ? v.project_scope : 'General'}`;
      edges.push({ source: projId, target: vid, relation: 'stores_memory' });
    }

    // 4. Real Forge workspace documents
    for (const f of forgeFiles.slice(0, 16)) {
      const fid = `doc:${f}`;
      nodes.push({
        id: fid,
        label: f.split('/').pop() || f,
        kind: 'document',
        project: 'General',
        provenance: 'confirmed',
        detail: `Authorized workspace file: ${f}`,
        x: 0, y: 0, z: 0
      });
      edges.push({ source: 'proj:General', target: fid, relation: 'tracks_document' });
    }

    // 5. Real active local model & Shield approval nodes
    nodes.push({
      id: `agent:model:${appStore.selectedModel}`,
      label: appStore.selectedModel,
      kind: 'agent',
      project: 'General',
      provenance: 'observed',
      detail: `Active local inference model (${appStore.routingMode}).`,
      x: 0, y: 0, z: 0
    });
    edges.push({ source: 'proj:General', target: `agent:model:${appStore.selectedModel}`, relation: 'routed_by' });

    if (decisionCount > 0) {
      nodes.push({
        id: 'decision:chronicle',
        label: `Chronicle Decisions (${decisionCount})`,
        kind: 'decision',
        project: 'General',
        provenance: 'confirmed',
        detail: `${decisionCount} verified architectural decisions loaded from local Chronicle.`,
        x: 0, y: 0, z: 0
      });
      edges.push({ source: 'proj:General', target: 'decision:chronicle', relation: 'governs' });
    }

    const filteredNodes =
      kindFilter === 'all' ? nodes : nodes.filter((n) => n.kind === kindFilter || n.kind === 'project');
    const keepIds = new Set(filteredNodes.map((n) => n.id));
    const filteredEdges = edges.filter((e) => keepIds.has(e.source) && keepIds.has(e.target));
    return { nodes: filteredNodes, edges: filteredEdges };
  });

  const lodGraph = $derived(
    buildLodNeuralGraph(rawGraph.nodes, rawGraph.edges, 160, expandedCluster)
  );

  function handleSelect(node: NeuralNode | null) {
    if (node && node.kind === 'cluster') {
      const key = node.id.replace(/^cluster:/, '').replace(/:rem$/, '');
      expandedCluster = expandedCluster === key ? null : key;
    }
    selectedNode = node;
  }
</script>

<div
  class={fullscreen
    ? 'fixed inset-0 z-50 bg-[var(--bg)] flex flex-col p-4 gap-3'
    : 'flex-1 min-h-0 flex flex-col gap-3'}
  data-testid="neural-knowledge-panel"
>
  <!-- Top Controls Bar -->
  <div class="flex flex-wrap items-center justify-between gap-2 p-3 rounded-xl border border-[var(--border)] bg-[var(--surface)]/85 glass-surface">
    <div class="flex flex-wrap items-center gap-2">
      <div class="flex items-center rounded-lg border border-[var(--border)] bg-[var(--elevated)] p-0.5 text-[11.5px]">
        <button
          type="button"
          data-testid="neural-mode-3d"
          onclick={() => (viewMode = '3d')}
          class="px-2.5 py-1 rounded-md flex items-center gap-1 cursor-pointer {viewMode === '3d'
            ? 'bg-[var(--accent-soft)] text-[var(--accent)] font-medium'
            : 'text-[var(--text-secondary)]'}"
        >
          <Box class="w-3.5 h-3.5" /> 3D Neural
        </button>
        <button
          type="button"
          data-testid="neural-mode-2d"
          onclick={() => (viewMode = '2d')}
          class="px-2.5 py-1 rounded-md flex items-center gap-1 cursor-pointer {viewMode === '2d'
            ? 'bg-[var(--accent-soft)] text-[var(--accent)] font-medium'
            : 'text-[var(--text-secondary)]'}"
        >
          <Layers class="w-3.5 h-3.5" /> 2D Flat
        </button>
      </div>

      <div class="flex items-center rounded-lg border border-[var(--border)] bg-[var(--elevated)] p-0.5 text-[11.5px]">
        <button
          type="button"
          data-testid="neural-graph-memory"
          onclick={() => (graphMode = 'memory')}
          class="px-2.5 py-1 rounded-md cursor-pointer {graphMode === 'memory'
            ? 'bg-[var(--accent-soft)] text-[var(--accent)] font-medium'
            : 'text-[var(--text-secondary)]'}"
        >
          Memory Graph
        </button>
        <button
          type="button"
          data-testid="neural-graph-mission"
          onclick={() => (graphMode = 'mission')}
          class="px-2.5 py-1 rounded-md cursor-pointer {graphMode === 'mission'
            ? 'bg-[var(--accent-soft)] text-[var(--accent)] font-medium'
            : 'text-[var(--text-secondary)]'}"
        >
          Live Mission Topology
        </button>
      </div>

      {#if graphMode === 'mission'}
        <button
          type="button"
          data-testid="neural-launch-mission"
          disabled={ohicStore.running}
          onclick={() =>
            ohicStore.launchMission(
              'Analyze Orchestra architecture, check security boundaries, and synthesize verification summary'
            )}
          class="h-8 px-2.5 rounded-lg border border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--accent)] text-[11.5px] font-medium cursor-pointer disabled:opacity-50"
        >
          {ohicStore.running ? 'Running OHIC...' : 'Run Live Mission'}
        </button>
      {/if}

      <button
        type="button"
        data-testid="neural-focus-toggle"
        onclick={() => (focusMode = !focusMode)}
        class="h-8 px-2.5 rounded-lg border text-[11.5px] flex items-center gap-1 cursor-pointer {focusMode
          ? 'border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--accent)]'
          : 'border-[var(--border)] bg-[var(--elevated)] text-[var(--text-secondary)]'}"
      >
        <Focus class="w-3.5 h-3.5" /> Focus
      </button>

      <button
        type="button"
        onclick={() => (ambientParticles = !ambientParticles)}
        class="h-8 px-2.5 rounded-lg border text-[11.5px] flex items-center gap-1 cursor-pointer {ambientParticles
          ? 'border-[var(--accent)]/60 bg-[var(--accent-soft)]/60 text-[var(--accent)]'
          : 'border-[var(--border)] bg-[var(--elevated)] text-[var(--text-secondary)]'}"
      >
        <Sparkles class="w-3.5 h-3.5" /> Particles
      </button>

      <select
        bind:value={kindFilter}
        aria-label="Filter node category"
        class="h-8 px-2 rounded-lg border border-[var(--border)] bg-[var(--elevated)] text-[11.5px]"
      >
        <option value="all">All Real Nodes ({rawGraph.nodes.length})</option>
        <option value="project">Projects</option>
        <option value="conversation">Conversations</option>
        <option value="memory">Verified Memories</option>
        <option value="document">Documents</option>
        <option value="agent">Agents / Models</option>
        <option value="decision">Decisions</option>
        <option value="conflict">Conflicts</option>
      </select>
    </div>

    <div class="flex items-center gap-2">
      <div class="relative">
        <Search class="w-3.5 h-3.5 text-[var(--text-muted)] absolute left-2.5 top-2" />
        <input
          bind:value={query}
          placeholder="Highlight nodes or topics..."
          aria-label="Search neural knowledge graph"
          class="h-8 pl-8 pr-2.5 w-[200px] rounded-lg border border-[var(--border)] bg-[var(--elevated)] text-[12px] focus:outline-none focus:border-[var(--accent)]"
        />
      </div>
      <button
        type="button"
        data-testid="neural-fullscreen-btn"
        onclick={() => (fullscreen = !fullscreen)}
        class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[11.5px] flex items-center gap-1 cursor-pointer"
      >
        {#if fullscreen}
          <Minimize2 class="w-3.5 h-3.5" /> Exit
        {:else}
          <Maximize2 class="w-3.5 h-3.5" /> Full-Screen
        {/if}
      </button>
    </div>
  </div>

  <!-- Main 3D Canvas + Node Provenance Inspector -->
  <div class="flex-1 min-h-[420px] grid grid-cols-1 lg:grid-cols-12 gap-3">
    <div class="lg:col-span-9 rounded-2xl border border-[var(--border)] bg-[#070b14]/90 relative overflow-hidden">
      <NeuralGraph3DCanvas
        nodes={lodGraph.nodes}
        edges={lodGraph.edges}
        {viewMode}
        selectedId={selectedNode?.id ?? null}
        {focusMode}
        {ambientParticles}
        highlightQuery={query}
        onSelect={handleSelect}
      />
      <div class="absolute bottom-3 left-3 px-2.5 py-1 rounded-lg bg-black/65 border border-white/10 text-[11px] text-slate-300 flex items-center gap-2">
        <ShieldCheck class="w-3.5 h-3.5 text-emerald-400" />
        <span>100% Real Local Data · {lodGraph.nodes.length} rendered / {lodGraph.totalStoredRecords} stored · LOD {lodGraph.buildMs}ms · Drag to orbit · Scroll to zoom</span>
      </div>
    </div>

    <aside class="lg:col-span-3 p-4 rounded-2xl border border-[var(--border)] bg-[var(--surface)]/85 glass-surface flex flex-col gap-3 overflow-y-auto">
      <div class="flex items-center justify-between">
        <span class="text-[12.5px] font-semibold">Node &amp; Provenance Inspector</span>
        {#if selectedNode}
          <button type="button" onclick={() => (selectedNode = null)} class="p-1 rounded hover:bg-[var(--hover)] cursor-pointer">
            <X class="w-3.5 h-3.5" />
          </button>
        {/if}
      </div>

      {#if selectedNode}
        {@const st = NEURAL_NODE_STYLES[selectedNode.kind]}
        <div class="space-y-2 text-[12px]">
          <div class="flex items-center gap-2">
            <span class="w-3 h-3 rounded-full shrink-0" style="background: {st.color};"></span>
            <span class="font-semibold text-[13.5px] break-words">{selectedNode.label}</span>
          </div>
          <div class="flex flex-wrap gap-1.5 text-[10.5px] uppercase tracking-wider">
            <span class="px-2 py-0.5 rounded bg-[var(--elevated)] border border-[var(--border)]">{selectedNode.kind}</span>
            <span class="px-2 py-0.5 rounded bg-[var(--accent-soft)] text-[var(--accent)]">{selectedNode.provenance}</span>
            {#if selectedNode.project}
              <span class="px-2 py-0.5 rounded bg-[var(--elevated)] border border-[var(--border)]">{selectedNode.project}</span>
            {/if}
          </div>
          <p class="text-[var(--text-secondary)] leading-relaxed">{selectedNode.detail}</p>
        </div>
      {:else}
        <p class="text-[12px] text-[var(--text-secondary)] leading-relaxed">
          Click any node in the 3D Neural Knowledge Graph to inspect its real local provenance, project scope, and connected relationships.
        </p>
      {/if}

      <div class="pt-3 border-t border-[var(--border)] space-y-1.5">
        <div class="text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">MCP Shared Memory Gateway</div>
        <p class="text-[11.5px] text-[var(--text-secondary)]">
          Local SQLite + FTS5 + Wiki + Cedar-scoped MCP memory operations ready for authorized external clients (Claude Code, Codex, Cursor). Zero cloud upload.
        </p>
      </div>
    </aside>
  </div>
</div>
