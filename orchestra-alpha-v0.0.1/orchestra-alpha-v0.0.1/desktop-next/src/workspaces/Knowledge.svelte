<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import Graph from 'graphology';
  import {
    CheckCircle2,
    Download,
    GitFork,
    Layers,
    Maximize2,
    Network,
    Pause,
    Play,
    RefreshCw,
    Search,
    ShieldAlert,
    Sparkles,
    Trash2
  } from 'lucide-svelte';
  import {
    forgeListFiles,
    getAuditLog,
    getChronicle,
    getMemoryFabricSummary,
    getVexExperiences,
    listModels,
    type ChronicleSnapshot,
    type MemoryTierStatus
  } from '../lib/services/backend';
  import {
    invokeEvictMemoryFabric,
    invokeGetVexStats,
    invokeVerifyMemoryFabric,
    invokeVexSearchFiltered,
    parseChronicleRecords,
    type AtlasProvenance,
    type ChronicleLinkRecord,
    type MemoryFabricEvictResult,
    type MemoryFabricVerifyResult,
    type MemoryScopeBreakdown,
    type VexExperienceDetailed,
    type VexStatsReport
  } from '../lib/types/memory';
  import { appStore } from '../lib/stores/app.svelte';
  import WikiDefuddlePanel from '../lib/components/WikiDefuddlePanel.svelte';
  import NeuralKnowledgePanel from '../lib/components/NeuralKnowledgePanel.svelte';

  let mode = $state<'neural' | 'graph' | 'chronicle' | 'wiki'>('neural');
  let chronicleView = $state<'cards' | 'raw'>('cards');

  // VEX Knowledge state
  let vexList = $state<VexExperienceDetailed[]>([]);
  let vexQuery = $state('');
  let vexOutcome = $state('all');
  let vexModel = $state('all');
  let vexProject = $state('');
  let vexLimit = $state(25);
  let vexSearching = $state(false);
  let vexError = $state<string | null>(null);
  let vexStats = $state<VexStatsReport | null>(null);

  // Memory Fabric & Chronicle state
  let memoryTiers = $state<MemoryTierStatus[]>([]);
  let memoryVerify = $state<MemoryFabricVerifyResult | null>(null);
  let memoryEvict = $state<MemoryFabricEvictResult | null>(null);
  let memoryBusy = $state(false);
  let scopeBreakdown = $state<MemoryScopeBreakdown>({});
  let chronicle = $state<ChronicleSnapshot>({ available: false, decisions: '', completed: '' });
  let chronicleSearch = $state('');
  let forgeFiles = $state<string[]>([]);

  // Atlas Graphology Canvas2D state
  let canvasEl = $state<HTMLCanvasElement | null>(null);
  let graph: Graph | null = null;
  let search = $state('');
  let categoryFilter = $state('all');
  let relationFilter = $state('all');
  let provenanceFilter = $state<'all' | AtlasProvenance>('all');
  let layoutMode = $state<'hierarchical' | 'force'>('hierarchical');
  let maxNodes = $state(24);
  let physicsRunning = $state(false);
  let physicsStatus = $state<'idle' | 'running' | 'settled' | 'paused_hidden'>('idle');
  let zoom = $state(1);
  let panX = $state(0);
  let panY = $state(0);
  let liveObservedCount = $state(0);
  let totalGraphNodes = $state(0);
  let visibleNodeCount = $state(0);
  let hoveredId = $state<string | null>(null);
  let selected = $state<{
    id: string;
    label: string;
    category: string;
    provenance: AtlasProvenance;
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
  let physicsRaf: number | null = null;
  let physicsTicks = 0;
  const MAX_PHYSICS_TICKS = 180;
  const SETTLE_EPSILON = 0.0025;

  let cachedAuditCount = 0;
  let cachedLatestAudit = '';
  let cachedModels: Array<{ name: string; sizeBytes: number }> = [];

  const realNodes: Array<{
    id: string;
    label: string;
    category: string;
    provenance: AtlasProvenance;
    tier: number;
    x: number;
    y: number;
    color: string;
    detail: string;
  }> = [
    { id: 'app', label: 'Desktop Next (Tauri + Svelte)', category: 'ui', provenance: 'confirmed', tier: 0, x: 0, y: 1.85, color: '#e7e9ee', detail: 'Typed IPC shell with DOMPurify & CSP' },
    { id: 'governor', label: 'Intelligence Governor', category: 'core', provenance: 'confirmed', tier: 1, x: -0.9, y: 0.4, color: '#a78bfa', detail: 'Hardware-aware task routing & deterministic admission' },
    { id: 'studio', label: 'Workflow Studio (v2.1)', category: 'automation', provenance: 'confirmed', tier: 1, x: 1.2, y: 0.4, color: '#c4b5fd', detail: 'Zero-LLM typed branching DAG executor' },
    { id: 'shield', label: 'Shield Policy Engine', category: 'security', provenance: 'confirmed', tier: 2, x: -2.2, y: -0.9, color: '#fbbf24', detail: 'Default-deny authorization & SHA-256 audit chain' },
    { id: 'vex', label: 'VEX Experience Store', category: 'memory', provenance: 'confirmed', tier: 2, x: -0.7, y: -0.9, color: '#60a5fa', detail: 'SQLite FTS5 verified experience provenance' },
    { id: 'ollama', label: 'Ollama Adapter', category: 'backend', provenance: 'observed', tier: 2, x: 0.8, y: -0.9, color: '#34d399', detail: 'Loopback-only local inference adapter' },
    { id: 'aie', label: 'AIE Memory Planner', category: 'compute', provenance: 'simulated', tier: 2, x: 2.3, y: -0.9, color: '#f472b6', detail: 'Discrete vs unified memory placement (simulated)' }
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

  const relationTypes = ['all', ...Array.from(new Set(realEdges.map(([, , r]) => r))), 'hosts_model', 'recorded_audit', 'conversation', 'verified_record', 'chronicle_link'];

  const availableVexModels = $derived(
    Array.from(new Set(vexList.map((v) => v.model).filter(Boolean)))
  );

  const chronicleRecords = $derived.by<ChronicleLinkRecord[]>(() => {
    const nodeIds = graph ? graph.nodes() : realNodes.map((n) => n.id);
    const all = parseChronicleRecords(chronicle, forgeFiles, nodeIds);
    const q = chronicleSearch.trim().toLowerCase();
    if (!q) return all;
    return all.filter(
      (r) =>
        r.title.toLowerCase().includes(q) ||
        r.summary.toLowerCase().includes(q) ||
        r.forgeFiles.some((f) => f.toLowerCase().includes(q)) ||
        r.atlasNodeIds.some((n) => n.toLowerCase().includes(q))
    );
  });

  async function runVexSearch() {
    vexSearching = true;
    vexError = null;
    try {
      vexList = await invokeVexSearchFiltered({
        query: vexQuery,
        outcome: vexOutcome,
        model: vexModel,
        projectId: vexProject,
        limit: vexLimit
      });
    } catch (e) {
      vexList = [];
      vexError = e instanceof Error ? e.message : String(e);
    } finally {
      vexSearching = false;
    }
  }

  async function refreshVexStats() {
    vexStats = await invokeGetVexStats();
  }

  async function handleVerifyMemory() {
    memoryBusy = true;
    try {
      memoryVerify = await invokeVerifyMemoryFabric();
      memoryTiers = await getMemoryFabricSummary().catch(() => memoryTiers);
    } finally {
      memoryBusy = false;
    }
  }

  async function handleEvictMemory() {
    memoryBusy = true;
    try {
      memoryEvict = await invokeEvictMemoryFabric();
      memoryTiers = await getMemoryFabricSummary().catch(() => memoryTiers);
    } finally {
      memoryBusy = false;
    }
  }

  function buildGraph() {
    const g = new Graph();
    for (const n of realNodes) {
      g.addNode(n.id, {
        label: n.label,
        x: n.x,
        y: n.y,
        tier: n.tier,
        size: n.id === 'governor' ? 19 : 14,
        color: n.color,
        category: n.category,
        provenance: n.provenance,
        detail: n.detail
      });
    }
    for (const [s, t, lbl] of realEdges) {
      g.addEdge(s, t, { label: lbl, rel: lbl, size: 1.75, color: '#454b5e' });
    }
    totalGraphNodes = g.order;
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
    if (!graph || !graph.hasNode(id)) return false;
    const data = graph.getNodeAttributes(id);
    const q = search.trim().toLowerCase();
    const catOk = categoryFilter === 'all' || data.category === categoryFilter;
    const provOk = provenanceFilter === 'all' || data.provenance === provenanceFilter;
    const qOk =
      !q ||
      String(data.label).toLowerCase().includes(q) ||
      String(data.detail ?? '').toLowerCase().includes(q);
    const neighborOk = !selected || id === selected.id || graph.areNeighbors(id, selected.id);
    return catOk && provOk && qOk && neighborOk;
  }

  function provenanceColor(prov: AtlasProvenance): string {
    switch (prov) {
      case 'confirmed':
        return '#34d399';
      case 'observed':
        return '#60a5fa';
      case 'extracted':
        return '#a78bfa';
      case 'simulated':
        return '#f472b6';
    }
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

    ctx.fillStyle = getComputedStyle(document.documentElement).getPropertyValue('--bg').trim() || '#0b0c0f';
    ctx.fillRect(0, 0, width, height);
    ctx.fillStyle = 'rgba(148, 163, 184, 0.12)';
    const step = 28;
    for (let x = ((panX % step) + step) % step; x < width; x += step) {
      for (let y = ((panY % step) + step) % step; y < height; y += step) {
        ctx.fillRect(x, y, 1.5, 1.5);
      }
    }

    const activeIds = new Set<string>();
    graph.forEachNode((id) => {
      if (isNodeActive(id)) activeIds.add(id);
    });
    visibleNodeCount = activeIds.size;
    totalGraphNodes = graph.order;

    const isDense = activeIds.size > 14 || zoom < 0.72;

    // Draw edges with arrowheads & adaptive labels
    graph.forEachEdge((_edge, eAttrs, src, tgt) => {
      const rel = String(eAttrs.rel ?? eAttrs.label);
      if (relationFilter !== 'all' && rel !== relationFilter) return;

      const sAttr = graph!.getNodeAttributes(src);
      const tAttr = graph!.getNodeAttributes(tgt);
      const [sx, sy] = graphToScreen(Number(sAttr.x), Number(sAttr.y));
      const [tx, ty] = graphToScreen(Number(tAttr.x), Number(tAttr.y));
      const srcVis = activeIds.has(src);
      const tgtVis = activeIds.has(tgt);
      const focusedEdge = Boolean(selected && (src === selected.id || tgt === selected.id));
      const active = (!selected || focusedEdge) && (srcVis || tgtVis);

      const angle = Math.atan2(ty - sy, tx - sx);
      const tr = Number(tAttr.size) * Math.min(1.25, Math.max(0.8, zoom)) + 4;
      const ax = tx - Math.cos(angle) * tr;
      const ay = ty - Math.sin(angle) * tr;

      ctx.beginPath();
      ctx.moveTo(sx, sy);
      ctx.lineTo(ax, ay);
      ctx.strokeStyle = focusedEdge ? '#a78bfa' : active ? '#4b5267' : '#1e222d';
      ctx.lineWidth = focusedEdge ? 2.4 : 1.5;
      ctx.stroke();

      const head = 6.5;
      ctx.beginPath();
      ctx.moveTo(ax, ay);
      ctx.lineTo(ax - head * Math.cos(angle - 0.42), ay - head * Math.sin(angle - 0.42));
      ctx.lineTo(ax - head * Math.cos(angle + 0.42), ay - head * Math.sin(angle + 0.42));
      ctx.closePath();
      ctx.fillStyle = ctx.strokeStyle;
      ctx.fill();

      if (active && (!isDense || focusedEdge)) {
        const mx = (sx + tx) / 2;
        const my = (sy + ty) / 2;
        ctx.font = '10.5px "JetBrains Mono", monospace';
        ctx.fillStyle = focusedEdge ? '#c4b5fd' : '#6f7789';
        ctx.textAlign = 'center';
        ctx.fillText(rel, mx, my - 5);
      }
    });

    // Draw nodes
    const textColor = getComputedStyle(document.documentElement).getPropertyValue('--text').trim() || '#f1f2f5';
    graph.forEachNode((id, attrs) => {
      const [sx, sy] = graphToScreen(Number(attrs.x), Number(attrs.y));
      const r = Number(attrs.size) * Math.min(1.25, Math.max(0.8, zoom));
      const active = activeIds.has(id);
      const isSel = selected?.id === id;
      const isHov = hoveredId === id;

      if (isSel || isHov) {
        ctx.beginPath();
        ctx.arc(sx, sy, r + 7, 0, Math.PI * 2);
        ctx.fillStyle = isSel ? 'rgba(167, 139, 250, 0.28)' : 'rgba(167, 139, 250, 0.14)';
        ctx.fill();
      }

      ctx.beginPath();
      ctx.arc(sx, sy, r, 0, Math.PI * 2);
      ctx.fillStyle = active ? String(attrs.color) : '#252936';
      ctx.fill();
      ctx.lineWidth = isSel ? 2.5 : 1.5;
      ctx.strokeStyle = isSel ? '#f1f2f5' : '#0b0c0f';
      ctx.stroke();

      // Provenance ring dot on top-right of active nodes
      if (active) {
        const prov = (attrs.provenance as AtlasProvenance) || 'confirmed';
        ctx.beginPath();
        ctx.arc(sx + r * 0.72, sy - r * 0.72, 3.2, 0, Math.PI * 2);
        ctx.fillStyle = provenanceColor(prov);
        ctx.fill();
      }

      if (active && (!isDense || isSel || isHov || Number(attrs.size) >= 13)) {
        ctx.font = isSel ? '600 12px Inter, system-ui, sans-serif' : '500 11.5px Inter, system-ui, sans-serif';
        ctx.textAlign = 'center';
        const rawLbl = String(attrs.label);
        const lbl = isDense && !isSel && rawLbl.length > 20 ? `${rawLbl.slice(0, 18)}…` : rawLbl;
        const tw = ctx.measureText(lbl).width;
        ctx.fillStyle = 'rgba(11, 12, 15, 0.8)';
        ctx.beginPath();
        ctx.roundRect(sx - tw / 2 - 6, sy + r + 5, tw + 12, 19, 5);
        ctx.fill();
        ctx.fillStyle = textColor;
        ctx.fillText(lbl, sx, sy + r + 18);
      }
    });
  }

  function applyHierarchicalLayout() {
    stopPhysics('idle');
    if (!graph) return;
    const tiers = new Map<number, string[]>();
    graph.forEachNode((id, attrs) => {
      const t = typeof attrs.tier === 'number' ? attrs.tier : 3;
      const arr = tiers.get(t) ?? [];
      arr.push(id);
      tiers.set(t, arr);
    });
    const sortedTiers = Array.from(tiers.keys()).sort((a, b) => a - b);
    const totalTiers = Math.max(1, sortedTiers.length - 1);
    sortedTiers.forEach((tierNum, rowIdx) => {
      const ids = tiers.get(tierNum) ?? [];
      const y = 1.9 - (rowIdx / totalTiers) * 3.8;
      const span = Math.max(2.4, ids.length * 1.15);
      ids.forEach((id, colIdx) => {
        const x = ids.length === 1 ? 0 : -span / 2 + (colIdx / (ids.length - 1)) * span;
        graph!.setNodeAttribute(id, 'x', x);
        graph!.setNodeAttribute(id, 'y', y);
      });
    });
    fitView();
  }

  function stepForcePhysics(): number {
    if (!graph) return 0;
    const ids = graph.nodes();
    if (ids.length === 0) return 0;
    const k = 1.55;
    const disp = new Map<string, { dx: number; dy: number }>();
    for (const id of ids) disp.set(id, { dx: 0, dy: 0 });

    // Repulsion + gentle gravity toward origin so disconnected components never drift away.
    for (let i = 0; i < ids.length; i++) {
      const a = ids[i];
      const ax = Number(graph.getNodeAttribute(a, 'x'));
      const ay = Number(graph.getNodeAttribute(a, 'y'));
      disp.get(a)!.dx -= ax * 0.08;
      disp.get(a)!.dy -= ay * 0.08;
      for (let j = i + 1; j < ids.length; j++) {
        const b = ids[j];
        const dx = ax - Number(graph.getNodeAttribute(b, 'x'));
        const dy = ay - Number(graph.getNodeAttribute(b, 'y'));
        const dist = Math.max(0.08, Math.hypot(dx, dy));
        const f = (k * k) / dist;
        disp.get(a)!.dx += (dx / dist) * f * 0.14;
        disp.get(a)!.dy += (dy / dist) * f * 0.14;
        disp.get(b)!.dx -= (dx / dist) * f * 0.14;
        disp.get(b)!.dy -= (dy / dist) * f * 0.14;
      }
    }

    graph.forEachEdge((_e, _a, src, tgt) => {
      const dx = Number(graph!.getNodeAttribute(src, 'x')) - Number(graph!.getNodeAttribute(tgt, 'x'));
      const dy = Number(graph!.getNodeAttribute(src, 'y')) - Number(graph!.getNodeAttribute(tgt, 'y'));
      const dist = Math.max(0.08, Math.hypot(dx, dy));
      const f = ((dist * dist) / k) * 0.12;
      disp.get(src)!.dx -= (dx / dist) * f;
      disp.get(src)!.dy -= (dy / dist) * f;
      disp.get(tgt)!.dx += (dx / dist) * f;
      disp.get(tgt)!.dy += (dy / dist) * f;
    });

    const cooling = Math.max(0.02, 0.22 * (1 - physicsTicks / MAX_PHYSICS_TICKS));
    let maxStep = 0;
    for (const id of ids) {
      if (id === draggedNode) continue;
      const d = disp.get(id)!;
      const len = Math.hypot(d.dx, d.dy);
      if (len > 0.0001) {
        const stepLen = Math.min(len, cooling);
        maxStep = Math.max(maxStep, stepLen);
        graph.setNodeAttribute(id, 'x', Number(graph.getNodeAttribute(id, 'x')) + (d.dx / len) * stepLen);
        graph.setNodeAttribute(id, 'y', Number(graph.getNodeAttribute(id, 'y')) + (d.dy / len) * stepLen);
      }
    }
    return maxStep;
  }

  function stopPhysics(nextStatus: 'idle' | 'settled' | 'paused_hidden') {
    if (physicsRaf !== null) {
      cancelAnimationFrame(physicsRaf);
      physicsRaf = null;
    }
    physicsRunning = false;
    physicsStatus = nextStatus;
  }

  function startBoundedForcePhysics() {
    stopPhysics('idle');
    if (!graph) return;
    physicsTicks = 0;
    const prefersReduced =
      typeof window !== 'undefined' &&
      window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;

    if (prefersReduced) {
      for (let i = 0; i < 60; i++) {
        physicsTicks++;
        if (stepForcePhysics() < SETTLE_EPSILON) break;
      }
      physicsStatus = 'settled';
      draw();
      return;
    }

    if (typeof document !== 'undefined' && document.hidden) {
      physicsStatus = 'paused_hidden';
      return;
    }

    physicsRunning = true;
    physicsStatus = 'running';
    const tick = () => {
      if (!physicsRunning || mode !== 'graph' || (typeof document !== 'undefined' && document.hidden)) {
        stopPhysics(typeof document !== 'undefined' && document.hidden ? 'paused_hidden' : 'idle');
        return;
      }
      physicsTicks++;
      const maxStep = stepForcePhysics();
      draw();
      if (maxStep < SETTLE_EPSILON || physicsTicks >= MAX_PHYSICS_TICKS) {
        stopPhysics('settled');
        return;
      }
      physicsRaf = requestAnimationFrame(tick);
    };
    physicsRaf = requestAnimationFrame(tick);
  }

  function setLayout(next: 'hierarchical' | 'force') {
    layoutMode = next;
    if (next === 'hierarchical') {
      applyHierarchicalLayout();
    } else {
      startBoundedForcePhysics();
    }
  }

  function expandNeighborsFor(targetId: string) {
    if (!graph || !graph.hasNode(targetId)) return;
    let added = 0;
    const addBoundedNode = (
      id: string,
      attrs: {
        label: string;
        category: string;
        provenance: AtlasProvenance;
        tier: number;
        color: string;
        detail: string;
      },
      edgeFrom: string,
      rel: string
    ) => {
      if (graph!.order >= maxNodes) return false;
      if (graph!.hasNode(id)) return false;
      const baseX = Number(graph!.getNodeAttribute(edgeFrom, 'x') ?? 0);
      const baseY = Number(graph!.getNodeAttribute(edgeFrom, 'y') ?? 0);
      const angle = (graph!.order * 0.85) % (Math.PI * 2);
      graph!.addNode(id, {
        ...attrs,
        x: baseX + Math.cos(angle) * 1.15,
        y: baseY + Math.sin(angle) * 0.95,
        size: 10.5
      });
      graph!.addEdge(edgeFrom, id, { label: rel, rel, size: 1.4, color: attrs.color });
      added++;
      return true;
    };

    if (targetId === 'vex') {
      for (const v of vexList) {
        if (graph.order >= maxNodes) break;
        addBoundedNode(
          `vex-${v.id}`,
          {
            label: `#${v.id} ${v.task.slice(0, 26)}`,
            category: 'memory',
            provenance: 'extracted',
            tier: 3,
            color: '#60a5fa',
            detail: `${v.outcome} · verifier=${v.verifier || 'none'} · rev ${v.revision ?? 1}`
          },
          'vex',
          'verified_record'
        );
      }
    } else if (targetId === 'ollama') {
      cachedModels.forEach((m, idx) => {
        addBoundedNode(
          `model-${idx}`,
          {
            label: `${m.name} (${(m.sizeBytes / 1e6).toFixed(0)} MB)`,
            category: 'backend',
            provenance: 'observed',
            tier: 3,
            color: '#34d399',
            detail: `Observed installed model (${m.sizeBytes} bytes)`
          },
          'ollama',
          'hosts_model'
        );
      });
    } else if (targetId === 'shield' && cachedAuditCount > 0) {
      addBoundedNode(
        'audit-chain',
        {
          label: `Audit Chain (${cachedAuditCount})`,
          category: 'security',
          provenance: 'observed',
          tier: 3,
          color: '#fbbf24',
          detail: `Observed shield-audit.jsonl · latest: ${cachedLatestAudit}`
        },
        'shield',
        'recorded_audit'
      );
    } else if (targetId === 'app') {
      appStore.conversations.slice(0, 4).forEach((conv, idx) => {
        addBoundedNode(
          `conv-${idx}`,
          {
            label: `${conv.title} (${conv.messages.length} msg)`,
            category: 'ui',
            provenance: 'observed',
            tier: 3,
            color: '#c4b5fd',
            detail: `Session conversation updated ${conv.updatedAt.slice(0, 19)}`
          },
          'app',
          'conversation'
        );
      });
    } else {
      // Link relevant Chronicle/Forge files up to maxNodes
      chronicleRecords.slice(0, 3).forEach((rec) => {
        if (rec.atlasNodeIds.includes(targetId)) {
          addBoundedNode(
            `chron-${rec.id}`,
            {
              label: rec.title.slice(0, 26),
              category: 'core',
              provenance: 'extracted',
              tier: 3,
              color: '#a78bfa',
              detail: rec.summary
            },
            targetId,
            'chronicle_link'
          );
        }
      });
    }

    if (added > 0) {
      liveObservedCount += added;
      if (layoutMode === 'hierarchical') applyHierarchicalLayout();
      else startBoundedForcePhysics();
    } else {
      draw();
    }
  }

  function findNodeAt(sx: number, sy: number): string | null {
    if (!graph) return null;
    let found: string | null = null;
    graph.forEachNode((id, attrs) => {
      const [nx, ny] = graphToScreen(Number(attrs.x), Number(attrs.y));
      const r = Number(attrs.size) * Math.min(1.25, Math.max(0.8, zoom)) + 6;
      if (Math.hypot(sx - nx, sy - ny) <= r) found = id;
    });
    return found;
  }

  function selectNode(nodeId: string) {
    if (!graph || !graph.hasNode(nodeId)) return;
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
      provenance: (attrs.provenance as AtlasProvenance) || 'confirmed',
      detail: String(attrs.detail),
      incoming,
      outgoing
    };
  }

  function jumpToAtlasNode(nodeId: string) {
    mode = 'graph';
    selectNode(nodeId);
    draw();
  }

  function resetFilters() {
    search = '';
    categoryFilter = 'all';
    relationFilter = 'all';
    provenanceFilter = 'all';
    selected = null;
    draw();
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

  function fitView() {
    zoom = 1;
    panX = 0;
    panY = 0;
    draw();
  }

  function exportGraph() {
    if (!graph) return;
    const blob = new Blob([JSON.stringify(graph.export(), null, 2)], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = 'orchestra-atlas-graph.json';
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }

  function handleVisibilityChange() {
    if (typeof document !== 'undefined' && document.hidden && physicsRunning) {
      stopPhysics('paused_hidden');
    }
  }

  onMount(() => {
    graph = buildGraph();
    if (typeof document !== 'undefined') {
      document.addEventListener('visibilitychange', handleVisibilityChange);
    }

    if (canvasEl) {
      applyHierarchicalLayout();
    }

    Promise.all([
      listModels().catch(() => []),
      getAuditLog().catch(() => []),
      getVexExperiences().catch(() => []),
      getChronicle().catch(() => ({ available: false, decisions: '', completed: '' })),
      getMemoryFabricSummary().catch(() => []),
      forgeListFiles().catch(() => []),
      invokeGetVexStats()
    ]).then(([models, audits, vexRows, chron, tiers, files, statsRes]) => {
      cachedModels = models;
      cachedAuditCount = audits.length;
      cachedLatestAudit = audits[0] ? `${audits[0].action} (${audits[0].effect})` : '';
      vexList = vexRows.map((r) => {
        const raw = r as unknown as Record<string, unknown>;
        const supersedesRaw = r.supersedesId ?? raw.supersedes_id ?? null;
        return {
          ...r,
          status: r.status ?? (typeof raw.status === 'string' ? raw.status : 'active'),
          statusReason:
            r.statusReason ??
            (typeof raw.status_reason === 'string' ? raw.status_reason : undefined),
          projectId:
            r.projectId !== undefined
              ? r.projectId
              : typeof raw.project_id === 'string'
                ? raw.project_id
                : null,
          entryHash:
            r.entryHash ?? (typeof raw.entry_hash === 'string' ? raw.entry_hash : undefined),
          prevHash:
            r.prevHash ?? (typeof raw.prev_hash === 'string' ? raw.prev_hash : undefined),
          supersedesId: supersedesRaw as number | string | null,
          revision: r.revision ?? (typeof raw.revision === 'number' ? raw.revision : 1)
        };
      });
      chronicle = chron;
      memoryTiers = tiers;
      forgeFiles = files;
      vexStats = statsRes;

      // Extract scope breakdown if attached in L3 summary detail or metadata
      const l3 = tiers.find((t) => t.tier === 'L3');
      if (l3 && l3.bytesUsed !== null) {
        scopeBreakdown = {
          default: { entries: vexRows.length, bytes: l3.bytesUsed }
        };
      }

      if (!graph) return;
      if (vexRows.length > 0 && graph.hasNode('vex')) {
        graph.setNodeAttribute(
          'vex',
          'detail',
          `SQLite FTS5 verified experience store (${vexRows.length} observed records)`
        );
      }

      let added = 0;
      models.slice(0, 3).forEach((m, idx) => {
        if (graph!.order >= maxNodes) return;
        const nid = `model-${idx}`;
        if (!graph!.hasNode(nid)) {
          graph!.addNode(nid, {
            label: `${m.name} (${(m.sizeBytes / 1e6).toFixed(0)} MB)`,
            x: 2.8,
            y: -1.7 + idx * 0.75,
            tier: 3,
            size: 11,
            color: '#34d399',
            category: 'backend',
            provenance: 'observed',
            detail: `Observed installed model via loopback Ollama API (${m.sizeBytes} bytes)`
          });
          graph!.addEdge('ollama', nid, { label: 'hosts_model', rel: 'hosts_model', size: 1.5, color: '#34d399' });
          added++;
        }
      });
      if (audits.length > 0 && graph.order < maxNodes && !graph.hasNode('audit-chain')) {
        graph.addNode('audit-chain', {
          label: `Audit Chain (${audits.length} events)`,
          x: -2.8,
          y: -1.8,
          tier: 3,
          size: 11,
          color: '#fbbf24',
          category: 'security',
          provenance: 'observed',
          detail: `Observed shield-audit.jsonl · latest: ${cachedLatestAudit}`
        });
        graph.addEdge('shield', 'audit-chain', { label: 'recorded_audit', rel: 'recorded_audit', size: 1.5, color: '#fbbf24' });
        added++;
      }
      liveObservedCount = added;
      if (added > 0) {
        if (layoutMode === 'hierarchical') applyHierarchicalLayout();
        else draw();
      }
    });
  });

  $effect(() => {
    // Task 8: Re-bind ResizeObserver whenever mode switches back to 'graph' and canvasEl recreates.
    const el = canvasEl;
    if (mode !== 'graph' || !el) {
      resizeObs?.disconnect();
      resizeObs = null;
      return;
    }
    const parent = el.parentElement;
    if (parent) {
      width = Math.max(320, parent.clientWidth || 800);
      height = Math.max(240, parent.clientHeight || 560);
      const obs = new ResizeObserver((entries) => {
        for (const entry of entries) {
          width = Math.max(320, entry.contentRect.width);
          height = Math.max(240, entry.contentRect.height);
          draw();
        }
      });
      obs.observe(parent);
      resizeObs = obs;
      draw();
      return () => {
        obs.disconnect();
        if (resizeObs === obs) resizeObs = null;
      };
    }
  });

  $effect(() => {
    void mode;
    void canvasEl;
    void search;
    void categoryFilter;
    void relationFilter;
    void provenanceFilter;
    void selected;
    draw();
  });

  onDestroy(() => {
    stopPhysics('idle');
    if (typeof document !== 'undefined') {
      document.removeEventListener('visibilitychange', handleVisibilityChange);
    }
    resizeObs?.disconnect();
    resizeObs = null;
    graph = null;
  });
</script>

<div class="flex flex-1 min-h-0 overflow-hidden">
  <div class="flex-1 min-w-0 flex flex-col overflow-hidden">
    <div class="min-h-12 shrink-0 flex items-center justify-between px-4 py-2 border-b border-[var(--border)] bg-[var(--surface)] gap-2 flex-wrap">
      <div class="flex items-center gap-2 flex-wrap">
        <span class="text-[14px] font-semibold">Atlas & Chronicle</span>
        <div class="flex rounded-lg border border-[var(--border)] bg-[var(--bg)] p-0.5 text-[11.5px]">
          <button
            type="button"
            data-testid="atlas-neural-tab"
            onclick={() => (mode = 'neural')}
            class="px-2.5 h-6 rounded-md cursor-pointer {mode === 'neural' ? 'bg-[var(--accent-soft)] text-[var(--accent)] font-medium' : 'text-[var(--text-secondary)]'}"
          >
            Neural 3D
          </button>
          <button
            type="button"
            onclick={() => (mode = 'graph')}
            class="px-2.5 h-6 rounded-md cursor-pointer {mode === 'graph' ? 'bg-[var(--accent-soft)] text-[var(--accent)]' : 'text-[var(--text-secondary)]'}"
          >
            Atlas 2D
          </button>
          <button
            type="button"
            data-testid="atlas-chronicle-tab"
            onclick={() => (mode = 'chronicle')}
            class="px-2.5 h-6 rounded-md cursor-pointer {mode === 'chronicle' ? 'bg-[var(--accent-soft)] text-[var(--accent)]' : 'text-[var(--text-secondary)]'}"
          >
            VEX & Chronicle
          </button>
          <button
            type="button"
            data-testid="atlas-wiki-tab"
            onclick={() => (mode = 'wiki')}
            class="px-2.5 h-6 rounded-md cursor-pointer {mode === 'wiki' ? 'bg-[var(--accent-soft)] text-[var(--accent)]' : 'text-[var(--text-secondary)]'}"
          >
            Wiki & Defuddle
          </button>
        </div>
        <span class="text-[11px] px-2 py-0.5 rounded bg-[var(--elevated)] border border-[var(--border)] text-[var(--text-muted)] mono">
          {visibleNodeCount}/{totalGraphNodes} nodes{liveObservedCount > 0 ? ` · +${liveObservedCount} live` : ''}
        </span>
      </div>

      {#if mode === 'graph'}
        <div class="flex items-center gap-1.5 flex-wrap">
          <div class="flex items-center gap-1.5 h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)]">
            <Search class="w-3.5 h-3.5 text-[var(--text-muted)]" />
            <input
              bind:value={search}
              data-testid="atlas-search"
              placeholder="Search nodes..."
              class="w-[128px] bg-transparent text-[12px] focus:outline-none"
            />
          </div>
          <select
            bind:value={categoryFilter}
            data-testid="atlas-category"
            class="h-8 px-2 rounded-lg border border-[var(--border)] text-[12px]"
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
            class="h-8 px-2 rounded-lg border border-[var(--border)] text-[12px]"
            aria-label="Relationship filter"
          >
            {#each relationTypes as rt}
              <option value={rt}>{rt === 'all' ? 'All edges' : rt}</option>
            {/each}
          </select>
          <select
            bind:value={provenanceFilter}
            data-testid="atlas-provenance-filter"
            class="h-8 px-2 rounded-lg border border-[var(--border)] text-[12px]"
            aria-label="Provenance filter"
          >
            <option value="all">All provenance</option>
            <option value="confirmed">confirmed</option>
            <option value="observed">observed</option>
            <option value="extracted">extracted</option>
            <option value="simulated">simulated</option>
          </select>
          <div class="flex rounded-lg border border-[var(--border)] bg-[var(--bg)] p-0.5 text-[11.5px]">
            <button
              type="button"
              data-testid="atlas-layout-hierarchical"
              onclick={() => setLayout('hierarchical')}
              class="px-2 h-7 rounded flex items-center gap-1 cursor-pointer {layoutMode === 'hierarchical' ? 'bg-[var(--accent-soft)] text-[var(--accent)]' : 'text-[var(--text-secondary)]'}"
              title="Hierarchical layered layout"
            >
              <Layers class="w-3 h-3" />
              Hierarchy
            </button>
            <button
              type="button"
              data-testid="atlas-relayout"
              onclick={() => setLayout('force')}
              class="px-2 h-7 rounded flex items-center gap-1 cursor-pointer {layoutMode === 'force' ? 'bg-[var(--accent-soft)] text-[var(--accent)]' : 'text-[var(--text-secondary)]'}"
              title="Bounded force-directed layout (auto-pauses when settled)"
            >
              <Network class="w-3 h-3" />
              Force
            </button>
          </div>
          {#if layoutMode === 'force'}
            <button
              type="button"
              onclick={() => (physicsRunning ? stopPhysics('idle') : startBoundedForcePhysics())}
              class="h-8 px-2 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[11.5px] flex items-center gap-1 cursor-pointer"
              title="Pause/resume bounded physics"
            >
              {#if physicsRunning}
                <Pause class="w-3 h-3 text-[var(--warning)]" />
                Pause
              {:else}
                <Play class="w-3 h-3 text-[var(--success)]" />
                {physicsStatus === 'settled' ? 'Settled' : 'Resume'}
              {/if}
            </button>
          {/if}
          <select
            bind:value={maxNodes}
            aria-label="Max Atlas nodes"
            class="h-8 px-2 rounded-lg border border-[var(--border)] text-[11.5px] mono"
            title="Bounded neighbor expansion cap"
          >
            <option value={12}>max 12</option>
            <option value={24}>max 24</option>
            <option value={36}>max 36</option>
            <option value={48}>max 48</option>
            <option value={64}>max 64</option>
          </select>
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
            onclick={fitView}
            class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12px] flex items-center gap-1 cursor-pointer"
          >
            <Maximize2 class="w-3.5 h-3.5" />
            Fit
          </button>
        </div>
      {/if}
    </div>

    {#if mode === 'neural'}
      <div class="flex-1 min-h-0 p-4 flex flex-col overflow-hidden">
        <NeuralKnowledgePanel
          {vexList}
          {forgeFiles}
          decisionCount={chronicleRecords.length}
        />
      </div>
    {:else if mode === 'graph'}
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
        {#if visibleNodeCount === 0}
          <div class="absolute inset-0 flex items-center justify-center pointer-events-none">
            <div class="pointer-events-auto p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]/95 text-center space-y-2 shadow-lg">
              <div class="text-[13.5px] font-medium">No Atlas nodes match current filters</div>
              <button
                type="button"
                onclick={resetFilters}
                class="h-8 px-3 rounded-lg bg-[var(--accent)] text-[var(--on-accent)] text-[12px] font-medium cursor-pointer"
              >
                Reset Filters
              </button>
            </div>
          </div>
        {/if}
      </div>
    {:else if mode === 'wiki'}
      <div class="flex-1 min-h-0 overflow-y-auto bg-[var(--bg)]">
        <WikiDefuddlePanel />
      </div>
    {:else}
      <div class="flex-1 min-h-0 overflow-y-auto p-6 space-y-5 bg-[var(--bg)]">
        <div class="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 class="text-[17px] font-semibold">VEX Verified Experiences, Memory Fabric & Chronicle</h2>
            <p class="text-[12.5px] text-[var(--text-secondary)]">
              Tamper-evident SQLite FTS5 provenance, scope-isolated Memory Fabric L1–L4, and linked <span class="mono">engineering/continuum/</span> records.
            </p>
          </div>
          <input
            bind:value={chronicleSearch}
            placeholder="Filter chronicle lines..."
            class="h-8 w-[210px] px-2.5 rounded-lg border border-[var(--border)] bg-[var(--surface)] text-[12px] focus:outline-none"
          />
        </div>

        <!-- Memory Fabric L1-L4 Panel -->
        <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-3">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <div>
              <div class="text-[13.5px] font-semibold">Memory Fabric Tiers (L1–L4 Capacities, Retention & Scope Isolation)</div>
              <div class="text-[11.5px] text-[var(--text-muted)]">
                L1/L2 stay engine-owned; L3 uses SHA-256 deduplication, secret rejection on <span class="mono">put()</span>, and strict project/session scope isolation (no personal-file auto-indexing).
              </div>
            </div>
            <div class="flex items-center gap-1.5">
              <button
                type="button"
                data-testid="memory-verify-btn"
                disabled={memoryBusy}
                onclick={handleVerifyMemory}
                class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12px] flex items-center gap-1 cursor-pointer"
              >
                <CheckCircle2 class="w-3.5 h-3.5 text-[var(--success)]" />
                Verify Integrity
              </button>
              <button
                type="button"
                data-testid="memory-evict-btn"
                disabled={memoryBusy}
                onclick={handleEvictMemory}
                class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12px] flex items-center gap-1 cursor-pointer"
              >
                <Trash2 class="w-3.5 h-3.5 text-[var(--warning)]" />
                Run Eviction
              </button>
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
          {#if Object.keys(scopeBreakdown).length > 0 || memoryVerify || memoryEvict}
            <div class="flex flex-wrap items-center gap-2 pt-1 text-[11.5px] mono">
              {#each Object.entries(scopeBreakdown) as [scopeName, info]}
                <span class="px-2 py-0.5 rounded bg-[var(--bg)] border border-[var(--border)] text-[var(--text-secondary)]">
                  scope:{scopeName} ({info.entries} entries · {Math.round(info.bytes / 1024)} KiB)
                </span>
              {/each}
              {#if memoryVerify}
                <span class="px-2 py-0.5 rounded bg-[var(--bg)] border border-[var(--border)] {memoryVerify.all_valid ? 'text-[var(--success)]' : 'text-[var(--error)]'}">
                  {memoryVerify.available
                    ? `verify: ${memoryVerify.valid_entries} valid, ${memoryVerify.invalid_entries.length} invalid`
                    : memoryVerify.note}
                </span>
              {/if}
              {#if memoryEvict}
                <span class="px-2 py-0.5 rounded bg-[var(--bg)] border border-[var(--border)] text-[var(--text-secondary)]">
                  {memoryEvict.available
                    ? `evict: removed ${memoryEvict.evicted}, remaining ${memoryEvict.remaining_entries}`
                    : memoryEvict.note}
                </span>
              {/if}
            </div>
          {/if}
        </div>

        <!-- VEX Knowledge Panel -->
        <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-3">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <div class="flex items-center gap-2 flex-wrap">
              <span class="text-[13.5px] font-semibold">VEX SQLite FTS5 Experiences ({vexList.length})</span>
              {#if vexStats}
                <span
                  data-testid="vex-chain-status"
                  class="mono text-[11px] px-2 py-0.5 rounded border border-[var(--border)] bg-[var(--bg)] {vexStats.chain.valid ? 'text-[var(--success)]' : 'text-[var(--error)]'}"
                >
                  chain: {vexStats.available ? (vexStats.chain.valid ? `verified (${vexStats.total} rows · ${vexStats.journal_mode})` : `invalid: ${vexStats.chain.error ?? 'tampered'}`) : (vexStats.note ?? 'preview')}
                </span>
              {/if}
            </div>
            <button
              type="button"
              data-testid="vex-verify-btn"
              onclick={refreshVexStats}
              class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12px] flex items-center gap-1 cursor-pointer"
            >
              <RefreshCw class="w-3.5 h-3.5" />
              Verify Chain
            </button>
          </div>

          <div class="flex flex-wrap items-center gap-2">
            <input
              bind:value={vexQuery}
              data-testid="vex-fts5-search"
              onkeydown={(e) => {
                if (e.key === 'Enter') void runVexSearch();
              }}
              placeholder="SQLite FTS5 search (e.g. arithmetic)..."
              class="h-8 flex-1 min-w-[200px] px-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[12px] focus:outline-none"
            />
            <select
              bind:value={vexOutcome}
              aria-label="VEX outcome filter"
              class="h-8 px-2 rounded-lg border border-[var(--border)] text-[12px]"
            >
              <option value="all">All outcomes</option>
              <option value="verified_success">verified_success</option>
              <option value="failed">failed</option>
              <option value="unverified">unverified</option>
            </select>
            <select
              bind:value={vexModel}
              aria-label="VEX model filter"
              class="h-8 px-2 rounded-lg border border-[var(--border)] text-[12px]"
            >
              <option value="all">All models</option>
              {#each availableVexModels as m}
                <option value={m}>{m}</option>
              {/each}
            </select>
            <input
              bind:value={vexProject}
              placeholder="Project ID..."
              aria-label="VEX project filter"
              class="h-8 w-[130px] px-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[12px] focus:outline-none"
            />
            <select
              bind:value={vexLimit}
              aria-label="VEX result limit"
              class="h-8 px-2 rounded-lg border border-[var(--border)] text-[12px] mono"
            >
              <option value={25}>25</option>
              <option value={50}>50</option>
              <option value={100}>100</option>
            </select>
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

          {#if vexError}
            <div class="p-2.5 rounded-lg border border-[var(--error)]/40 bg-[var(--bg)] text-[12px] text-[var(--error)] mono flex items-center gap-2" data-testid="vex-error">
              <ShieldAlert class="w-4 h-4 shrink-0" />
              <span>VEX query failed: {vexError}</span>
            </div>
          {/if}
          {#if vexList.length === 0}
            <div class="text-[12.5px] text-[var(--text-secondary)]">
              {vexQuery.trim() || vexOutcome !== 'all' || vexModel !== 'all' || vexProject.trim()
                ? 'No VEX FTS5 matches for the current search/filter criteria.'
                : 'No SQLite vex.db entries found in this data root yet. Verified execution records appear here automatically.'}
            </div>
          {:else}
            <div class="space-y-2 text-[12px]">
              {#each vexList as v}
                <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)] space-y-1.5">
                  <div class="flex items-center justify-between gap-2 flex-wrap">
                    <div class="font-medium text-[var(--text)] truncate">#{v.id} · {v.task}</div>
                    <div class="flex items-center gap-1.5 mono text-[10.5px] shrink-0">
                      <span class="px-1.5 py-0.5 rounded bg-[var(--elevated)] text-[var(--accent)]">
                        v{v.revision ?? 1}
                      </span>
                      {#if v.supersedesId}
                        <span class="px-1.5 py-0.5 rounded bg-[var(--elevated)] text-[var(--warning)]">
                          supersedes #{v.supersedesId}
                        </span>
                      {/if}
                      <span class="px-1.5 py-0.5 rounded bg-[var(--elevated)] {v.status === 'active' ? 'text-[var(--success)]' : 'text-[var(--warning)]'}">
                        {v.status ?? 'active'}
                      </span>
                      <span class="px-1.5 py-0.5 rounded bg-[var(--elevated)] text-[var(--text-secondary)]">
                        {v.model} · {v.outcome}
                      </span>
                    </div>
                  </div>
                  <div class="mono text-[10.5px] text-[var(--text-muted)] flex flex-wrap gap-3">
                    <span>verifier: {v.verifier || 'none'}</span>
                    {#if v.projectId}<span>project: {v.projectId}</span>{/if}
                    {#if v.entryHash}<span>hash: {v.entryHash.slice(0, 12)}…</span>{/if}
                    <span>{v.createdAt}</span>
                  </div>
                </div>
              {/each}
            </div>
          {/if}
        </div>

        <!-- Structured Chronicle Records Linked to Forge, Atlas & Memory Fabric -->
        <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-3">
          <div class="flex items-center justify-between gap-2 flex-wrap">
            <div>
              <div class="text-[13.5px] font-semibold">Structured Chronicle Records ({chronicleRecords.length})</div>
              <div class="text-[11.5px] text-[var(--text-muted)]">
                Decisions and verified checkpoints cross-linked to Forge files, Atlas nodes, and Memory Fabric tiers.
              </div>
            </div>
            <div class="flex rounded-lg border border-[var(--border)] bg-[var(--bg)] p-0.5 text-[11.5px]">
              <button
                type="button"
                onclick={() => (chronicleView = 'cards')}
                class="px-2.5 h-6 rounded-md cursor-pointer {chronicleView === 'cards' ? 'bg-[var(--accent-soft)] text-[var(--accent)]' : 'text-[var(--text-secondary)]'}"
              >
                Linked Cards
              </button>
              <button
                type="button"
                onclick={() => (chronicleView = 'raw')}
                class="px-2.5 h-6 rounded-md cursor-pointer {chronicleView === 'raw' ? 'bg-[var(--accent-soft)] text-[var(--accent)]' : 'text-[var(--text-secondary)]'}"
              >
                Raw Chronicle
              </button>
            </div>
          </div>

          {#if !chronicle.available}
            <div class="text-[12.5px] text-[var(--text-muted)]">
              Attach ORCHESTRA_WORKSPACE_ROOT to load linked Chronicle decisions and verified checkpoints.
            </div>
          {:else if chronicleView === 'cards'}
            <div class="grid grid-cols-1 lg:grid-cols-2 gap-2.5">
              {#each chronicleRecords as rec}
                <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)] space-y-2">
                  <div class="flex items-center justify-between gap-2">
                    <span class="text-[12.5px] font-medium truncate">{rec.title}</span>
                    <span class="mono text-[10px] px-1.5 py-0.5 rounded bg-[var(--elevated)] text-[var(--accent)] shrink-0">
                      {rec.section}
                    </span>
                  </div>
                  <div class="text-[11.5px] text-[var(--text-secondary)] leading-relaxed">{rec.summary}</div>
                  <div class="flex flex-wrap gap-1.5 text-[10.5px] mono">
                    {#each rec.atlasNodeIds as nid}
                      <button
                        type="button"
                        onclick={() => jumpToAtlasNode(nid)}
                        class="px-1.5 py-0.5 rounded bg-[var(--accent-soft)] text-[var(--accent)] hover:underline cursor-pointer"
                      >
                        atlas:{nid}
                      </button>
                    {/each}
                    {#each rec.memoryTiers as tier}
                      <span class="px-1.5 py-0.5 rounded bg-[var(--elevated)] text-[var(--success)]">
                        fabric:{tier}
                      </span>
                    {/each}
                    {#each rec.forgeFiles as fp}
                      <span class="px-1.5 py-0.5 rounded bg-[var(--elevated)] text-[var(--text-muted)] truncate max-w-[220px]">
                        forge:{fp}
                      </span>
                    {/each}
                  </div>
                </div>
              {/each}
            </div>
          {:else}
            <div class="grid grid-cols-1 lg:grid-cols-2 gap-4">
              <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)] space-y-1.5">
                <div class="text-[12.5px] font-semibold">Architecture Decisions</div>
                <pre class="mono text-[11.5px] text-[var(--text-secondary)] whitespace-pre-wrap leading-relaxed">{chronicle.decisions
                  .split('\n')
                  .filter((l) => !chronicleSearch.trim() || l.toLowerCase().includes(chronicleSearch.trim().toLowerCase()))
                  .join('\n')}</pre>
              </div>
              <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)] space-y-1.5">
                <div class="text-[12.5px] font-semibold">Verified Checkpoints</div>
                <pre class="mono text-[11.5px] text-[var(--text-secondary)] whitespace-pre-wrap leading-relaxed">{chronicle.completed
                  .split('\n')
                  .filter((l) => !chronicleSearch.trim() || l.toLowerCase().includes(chronicleSearch.trim().toLowerCase()))
                  .join('\n')}</pre>
              </div>
            </div>
          {/if}
        </div>
      </div>
    {/if}
  </div>

  <aside class="w-[292px] shrink-0 border-l border-[var(--border)] bg-[var(--sidebar)] p-4 overflow-y-auto">
    <div class="text-[12px] font-semibold uppercase tracking-wider text-[var(--text-muted)] mb-3">
      Node & Relationship Inspector
    </div>
    {#if selected}
      <div class="space-y-3.5">
        <div>
          <div class="text-[11.5px] text-[var(--text-muted)]">Label</div>
          <div class="text-[15px] font-medium">{selected.label}</div>
        </div>
        <div class="flex items-center gap-2 flex-wrap">
          <span class="mono text-[11.5px] px-2 py-0.5 rounded bg-[var(--surface)] border border-[var(--border)] text-[var(--accent)]">
            {selected.category}
          </span>
          <span
            class="mono text-[11px] px-2 py-0.5 rounded bg-[var(--surface)] border border-[var(--border)]"
            style="color: {provenanceColor(selected.provenance)};"
            data-testid="atlas-node-provenance"
          >
            {selected.provenance}
          </span>
        </div>
        <div>
          <div class="text-[11.5px] text-[var(--text-muted)]">Provenance Detail</div>
          <div class="text-[13px] text-[var(--text-secondary)] leading-relaxed">{selected.detail}</div>
        </div>
        <button
          type="button"
          data-testid="atlas-expand-neighbors"
          onclick={() => expandNeighborsFor(selected!.id)}
          disabled={totalGraphNodes >= maxNodes}
          class="w-full h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--elevated)] disabled:opacity-45 text-[12px] flex items-center justify-center gap-1.5 cursor-pointer"
        >
          <GitFork class="w-3.5 h-3.5 text-[var(--accent)]" />
          Expand Neighbors (cap {maxNodes})
        </button>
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
      <div class="space-y-3 text-[13px] text-[var(--text-secondary)] leading-relaxed">
        <p>
          Click any node to highlight neighbors, inspect its provenance classification (<span class="mono text-[#34d399]">confirmed</span>, <span class="mono text-[#60a5fa]">observed</span>, <span class="mono text-[#a78bfa]">extracted</span>, <span class="mono text-[#f472b6]">simulated</span>), and expand bounded neighbors.
        </p>
        <div class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--surface)] text-[11.5px] mono space-y-1">
          <div class="text-[var(--text-muted)]">Layout: {layoutMode}</div>
          <div class="text-[var(--text-muted)]">Physics: {physicsStatus}</div>
          <div class="text-[var(--text-muted)]">Node Cap: {totalGraphNodes}/{maxNodes}</div>
        </div>
      </div>
    {/if}
  </aside>
</div>
