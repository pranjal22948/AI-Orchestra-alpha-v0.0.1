import type { OrchestraWorkflowV21, WorkflowNodeData } from '../types/orchestra';

export type PortType = 'trigger' | 'text' | 'number' | 'bool' | 'json';
export type WorkflowPort = PortType | 'any';

export type NodeExecStatus =
  | 'idle'
  | 'queued'
  | 'running'
  | 'waiting_for_approval'
  | 'completed'
  | 'failed'
  | 'cancelled'
  | 'skipped';

export const TYPED_PORTS: readonly PortType[] = ['trigger', 'text', 'number', 'bool', 'json'];
export const MAX_UI_NODES = 100;
export const MAX_UI_EDGES = 250;
export const MAX_HISTORY_ENTRIES = 40;

export interface SimpleNodeRef {
  id: string;
  inputPort?: WorkflowPort | null;
  outputPort?: WorkflowPort | null;
}

export interface SimpleEdgeRef {
  source: string;
  target: string;
}

export type ConnectionCheck = { ok: true } | { ok: false; reason: string };

export interface CatalogNodeItem {
  label: string;
  category: WorkflowNodeData['category'];
  nodeType: string;
  description: string;
  inputPort: PortType | null;
  outputPort: PortType | null;
  requiresApproval?: boolean;
  defaultConfig?: Record<string, string>;
  enabled: boolean;
}

export const WORKFLOW_NODE_CATALOG: readonly CatalogNodeItem[] = [
  {
    label: 'Manual Trigger',
    category: 'trigger',
    nodeType: 'manual_trigger',
    description: 'trigger · emits text',
    inputPort: null,
    outputPort: 'text',
    defaultConfig: { payload: 'AI Orchestra 2.1' },
    enabled: true
  },
  {
    label: 'Event Trigger',
    category: 'trigger',
    nodeType: 'event_trigger',
    description: 'trigger · signal',
    inputPort: null,
    outputPort: 'trigger',
    defaultConfig: { payload: 'event-fired' },
    enabled: true
  },
  {
    label: 'Uppercase Transform',
    category: 'logic',
    nodeType: 'transform_upper',
    description: 'text → text',
    inputPort: 'text',
    outputPort: 'text',
    enabled: true
  },
  {
    label: 'Char Count',
    category: 'logic',
    nodeType: 'transform_count_chars',
    description: 'text → number',
    inputPort: 'text',
    outputPort: 'number',
    enabled: true
  },
  {
    label: 'Threshold Check (> N)',
    category: 'logic',
    nodeType: 'number_gt',
    description: 'number → bool',
    inputPort: 'number',
    outputPort: 'bool',
    defaultConfig: { threshold: '10' },
    enabled: true
  },
  {
    label: 'Boolean Invert',
    category: 'logic',
    nodeType: 'logic_not',
    description: 'bool → bool',
    inputPort: 'bool',
    outputPort: 'bool',
    enabled: true
  },
  {
    label: 'JSON Wrap',
    category: 'logic',
    nodeType: 'json_format',
    description: 'text → json',
    inputPort: 'text',
    outputPort: 'json',
    enabled: true
  },
  {
    label: 'Shield Approval Gate',
    category: 'security',
    nodeType: 'shield_gate',
    description: 'trigger → trigger (gated)',
    inputPort: 'trigger',
    outputPort: 'trigger',
    requiresApproval: true,
    enabled: true
  },
  {
    label: 'Result Preview (Text)',
    category: 'output',
    nodeType: 'save_result',
    description: 'text → output',
    inputPort: 'text',
    outputPort: null,
    enabled: true
  },
  {
    label: 'Result Preview (Number)',
    category: 'output',
    nodeType: 'save_result',
    description: 'number → output',
    inputPort: 'number',
    outputPort: null,
    enabled: true
  },
  {
    label: 'Result Preview (JSON)',
    category: 'output',
    nodeType: 'save_result',
    description: 'json → output',
    inputPort: 'json',
    outputPort: null,
    enabled: true
  },
  {
    label: 'Result Preview (Bool)',
    category: 'output',
    nodeType: 'save_result',
    description: 'bool → output',
    inputPort: 'bool',
    outputPort: null,
    enabled: true
  },
  {
    label: 'Local Ollama Node',
    category: 'intelligence',
    nodeType: 'ollama_chat',
    description: 'text → text (via Governor)',
    inputPort: 'text',
    outputPort: 'text',
    enabled: false
  },
  {
    label: 'VEX Retrieve',
    category: 'memory',
    nodeType: 'vex_retrieve',
    description: 'text → json (verified)',
    inputPort: 'text',
    outputPort: 'json',
    enabled: false
  }
];

export function defaultPortsForNodeType(nodeType: string): {
  inputPort: PortType | null;
  outputPort: PortType | null;
} {
  switch (nodeType) {
    case 'manual_trigger':
      return { inputPort: null, outputPort: 'text' };
    case 'event_trigger':
    case 'cron_trigger':
      return { inputPort: null, outputPort: 'trigger' };
    case 'transform_upper':
      return { inputPort: 'text', outputPort: 'text' };
    case 'transform_count_chars':
      return { inputPort: 'text', outputPort: 'number' };
    case 'number_gt':
    case 'math_threshold':
      return { inputPort: 'number', outputPort: 'bool' };
    case 'logic_not':
    case 'bool_branch':
      return { inputPort: 'bool', outputPort: 'bool' };
    case 'json_format':
    case 'json_wrap':
      return { inputPort: 'text', outputPort: 'json' };
    case 'shield_gate':
      return { inputPort: 'trigger', outputPort: 'trigger' };
    case 'save_result':
      return { inputPort: 'text', outputPort: null };
    default:
      return { inputPort: 'text', outputPort: 'text' };
  }
}

export function isKnownPort(value: string): value is WorkflowPort {
  return value === 'any' || (TYPED_PORTS as readonly string[]).includes(value);
}

export function arePortsCompatible(
  sourcePort: WorkflowPort | null | undefined,
  targetPort: WorkflowPort | null | undefined
): boolean {
  if (!sourcePort || !targetPort) return false;
  if (sourcePort === 'any' || targetPort === 'any') return true;
  return sourcePort === targetPort;
}

export function containsSecretMarker(value: string): boolean {
  const low = value.toLowerCase();
  return [
    'ghp_',
    'gho_',
    'github_pat_',
    'sk-',
    'begin private key',
    'begin rsa private key',
    'api_key=',
    'password=',
    'secret=',
    'bearer '
  ].some((marker) => low.includes(marker));
}

/**
 * Validates a proposed directed edge (source -> target) in a workflow DAG.
 * Rejects self-loops, missing nodes, duplicate edges, incompatible port types, and cycles.
 */
export function validateConnection(
  nodes: readonly SimpleNodeRef[],
  edges: readonly SimpleEdgeRef[],
  source: string | null | undefined,
  target: string | null | undefined
): ConnectionCheck {
  if (!source || !target) {
    return { ok: false, reason: 'Missing source or target node.' };
  }
  if (source === target) {
    return { ok: false, reason: 'Self-loop connections are not allowed.' };
  }
  const nodeMap = new Map(nodes.map((n) => [n.id, n]));
  const srcNode = nodeMap.get(source);
  const dstNode = nodeMap.get(target);
  if (!srcNode || !dstNode) {
    return { ok: false, reason: 'Connection references an unknown node.' };
  }
  if (edges.some((e) => e.source === source && e.target === target)) {
    return { ok: false, reason: 'Duplicate connection already exists.' };
  }

  // Enforce real port compatibility whenever either endpoint declares port metadata.
  if (srcNode.outputPort !== undefined || dstNode.inputPort !== undefined) {
    if (srcNode.outputPort === null) {
      return { ok: false, reason: `Source node "${source}" has no output port.` };
    }
    if (dstNode.inputPort === null) {
      return { ok: false, reason: `Target node "${target}" has no input port.` };
    }
    if (
      srcNode.outputPort !== undefined &&
      dstNode.inputPort !== undefined &&
      !arePortsCompatible(srcNode.outputPort, dstNode.inputPort)
    ) {
      return {
        ok: false,
        reason: `Incompatible ports: ${srcNode.outputPort} → ${dstNode.inputPort}.`
      };
    }
  }

  // DFS from target: if we can reach source, adding source -> target creates a cycle.
  const adj = new Map<string, string[]>();
  for (const e of edges) {
    const list = adj.get(e.source);
    if (list) list.push(e.target);
    else adj.set(e.source, [e.target]);
  }

  const stack = [target];
  const visited = new Set<string>();
  while (stack.length > 0) {
    const cur = stack.pop()!;
    if (cur === source) {
      return { ok: false, reason: 'Connection would create a cycle.' };
    }
    if (visited.has(cur)) continue;
    visited.add(cur);
    const nexts = adj.get(cur);
    if (nexts) {
      for (const n of nexts) {
        if (!visited.has(n)) stack.push(n);
      }
    }
  }

  return { ok: true };
}

export type ParseWorkflowResult =
  | { ok: true; workflow: OrchestraWorkflowV21 }
  | { ok: false; error: string };

/**
 * Safely parses and validates an imported orchestra-workflow/2.1 JSON document.
 * Always forces `permissions_granted = false` on import regardless of source file.
 */
export function parseImportedWorkflow(rawJson: string): ParseWorkflowResult {
  if (rawJson.length > 512 * 1024) {
    return { ok: false, error: 'Workflow JSON exceeds 512 KiB safety limit.' };
  }

  let parsed: unknown;
  try {
    parsed = JSON.parse(rawJson);
  } catch (e) {
    return { ok: false, error: `Invalid JSON: ${e instanceof Error ? e.message : String(e)}` };
  }

  if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
    return { ok: false, error: 'Workflow JSON must be an object.' };
  }

  const obj = parsed as Record<string, unknown>;
  if (obj.schema !== 'orchestra-workflow/2.1') {
    return { ok: false, error: 'Unsupported schema: expected orchestra-workflow/2.1.' };
  }
  if (!Array.isArray(obj.nodes) || !Array.isArray(obj.edges)) {
    return { ok: false, error: 'Workflow must contain nodes and edges arrays.' };
  }
  if (obj.nodes.length > MAX_UI_NODES || obj.edges.length > MAX_UI_EDGES) {
    return {
      ok: false,
      error: `Workflow exceeds maximum node (${MAX_UI_NODES}) or edge (${MAX_UI_EDGES}) limit.`
    };
  }

  const validNodes: OrchestraWorkflowV21['nodes'] = [];
  const seenIds = new Set<string>();
  for (const item of obj.nodes) {
    if (!item || typeof item !== 'object') {
      return { ok: false, error: 'Each node must be an object.' };
    }
    const n = item as Record<string, unknown>;
    if (typeof n.id !== 'string' || !n.id.trim() || typeof n.node_type !== 'string' || !n.node_type.trim()) {
      return { ok: false, error: 'Every node requires non-empty string id and node_type.' };
    }
    if (seenIds.has(n.id)) {
      return { ok: false, error: `Duplicate node id: ${n.id}` };
    }
    seenIds.add(n.id);

    const label = typeof n.label === 'string' && n.label.trim() ? n.label : n.node_type;
    if (containsSecretMarker(label)) {
      return { ok: false, error: `Node "${n.id}" label contains forbidden secret pattern.` };
    }

    const config =
      n.config && typeof n.config === 'object' && !Array.isArray(n.config)
        ? (n.config as Record<string, unknown>)
        : {};
    for (const [k, v] of Object.entries(config)) {
      if (typeof v === 'string' && containsSecretMarker(v)) {
        return {
          ok: false,
          error: `Node "${n.id}" config "${k}" contains forbidden secret pattern.`
        };
      }
    }

    const defaults = defaultPortsForNodeType(n.node_type);
    let inputPort: WorkflowPort | null;
    if (n.input_port === undefined) {
      inputPort = defaults.inputPort;
    } else if (n.input_port === null) {
      inputPort = null;
    } else if (typeof n.input_port === 'string' && isKnownPort(n.input_port)) {
      inputPort = n.input_port;
    } else {
      return { ok: false, error: `Node "${n.id}" has unknown input_port.` };
    }

    let outputPort: WorkflowPort | null;
    if (n.output_port === undefined) {
      outputPort = defaults.outputPort;
    } else if (n.output_port === null) {
      outputPort = null;
    } else if (typeof n.output_port === 'string' && isKnownPort(n.output_port)) {
      outputPort = n.output_port;
    } else {
      return { ok: false, error: `Node "${n.id}" has unknown output_port.` };
    }

    validNodes.push({
      id: n.id,
      label,
      node_type: n.node_type,
      category: typeof n.category === 'string' ? n.category : 'logic',
      x: typeof n.x === 'number' && Number.isFinite(n.x) ? Math.round(n.x) : 0,
      y: typeof n.y === 'number' && Number.isFinite(n.y) ? Math.round(n.y) : 0,
      input_port: inputPort,
      output_port: outputPort,
      enabled: typeof n.enabled === 'boolean' ? n.enabled : true,
      requires_approval: typeof n.requires_approval === 'boolean' ? n.requires_approval : false,
      config
    });
  }

  const nodeRefs: SimpleNodeRef[] = validNodes.map((vn) => ({
    id: vn.id,
    inputPort: (vn.input_port as WorkflowPort | null) ?? null,
    outputPort: (vn.output_port as WorkflowPort | null) ?? null
  }));

  const validEdges: OrchestraWorkflowV21['edges'] = [];
  for (let i = 0; i < obj.edges.length; i++) {
    const item = obj.edges[i];
    if (!item || typeof item !== 'object') {
      return { ok: false, error: 'Each edge must be an object.' };
    }
    const e = item as Record<string, unknown>;
    if (typeof e.from_node !== 'string' || typeof e.to_node !== 'string') {
      return { ok: false, error: 'Every edge requires from_node and to_node strings.' };
    }
    const check = validateConnection(
      nodeRefs,
      validEdges.map((ve) => ({ source: ve.from_node, target: ve.to_node })),
      e.from_node,
      e.to_node
    );
    if (!check.ok) {
      return { ok: false, error: `Invalid edge (${e.from_node} -> ${e.to_node}): ${check.reason}` };
    }
    validEdges.push({
      id: typeof e.id === 'string' && e.id.trim() ? e.id : `e${i}`,
      from_node: e.from_node,
      to_node: e.to_node
    });
  }

  return {
    ok: true,
    workflow: {
      schema: 'orchestra-workflow/2.1',
      id: typeof obj.id === 'string' && obj.id.trim() ? obj.id : 'imported-workflow',
      name: typeof obj.name === 'string' && obj.name.trim() ? obj.name : 'Imported Workflow',
      // Security invariant: never trust permissions granted by an imported JSON file.
      permissions_granted: false,
      nodes: validNodes,
      edges: validEdges
    }
  };
}

export interface CoalescedHistoryEntry<T> {
  snapshot: T;
  coalesceKey?: string;
  timestampMs: number;
}

/**
 * Push a snapshot onto a bounded Undo stack, coalescing rapid repeated edits
 * sharing the same non-empty `coalesceKey` within `windowMs`.
 */
export function pushCoalescedHistory<T>(
  stack: readonly CoalescedHistoryEntry<T>[],
  snapshot: T,
  options?: { coalesceKey?: string; nowMs?: number; windowMs?: number; maxEntries?: number }
): CoalescedHistoryEntry<T>[] {
  const nowMs = options?.nowMs ?? Date.now();
  const windowMs = options?.windowMs ?? 450;
  const maxEntries = options?.maxEntries ?? MAX_HISTORY_ENTRIES;
  const coalesceKey = options?.coalesceKey;

  const last = stack[stack.length - 1];
  if (
    coalesceKey &&
    last &&
    last.coalesceKey === coalesceKey &&
    nowMs - last.timestampMs <= windowMs
  ) {
    // Keep the pre-edit snapshot at the top of the stack so Undo reverts the whole burst.
    return [...stack];
  }

  const next = [...stack, { snapshot, coalesceKey, timestampMs: nowMs }];
  return next.length > maxEntries ? next.slice(next.length - maxEntries) : next;
}
