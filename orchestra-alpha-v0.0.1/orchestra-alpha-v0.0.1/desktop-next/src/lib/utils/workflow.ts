import type { OrchestraWorkflowV21 } from '../types/orchestra';

export interface SimpleNodeRef {
  id: string;
}

export interface SimpleEdgeRef {
  source: string;
  target: string;
}

export type ConnectionCheck = { ok: true } | { ok: false; reason: string };

/**
 * Validates a proposed directed edge (source -> target) in a workflow DAG.
 * Rejects self-loops, missing nodes, duplicate edges, and cycles.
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
  const nodeIds = new Set(nodes.map((n) => n.id));
  if (!nodeIds.has(source) || !nodeIds.has(target)) {
    return { ok: false, reason: 'Connection references an unknown node.' };
  }
  if (edges.some((e) => e.source === source && e.target === target)) {
    return { ok: false, reason: 'Duplicate connection already exists.' };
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
    return { ok: false, error: `Unsupported schema: expected orchestra-workflow/2.1.` };
  }
  if (!Array.isArray(obj.nodes) || !Array.isArray(obj.edges)) {
    return { ok: false, error: 'Workflow must contain nodes and edges arrays.' };
  }
  if (obj.nodes.length > 100 || obj.edges.length > 250) {
    return { ok: false, error: 'Workflow exceeds maximum node (100) or edge (250) limit.' };
  }

  const validNodes: OrchestraWorkflowV21['nodes'] = [];
  const seenIds = new Set<string>();
  for (const item of obj.nodes) {
    if (!item || typeof item !== 'object') {
      return { ok: false, error: 'Each node must be an object.' };
    }
    const n = item as Record<string, unknown>;
    if (typeof n.id !== 'string' || !n.id.trim() || typeof n.node_type !== 'string') {
      return { ok: false, error: 'Every node requires non-empty string id and node_type.' };
    }
    if (seenIds.has(n.id)) {
      return { ok: false, error: `Duplicate node id: ${n.id}` };
    }
    seenIds.add(n.id);
    validNodes.push({
      id: n.id,
      label: typeof n.label === 'string' && n.label.trim() ? n.label : n.node_type,
      node_type: n.node_type,
      category: typeof n.category === 'string' ? n.category : 'logic',
      x: typeof n.x === 'number' && Number.isFinite(n.x) ? Math.round(n.x) : 0,
      y: typeof n.y === 'number' && Number.isFinite(n.y) ? Math.round(n.y) : 0,
      input_port: typeof n.input_port === 'string' ? n.input_port : null,
      output_port: typeof n.output_port === 'string' ? n.output_port : null,
      enabled: typeof n.enabled === 'boolean' ? n.enabled : true,
      requires_approval: typeof n.requires_approval === 'boolean' ? n.requires_approval : false,
      config:
        n.config && typeof n.config === 'object' && !Array.isArray(n.config)
          ? (n.config as Record<string, unknown>)
          : {}
    });
  }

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
      validNodes,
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
