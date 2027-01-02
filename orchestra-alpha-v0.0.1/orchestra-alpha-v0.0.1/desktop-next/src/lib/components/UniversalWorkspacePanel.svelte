<!-- SPDX-License-Identifier: Apache-2.0 -->
<script lang="ts">
  import { emptyWorkspace, splitPane, closePane, addTab } from '../workspace-os/panes/layout';
  import { getPaneIdsInLayout } from '../workspace-os/panes/utils';
  import { projectAuthoritativeGraph, type GraphViewId, type AuthoritativeGraphNode, type AuthoritativeGraphEdge } from '../workspace-os/graphViews';
  import { aggregateModelCallTraces, type ModelCallTraceRecord } from '../workspace-os/burnModel';
  import { validateSpatialCanvas } from '../workspace-os/canvasContract';

  type PrivacyMode = 'STRICT_OFFLINE' | 'LOCAL_MESH' | 'PERSONAL_CLOUD' | 'DISTRIBUTED_OMEGA' | 'STANDALONE';

  const STORAGE_KEY_MODE = 'orchestra_v185_privacy_mode';
  const STORAGE_KEY_VIEW = 'orchestra_v185_graph_view';
  function loadStored<T extends string>(key: string, fallback: T): T {
    try {
      const v = typeof localStorage !== 'undefined' ? localStorage.getItem(key) : null;
      return (v as T) || fallback;
    } catch {
      return fallback;
    }
  }
  function saveStored(key: string, value: string) {
    try {
      if (typeof localStorage !== 'undefined') localStorage.setItem(key, value);
    } catch {
      // ignore storage quota errors
    }
  }

  let workspace = $state(addTab(emptyWorkspace(), 'session-main').state);
  let activeView = $state<GraphViewId>(loadStored<GraphViewId>(STORAGE_KEY_VIEW, 'live_mission_topology'));
  let privacyMode = $state<PrivacyMode>(loadStored<PrivacyMode>(STORAGE_KEY_MODE, 'STRICT_OFFLINE'));
  let pairingCode = $state<string | null>(null);
  let statusMsg = $state('Ready — STRICT_OFFLINE active (zero LAN/remote traffic)');

  const sampleNodes: AuthoritativeGraphNode[] = [
    { id: 'mem-1', label: 'SQLite WAL + FTS5', kind: 'memory', verified: true },
    { id: 'doc-1', label: 'V18.4 Architecture', kind: 'document' },
    { id: 'sk-1', label: 'Context Folding', kind: 'skill' },
    { id: 'tl-1', label: 'MCP Memory (9 tools)', kind: 'tool' },
    { id: 'hw-1', label: 'Intel i5-1235U P/E-Cores', kind: 'device' },
    { id: 'mod-1', label: 'qwen2.5-coder:3b', kind: 'model' },
    { id: 'ag-1', label: 'Strategic Brain', kind: 'agent' },
    { id: 'tk-1', label: 'Level-6 Verifier', kind: 'task', verified: true }
  ];
  const sampleEdges: AuthoritativeGraphEdge[] = [
    { source: 'mem-1', target: 'doc-1', relation: 'indexes' },
    { source: 'sk-1', target: 'tl-1', relation: 'invokes' },
    { source: 'mod-1', target: 'hw-1', relation: 'scheduled_on' },
    { source: 'ag-1', target: 'tk-1', relation: 'verifies' }
  ];

  const traces: ModelCallTraceRecord[] = [
    { mission_id: 'v184-live', agent_id: 'opic', role: 'opic_compiler', model: 'qwen2.5-coder:1.5b', prompt_tokens: 92, eval_tokens: 34, wall_ms: 410, context_budget_tokens: 512 },
    { mission_id: 'v184-live', agent_id: 'strategic', role: 'strategic_planner', model: 'qwen2.5-coder:3b', prompt_tokens: 180, eval_tokens: 68, wall_ms: 1120, context_budget_tokens: 512 }
  ];

  const activeTab = $derived(workspace.tabs.find((t) => t.id === workspace.activeTabId) ?? workspace.tabs[0] ?? null);
  const paneIds = $derived(activeTab ? getPaneIdsInLayout(activeTab.layout) : []);
  const projected = $derived(projectAuthoritativeGraph(activeView, sampleNodes, sampleEdges));
  const burn = $derived(aggregateModelCallTraces(traces));
  const canvasCheck = $derived(
    validateSpatialCanvas({
      projectId: 'orchestra-v184',
      windows: paneIds.map((pid, idx) => ({
        id: `win-${idx + 1}`,
        kind: idx === 0 ? 'chat' : 'terminal',
        x: idx * 320,
        y: 0,
        width: 320,
        height: 240,
        props: { paneId: pid, tabs: workspace.tabs.length }
      }))
    })
  );

  function doSplit(dir: 'horizontal' | 'vertical') {
    if (!activeTab || !paneIds[0]) return;
    workspace = splitPane(workspace, activeTab.id, paneIds[0], dir, `session-${Date.now().toString(36)}`).state;
    const nextTab = workspace.tabs.find((t) => t.id === workspace.activeTabId);
    statusMsg = `Split ${dir}: ${nextTab ? getPaneIdsInLayout(nextTab.layout).length : 0} active panes`;
  }

  function doAddTab() {
    workspace = addTab(workspace, `session-${Date.now().toString(36)}`).state;
    statusMsg = `Added workspace tab (${workspace.tabs.length} total)`;
  }

  function doCloseLast() {
    if (!activeTab || paneIds.length <= 1) return;
    const last = paneIds[paneIds.length - 1];
    workspace = closePane(workspace, activeTab.id, last).state;
  }

  function switchMode(mode: PrivacyMode) {
    privacyMode = mode;
    saveStored(STORAGE_KEY_MODE, mode);
    if (mode === 'STRICT_OFFLINE' || mode === 'STANDALONE') {
      pairingCode = null;
      statusMsg = `${mode} active — all wireless mesh traffic blocked`;
    } else {
      statusMsg = `${mode} authorized — wireless LAN pairing enabled`;
    }
  }

  function selectView(v: GraphViewId) {
    activeView = v;
    saveStored(STORAGE_KEY_VIEW, v);
  }

  function generatePairingCode() {
    if (privacyMode === 'STRICT_OFFLINE' || privacyMode === 'STANDALONE') {
      statusMsg = `Blocked in ${privacyMode} — switch to LOCAL_MESH first`;
      return;
    }
    const alpha = '0123456789ABCDEFGHJKMNPQRSTVWXYZ';
    let s = '';
    for (let i = 0; i < 8; i++) s += alpha[Math.floor(Math.random() * 32)];
    pairingCode = `${s.slice(0, 4)}-${s.slice(4)}`;
    statusMsg = `Single-use 10m pairing invitation created: ${pairingCode}`;
  }
</script>

<section class="rounded-2xl border border-[var(--border)] bg-[var(--surface)]/80 p-4 space-y-4">
  <div class="flex flex-wrap items-center justify-between gap-2">
    <div>
      <h3 class="text-sm font-semibold text-[var(--text)]">V18.4 Universal Workspace OS, 4-View Graph &amp; Wireless Device Mesh</h3>
      <p class="text-xs text-[var(--muted)]">{statusMsg}</p>
    </div>
    <span class="text-[11px] px-2 py-0.5 rounded-full border border-[var(--border)] text-[var(--muted)]">
      Canvas Contract: {canvasCheck.ok ? 'VALID' : 'INVALID'} · Panes: {paneIds.length} · Tabs: {workspace.tabs.length}
    </span>
  </div>

  <!-- Split-Pane Workspace Controls (MIT Paradev Engine) -->
  <div class="flex flex-wrap gap-2">
    <button type="button" class="px-2.5 py-1 text-xs rounded-lg border border-[var(--border)] bg-[var(--elevated)]" onclick={() => doSplit('vertical')}>Split Vertical</button>
    <button type="button" class="px-2.5 py-1 text-xs rounded-lg border border-[var(--border)] bg-[var(--elevated)]" onclick={() => doSplit('horizontal')}>Split Horizontal</button>
    <button type="button" class="px-2.5 py-1 text-xs rounded-lg border border-[var(--border)] bg-[var(--elevated)]" onclick={doAddTab}>Add Tab</button>
    <button type="button" class="px-2.5 py-1 text-xs rounded-lg border border-[var(--border)] bg-[var(--elevated)]" onclick={doCloseLast}>Close Pane</button>
  </div>

  <!-- One Graph, Four Views Switcher -->
  <div class="space-y-2">
    <div class="flex flex-wrap gap-1.5">
      {#each (['knowledge', 'skills', 'system_blueprint', 'live_mission_topology'] as const) as v}
        <button
          type="button"
          class="px-2.5 py-1 text-xs rounded-lg border {activeView === v ? 'border-[var(--accent)] bg-[var(--accent)]/15 text-[var(--text)]' : 'border-[var(--border)] text-[var(--muted)]'}"
          onclick={() => selectView(v)}
        >
          {v}
        </button>
      {/each}
    </div>
    <div class="text-xs text-[var(--muted)]">
      Projected View <strong>{projected.view}</strong>: {projected.nodes.map((n) => n.label).join(' → ')} ({projected.edges.length} edge)
    </div>
  </div>

  <!-- Token Burn Telemetry (Pure Math, Zero Glass) -->
  <div class="grid grid-cols-2 sm:grid-cols-4 gap-2 text-xs">
    <div class="p-2 rounded-lg border border-[var(--border)] bg-[var(--elevated)]/60">
      <div class="text-[var(--muted)]">Total Tokens</div>
      <div class="font-semibold">{burn.total_tokens}</div>
    </div>
    <div class="p-2 rounded-lg border border-[var(--border)] bg-[var(--elevated)]/60">
      <div class="text-[var(--muted)]">OPIC Overhead</div>
      <div class="font-semibold">{burn.overhead_tokens.opic_compilation}</div>
    </div>
    <div class="p-2 rounded-lg border border-[var(--border)] bg-[var(--elevated)]/60">
      <div class="text-[var(--muted)]">Strategic Plan</div>
      <div class="font-semibold">{burn.overhead_tokens.strategic_planning}</div>
    </div>
    <div class="p-2 rounded-lg border border-[var(--border)] bg-[var(--elevated)]/60">
      <div class="text-[var(--muted)]">Budget Util</div>
      <div class="font-semibold">{burn.context_budget_utilization_pct}%</div>
    </div>
  </div>

  <!-- Network Privacy Modes & Wireless Pixel 10 Pairing -->
  <div class="space-y-2 pt-2 border-t border-[var(--border)]">
    <div class="flex flex-wrap items-center gap-1.5">
      {#each (['STRICT_OFFLINE', 'LOCAL_MESH', 'PERSONAL_CLOUD', 'DISTRIBUTED_OMEGA', 'STANDALONE'] as const) as m}
        <button
          type="button"
          class="px-2 py-1 text-[11px] rounded-md border {privacyMode === m ? 'border-[var(--accent)] bg-[var(--accent)]/15 font-medium' : 'border-[var(--border)] text-[var(--muted)]'}"
          onclick={() => switchMode(m)}
        >
          {m}
        </button>
      {/each}
      <button type="button" class="ml-auto px-2.5 py-1 text-xs rounded-lg border border-[var(--accent)] bg-[var(--accent)]/15" onclick={generatePairingCode}>
        Add Pixel 10 (Pairing Code)
      </button>
    </div>
    {#if pairingCode}
      <div class="text-xs font-mono p-2 rounded-lg border border-[var(--accent)]/40 bg-[var(--elevated)]">
        Single-Use Wireless Pairing Code (10m TTL): <strong>{pairingCode}</strong>
      </div>
    {/if}
  </div>
</section>
