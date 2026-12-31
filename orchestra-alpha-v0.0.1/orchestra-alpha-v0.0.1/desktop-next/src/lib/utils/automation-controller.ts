// SPDX-License-Identifier: Apache-2.0
// Pure TypeScript controller for Automation Studio graph state, validation,
// coalesced undo/redo history, schema serialization, safe import, and execution lifecycle.

import type { Connection, Edge, Node } from '@xyflow/svelte';
import type { OrchestraWorkflowV21, WorkflowNodeData } from '../types/orchestra';
import type { WorkflowRunResult } from '../services/backend';
import {
  arePortsCompatible,
  containsSecretMarker,
  defaultPortsForNodeType,
  MAX_HISTORY_ENTRIES,
  MAX_UI_EDGES,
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
  type SimpleNodeRef,
  type WorkflowPort
} from './workflow';

export {
  arePortsCompatible,
  containsSecretMarker,
  defaultPortsForNodeType,
  MAX_HISTORY_ENTRIES,
  MAX_UI_EDGES,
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
  type SimpleNodeRef,
  type WorkflowPort
};

export const STORAGE_KEY = 'orchestra.workflow.v21';
export const DEFAULT_TRIGGER_PAYLOAD = 'AI Orchestra 2.1';
export const DEFAULT_WORKFLOW_ID = 'desktop-next-graph';
export const DEFAULT_WORKFLOW_NAME = 'Studio Workflow';

export type FlowNode = Node<WorkflowNodeData>;
export type FlowEdge = Edge;

export interface GraphSnapshot {
  nodes: FlowNode[];
  edges: FlowEdge[];
  payload: string;
}

export interface AutomationStorageLike {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

export interface AutomationState {
  nodes: FlowNode[];
  edges: FlowEdge[];
  payload: string;
  libQuery: string;
  selectedId: string | null;
  selectedEdgeId: string | null;
  undoStack: CoalescedHistoryEntry<GraphSnapshot>[];
  redoStack: CoalescedHistoryEntry<GraphSnapshot>[];
  runSummary: string | null;
  notice: string | null;
  running: boolean;
  storageWarning: string | null;
}

export type AutomationStateListener = (state: AutomationState) => void;

export interface AutomationControllerOptions {
  storage?: AutomationStorageLike | null;
  storageKey?: string;
  now?: () => number;
  workflowId?: string;
  workflowName?: string;
}

export type AutomationActionResult =
  | { ok: true; notice?: string }
  | { ok: false; error: string };

export type AutomationRunPreparation =
  | { ok: true; schema: OrchestraWorkflowV21 }
  | { ok: false; error: string };

export function mapExecToUiStatus(exec: NodeExecStatus): WorkflowNodeData['status'] {
  if (exec === 'completed') return 'completed';
  if (exec === 'failed' || exec === 'cancelled') return 'failed';
  if (exec === 'running' || exec === 'waiting_for_approval') return 'running';
  return 'idle';
}

export function makeNodeData(opts: {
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

export function createDefaultNodes(payload = DEFAULT_TRIGGER_PAYLOAD): FlowNode[] {
  return [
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
        config: { payload }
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
}

export function createDefaultEdges(): FlowEdge[] {
  return [
    { id: 'e0', source: 'n1-trigger', target: 'n2-upper', animated: false },
    { id: 'e1', source: 'n2-upper', target: 'n3-count', animated: false },
    { id: 'e2', source: 'n3-count', target: 'n4-output', animated: false }
  ];
}

export function createBlankWorkflowGraph(payload = DEFAULT_TRIGGER_PAYLOAD): {
  nodes: FlowNode[];
  edges: FlowEdge[];
} {
  return {
    nodes: [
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
    ],
    edges: []
  };
}

export function createBranchingTemplateGraph(payload = DEFAULT_TRIGGER_PAYLOAD): {
  nodes: FlowNode[];
  edges: FlowEdge[];
} {
  return {
    nodes: [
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
    ],
    edges: [
      { id: 'be1', source: 'b-trig', target: 'b-upper', animated: false },
      { id: 'be2', source: 'b-trig', target: 'b-count', animated: false },
      { id: 'be3', source: 'b-upper', target: 'b-out-a', animated: false },
      { id: 'be4', source: 'b-count', target: 'b-out-b', animated: false }
    ]
  };
}

export function filterCatalog(query: string): CatalogNodeItem[] {
  const needle = query.trim().toLowerCase();
  if (!needle) return [...WORKFLOW_NODE_CATALOG];
  return WORKFLOW_NODE_CATALOG.filter(
    (item) =>
      item.label.toLowerCase().includes(needle) ||
      item.description.toLowerCase().includes(needle) ||
      item.nodeType.toLowerCase().includes(needle) ||
      item.category.toLowerCase().includes(needle)
  );
}

export function toSimpleNodeRefs(list: readonly FlowNode[]): SimpleNodeRef[] {
  return list.map((n) => {
    const defaults = defaultPortsForNodeType(n.data.nodeType);
    return {
      id: n.id,
      inputPort: (n.data.inputPort !== undefined ? n.data.inputPort : defaults.inputPort) as WorkflowPort | null,
      outputPort: (n.data.outputPort !== undefined ? n.data.outputPort : defaults.outputPort) as WorkflowPort | null
    };
  });
}

export function workflowToFlowNodes(wf: OrchestraWorkflowV21): FlowNode[] {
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

export function workflowToFlowEdges(wf: OrchestraWorkflowV21): FlowEdge[] {
  return wf.edges.map((ed) => ({
    id: ed.id,
    source: ed.from_node,
    target: ed.to_node,
    animated: false
  }));
}

export function buildWorkflowSchema(
  nodes: readonly FlowNode[],
  edges: readonly FlowEdge[],
  payload: string,
  workflowId = DEFAULT_WORKFLOW_ID,
  workflowName = DEFAULT_WORKFLOW_NAME
): OrchestraWorkflowV21 {
  return {
    schema: 'orchestra-workflow/2.1',
    id: workflowId,
    name: workflowName,
    // Security invariant: never persist or emit granted permissions.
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

export function loadPersistedAutomationState(
  storage?: AutomationStorageLike | null,
  storageKey = STORAGE_KEY
): {
  nodes: FlowNode[];
  edges: FlowEdge[];
  payload: string;
  storageWarning: string | null;
} {
  if (storage) {
    try {
      const raw = storage.getItem(storageKey);
      if (raw) {
        const parsed = parseImportedWorkflow(raw);
        if (parsed.ok && parsed.workflow.nodes.length > 0) {
          const trig = parsed.workflow.nodes.find((n) => n.node_type === 'manual_trigger');
          return {
            nodes: workflowToFlowNodes(parsed.workflow),
            edges: workflowToFlowEdges(parsed.workflow),
            payload:
              typeof trig?.config?.payload === 'string'
                ? trig.config.payload
                : DEFAULT_TRIGGER_PAYLOAD,
            storageWarning: null
          };
        }
        return {
          nodes: createDefaultNodes(),
          edges: createDefaultEdges(),
          payload: DEFAULT_TRIGGER_PAYLOAD,
          storageWarning: parsed.ok
            ? 'Stored workflow was empty; restored default graph.'
            : `Stored workflow was invalid (${parsed.error}); restored default graph.`
        };
      }
    } catch (err) {
      return {
        nodes: createDefaultNodes(),
        edges: createDefaultEdges(),
        payload: DEFAULT_TRIGGER_PAYLOAD,
        storageWarning: `Failed to read stored workflow (${err instanceof Error ? err.message : String(err)}); restored default graph.`
      };
    }
  }
  return {
    nodes: createDefaultNodes(),
    edges: createDefaultEdges(),
    payload: DEFAULT_TRIGGER_PAYLOAD,
    storageWarning: null
  };
}

function getDefaultStorage(): AutomationStorageLike | null {
  try {
    if (typeof localStorage !== 'undefined') return localStorage;
  } catch {
    // ignore inaccessible storage (e.g. strict browser contexts)
  }
  return null;
}

function cloneSnapshot(nodes: readonly FlowNode[], edges: readonly FlowEdge[], payload: string): GraphSnapshot {
  return {
    nodes: structuredClone(nodes) as FlowNode[],
    edges: structuredClone(edges) as FlowEdge[],
    payload
  };
}

export function createAutomationController(options: AutomationControllerOptions = {}) {
  const storage = options.storage === undefined ? getDefaultStorage() : options.storage;
  const storageKey = options.storageKey ?? STORAGE_KEY;
  const now = options.now ?? (() => Date.now());
  const workflowId = options.workflowId ?? DEFAULT_WORKFLOW_ID;
  const workflowName = options.workflowName ?? DEFAULT_WORKFLOW_NAME;

  const restored = loadPersistedAutomationState(storage, storageKey);
  let state: AutomationState = {
    nodes: restored.nodes,
    edges: restored.edges,
    payload: restored.payload,
    libQuery: '',
    selectedId: restored.nodes[0]?.id ?? 'n1-trigger',
    selectedEdgeId: null,
    undoStack: [],
    redoStack: [],
    runSummary: null,
    notice: null,
    running: false,
    storageWarning: restored.storageWarning
  };

  const listeners = new Set<AutomationStateListener>();

  function emit(): void {
    for (const listener of listeners) {
      listener(state);
    }
  }

  function persist(): boolean {
    if (!storage) return false;
    try {
      const schema = buildWorkflowSchema(
        state.nodes,
        state.edges,
        state.payload,
        workflowId,
        workflowName
      );
      storage.setItem(storageKey, JSON.stringify(schema));
      return true;
    } catch {
      return false;
    }
  }

  function update(patch: Partial<AutomationState>, shouldPersist = false): void {
    state = { ...state, ...patch };
    if (shouldPersist) {
      persist();
    }
    emit();
  }

  function pushHistory(coalesceKey?: string): void {
    const nextUndo = pushCoalescedHistory(
      state.undoStack,
      cloneSnapshot(state.nodes, state.edges, state.payload),
      { coalesceKey, nowMs: now(), maxEntries: MAX_HISTORY_ENTRIES }
    );
    update({ undoStack: nextUndo, redoStack: [] });
  }

  function validateProposedConnection(source: string | null | undefined, target: string | null | undefined) {
    if (state.edges.length >= MAX_UI_EDGES) {
      return { ok: false as const, reason: `Edge limit reached (${MAX_UI_EDGES}).` };
    }
    return validateConnection(toSimpleNodeRefs(state.nodes), state.edges, source, target);
  }

  function isValidConnection(connection: { source: string; target: string }): boolean {
    const res = validateProposedConnection(connection.source, connection.target);
    if (!res.ok) {
      update({ notice: res.reason });
      return false;
    }
    if (state.notice !== null) {
      update({ notice: null });
    }
    return true;
  }

  function connect(connection: Connection): FlowEdge | false {
    const res = validateProposedConnection(connection.source, connection.target);
    if (!res.ok) {
      update({ notice: res.reason });
      return false;
    }
    pushHistory(`connect:${connection.source}->${connection.target}`);
    const edge: FlowEdge = {
      id: `e-${connection.source}-${connection.target}-${now().toString(36)}`,
      source: connection.source,
      target: connection.target,
      sourceHandle: connection.sourceHandle ?? undefined,
      targetHandle: connection.targetHandle ?? undefined,
      animated: false
    };
    update({ edges: [...state.edges, edge], notice: null }, true);
    return edge;
  }

  function undo(): boolean {
    if (state.undoStack.length === 0) return false;
    const prev = state.undoStack[state.undoStack.length - 1];
    const nextRedo: CoalescedHistoryEntry<GraphSnapshot>[] = [
      ...state.redoStack.slice(-(MAX_HISTORY_ENTRIES - 1)),
      { snapshot: cloneSnapshot(state.nodes, state.edges, state.payload), timestampMs: now() }
    ];
    update(
      {
        undoStack: state.undoStack.slice(0, -1),
        redoStack: nextRedo,
        nodes: prev.snapshot.nodes,
        edges: prev.snapshot.edges,
        payload: prev.snapshot.payload,
        notice: 'Undid last edit'
      },
      true
    );
    return true;
  }

  function redo(): boolean {
    if (state.redoStack.length === 0) return false;
    const next = state.redoStack[state.redoStack.length - 1];
    const nextUndo: CoalescedHistoryEntry<GraphSnapshot>[] = [
      ...state.undoStack.slice(-(MAX_HISTORY_ENTRIES - 1)),
      { snapshot: cloneSnapshot(state.nodes, state.edges, state.payload), timestampMs: now() }
    ];
    update(
      {
        redoStack: state.redoStack.slice(0, -1),
        undoStack: nextUndo,
        nodes: next.snapshot.nodes,
        edges: next.snapshot.edges,
        payload: next.snapshot.payload,
        notice: 'Redid edit'
      },
      true
    );
    return true;
  }

  function addCatalogNodeAt(
    item: CatalogNodeItem,
    pos?: { x: number; y: number }
  ): AutomationActionResult {
    if (!item.enabled) {
      return { ok: false, error: `${item.label} is unavailable in preview.` };
    }
    if (state.nodes.length >= MAX_UI_NODES) {
      const error = `Node limit reached (${MAX_UI_NODES}).`;
      update({ notice: error });
      return { ok: false, error };
    }
    pushHistory();
    const id = `n-${now().toString(36)}-${Math.random().toString(36).slice(2, 5)}`;
    const position = pos ?? {
      x: 140 + (state.nodes.length % 4) * 70,
      y: 260 + (state.nodes.length % 3) * 45
    };
    const newNode: FlowNode = {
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
    };
    const notice = `Added ${item.label} (${item.inputPort ?? 'none'} → ${item.outputPort ?? 'none'})`;
    update(
      {
        nodes: [...state.nodes, newNode],
        selectedId: id,
        selectedEdgeId: null,
        notice
      },
      true
    );
    return { ok: true, notice };
  }

  function deleteSelected(): boolean {
    if (state.selectedEdgeId) {
      pushHistory();
      update(
        {
          edges: state.edges.filter((e) => e.id !== state.selectedEdgeId),
          selectedEdgeId: null,
          notice: 'Deleted connection'
        },
        true
      );
      return true;
    }
    if (!state.selectedId) return false;
    const victimId = state.selectedId;
    pushHistory();
    update(
      {
        nodes: state.nodes.filter((n) => n.id !== victimId),
        edges: state.edges.filter((e) => e.source !== victimId && e.target !== victimId),
        selectedId: null,
        notice: 'Deleted node'
      },
      true
    );
    return true;
  }

  function updateSelectedData(
    patch: Partial<WorkflowNodeData>,
    coalesceKey?: string
  ): AutomationActionResult {
    if (!state.selectedId) return { ok: false, error: 'No node selected.' };
    if (typeof patch.label === 'string' && containsSecretMarker(patch.label)) {
      const error = 'Rejected: secret or credential patterns are forbidden in node labels.';
      update({ notice: error });
      return { ok: false, error };
    }
    pushHistory(coalesceKey);
    const nextNodes = state.nodes.map((n) =>
      n.id === state.selectedId ? { ...n, data: { ...n.data, ...patch } } : n
    );
    update({ nodes: nextNodes, notice: null }, true);
    return { ok: true };
  }

  function updateSelectedConfig(key: string, value: string): AutomationActionResult {
    if (!state.selectedId) return { ok: false, error: 'No node selected.' };
    if (containsSecretMarker(value)) {
      const error = 'Rejected: secret or credential patterns are forbidden in workflow configs.';
      update({ notice: error });
      return { ok: false, error };
    }
    const targetNode = state.nodes.find((n) => n.id === state.selectedId);
    if (!targetNode) return { ok: false, error: 'Selected node not found.' };

    pushHistory(`cfg:${state.selectedId}:${key}`);
    const nextNodes = state.nodes.map((n) => {
      if (n.id !== state.selectedId) return n;
      const curCfg = (n.data.nodeConfig as Record<string, string> | undefined) ?? {};
      return {
        ...n,
        data: {
          ...n.data,
          nodeConfig: { ...curCfg, [key]: value }
        }
      };
    });
    const nextPayload =
      targetNode.data.nodeType === 'manual_trigger' && key === 'payload'
        ? value
        : state.payload;
    update({ nodes: nextNodes, payload: nextPayload, notice: null }, true);
    return { ok: true };
  }

  function startBlankWorkflow(): void {
    pushHistory();
    const blank = createBlankWorkflowGraph(state.payload);
    update(
      {
        nodes: blank.nodes,
        edges: blank.edges,
        selectedId: 'n1-trigger',
        selectedEdgeId: null,
        runSummary: null,
        notice: 'Started blank workflow'
      },
      true
    );
  }

  function loadBranchingTemplate(): void {
    pushHistory();
    const template = createBranchingTemplateGraph(state.payload);
    update(
      {
        nodes: template.nodes,
        edges: template.edges,
        selectedId: 'b-trig',
        selectedEdgeId: null,
        runSummary: null,
        notice: 'Loaded 2-branch typed DAG'
      },
      true
    );
  }

  function importWorkflowJson(rawJson: string): AutomationActionResult {
    const parsed = parseImportedWorkflow(rawJson);
    if (!parsed.ok) {
      update({ notice: parsed.error });
      return { ok: false, error: parsed.error };
    }
    pushHistory();
    const nextNodes = workflowToFlowNodes(parsed.workflow);
    const nextEdges = workflowToFlowEdges(parsed.workflow);
    const trig = parsed.workflow.nodes.find((n) => n.node_type === 'manual_trigger');
    const nextPayload =
      trig && typeof trig.config?.payload === 'string' ? trig.config.payload : state.payload;
    const notice = `Imported "${parsed.workflow.name}" (permissions disabled · idle)`;
    // Security invariant: imported workflows are never auto-executed.
    update(
      {
        nodes: nextNodes,
        edges: nextEdges,
        payload: nextPayload,
        selectedId: nextNodes[0]?.id ?? null,
        selectedEdgeId: null,
        runSummary: null,
        running: false,
        notice
      },
      true
    );
    return { ok: true, notice };
  }

  function buildSchema(): OrchestraWorkflowV21 {
    return buildWorkflowSchema(
      state.nodes,
      state.edges,
      state.payload,
      workflowId,
      workflowName
    );
  }

  function prepareExecution(): AutomationRunPreparation {
    if (containsSecretMarker(state.payload) || state.nodes.some((n) => containsSecretMarker(n.data.label))) {
      const error = 'Execution blocked: secret pattern detected in node label or payload.';
      update({ notice: error });
      return { ok: false, error };
    }
    for (const node of state.nodes) {
      const cfg = node.data.nodeConfig as Record<string, unknown> | undefined;
      if (cfg) {
        for (const [k, v] of Object.entries(cfg)) {
          if (typeof v === 'string' && containsSecretMarker(v)) {
            const error = `Execution blocked: secret pattern detected in node "${node.id}" config "${k}".`;
            update({ notice: error });
            return { ok: false, error };
          }
        }
      }
    }
    const refs = toSimpleNodeRefs(state.nodes);
    for (const e of state.edges) {
      const src = refs.find((r) => r.id === e.source);
      const dst = refs.find((r) => r.id === e.target);
      if (
        src &&
        dst &&
        src.outputPort &&
        dst.inputPort &&
        !arePortsCompatible(src.outputPort, dst.inputPort)
      ) {
        const error = `Incompatible port connection (${e.source} ${src.outputPort} → ${e.target} ${dst.inputPort}).`;
        update({ notice: error });
        return { ok: false, error };
      }
    }
    return { ok: true, schema: buildSchema() };
  }

  function beginExecution(): void {
    update({
      running: true,
      runSummary: null,
      notice: null,
      nodes: state.nodes.map((n) => ({
        ...n,
        data: {
          ...n.data,
          execState: n.data.enabled === false ? 'skipped' : 'queued',
          status: 'idle',
          errorText: undefined
        }
      })),
      edges: state.edges.map((e) => ({ ...e, animated: true }))
    });
  }

  function applyExecutionResult(res: WorkflowRunResult): void {
    const byNode = new Map(res.records.map((r) => [r.node_id, r]));
    const nextNodes = state.nodes.map((n) => {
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
    const runSummary =
      !res.ok && res.errors.length > 0
        ? `Validation failed · ${res.errors[0]}`
        : `${res.ok ? 'Completed' : 'Halted'} · ${res.records.length} nodes · ${res.ai_tokens_used} AI tokens`;

    update({
      nodes: nextNodes,
      edges: state.edges.map((e) => ({ ...e, animated: false })),
      runSummary,
      running: false
    });
  }

  function failExecution(error: unknown): void {
    update({
      edges: state.edges.map((e) => ({ ...e, animated: false })),
      notice: error instanceof Error ? error.message : String(error),
      running: false
    });
  }

  async function runWithExecutor(
    executor: (schema: OrchestraWorkflowV21) => Promise<WorkflowRunResult>
  ): Promise<AutomationActionResult> {
    const prep = prepareExecution();
    if (!prep.ok) {
      return { ok: false, error: prep.error };
    }
    beginExecution();
    try {
      const res = await executor(prep.schema);
      applyExecutionResult(res);
      return res.ok
        ? { ok: true, notice: state.runSummary ?? undefined }
        : { ok: false, error: state.runSummary ?? 'Workflow execution halted.' };
    } catch (err) {
      failExecution(err);
      return { ok: false, error: err instanceof Error ? err.message : String(err) };
    }
  }

  function reset(clearStorage = true): void {
    if (clearStorage && storage) {
      try {
        storage.removeItem(storageKey);
      } catch {
        // ignore storage errors
      }
    }
    const nodes = createDefaultNodes();
    update({
      nodes,
      edges: createDefaultEdges(),
      payload: DEFAULT_TRIGGER_PAYLOAD,
      libQuery: '',
      selectedId: nodes[0]?.id ?? 'n1-trigger',
      selectedEdgeId: null,
      undoStack: [],
      redoStack: [],
      runSummary: null,
      notice: null,
      running: false,
      storageWarning: null
    });
  }

  return {
    storageKey,
    maxUiNodes: MAX_UI_NODES,
    maxUiEdges: MAX_UI_EDGES,
    maxHistoryEntries: MAX_HISTORY_ENTRIES,
    getState: () => state,
    subscribe(listener: AutomationStateListener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    setNodes(nodes: FlowNode[]) {
      update({ nodes }, true);
    },
    setEdges(edges: FlowEdge[]) {
      update({ edges }, true);
    },
    setPayload(payload: string) {
      update({ payload }, true);
    },
    setLibQuery(libQuery: string) {
      update({ libQuery });
    },
    setSelectedNode(selectedId: string | null) {
      update({ selectedId, selectedEdgeId: null });
    },
    setSelectedEdge(selectedEdgeId: string | null) {
      update({ selectedEdgeId, selectedId: null });
    },
    setNotice(notice: string | null) {
      update({ notice });
    },
    pushHistory,
    undo,
    redo,
    isValidConnection,
    connect,
    addCatalogNodeAt,
    deleteSelected,
    updateSelectedData,
    updateSelectedConfig,
    startBlankWorkflow,
    loadBranchingTemplate,
    importWorkflowJson,
    buildSchema,
    prepareExecution,
    beginExecution,
    applyExecutionResult,
    failExecution,
    runWithExecutor,
    persist,
    reset
  };
}

export type AutomationController = ReturnType<typeof createAutomationController>;
