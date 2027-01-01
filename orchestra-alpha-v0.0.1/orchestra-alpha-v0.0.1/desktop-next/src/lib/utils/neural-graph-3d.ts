// SPDX-License-Identifier: Apache-2.0
// AI Orchestra — Orbit-Inspired 3D/2D Neural Knowledge Graph Engine & 100K LOD Clusterer
// Zero external 3D runtime bloat: runs on Orchestra's existing Graphology + CoordinatedMotionScheduler.

export type NeuralNodeKind =
  | 'conversation'
  | 'memory'
  | 'wiki'
  | 'document'
  | 'entity'
  | 'project'
  | 'agent'
  | 'mission'
  | 'source'
  | 'tool'
  | 'skill'
  | 'discovery'
  | 'decision'
  | 'dependency'
  | 'conflict'
  | 'cluster';

export interface NeuralNode {
  id: string;
  label: string;
  kind: NeuralNodeKind;
  project?: string;
  provenance: 'confirmed' | 'observed' | 'unverified' | 'simulated';
  detail: string;
  timestampMs?: number;
  clusterCount?: number;
  x: number;
  y: number;
  z: number;
}

export interface NeuralEdge {
  source: string;
  target: string;
  relation: string;
  weight?: number;
}

export interface NeuralNodeStyle {
  color: string;
  shape: 'sphere' | 'diamond' | 'hex' | 'ring';
  radius: number;
}

export const NEURAL_NODE_STYLES: Record<NeuralNodeKind, NeuralNodeStyle> = {
  conversation: { color: '#38bdf8', shape: 'sphere', radius: 7.5 },
  memory: { color: '#60a5fa', shape: 'sphere', radius: 7.0 },
  wiki: { color: '#a78bfa', shape: 'hex', radius: 8.5 },
  document: { color: '#94a3b8', shape: 'diamond', radius: 6.5 },
  entity: { color: '#22d3ee', shape: 'sphere', radius: 6.5 },
  project: { color: '#c084fc', shape: 'ring', radius: 10.0 },
  agent: { color: '#34d399', shape: 'hex', radius: 8.0 },
  mission: { color: '#fbbf24', shape: 'diamond', radius: 8.0 },
  source: { color: '#2dd4bf', shape: 'sphere', radius: 6.5 },
  tool: { color: '#818cf8', shape: 'diamond', radius: 6.5 },
  skill: { color: '#f472b6', shape: 'sphere', radius: 6.5 },
  discovery: { color: '#4ade80', shape: 'ring', radius: 8.5 },
  decision: { color: '#fb923c', shape: 'hex', radius: 8.0 },
  dependency: { color: '#64748b', shape: 'sphere', radius: 5.5 },
  conflict: { color: '#f87171', shape: 'diamond', radius: 9.0 },
  cluster: { color: '#e2e8f0', shape: 'ring', radius: 12.0 }
};

export interface LodGraphResult {
  nodes: NeuralNode[];
  edges: NeuralEdge[];
  totalStoredRecords: number;
  clustered: boolean;
  clusterCount: number;
  buildMs: number;
}

/**
 * Deterministic Fibonacci-sphere 3D semantic layout with Level-of-Detail (LOD) clustering.
 * Scales cleanly from 10 to 100,000+ stored records by collapsing dense records into
 * expandable semantic cluster super-nodes while keeping rendered node count <= maxRenderNodes.
 */
export function buildLodNeuralGraph(
  rawNodes: readonly NeuralNode[],
  rawEdges: readonly NeuralEdge[],
  maxRenderNodes = 160,
  expandedClusterKind: string | null = null
): LodGraphResult {
  const t0 = typeof performance !== 'undefined' ? performance.now() : Date.now();
  const totalStored = rawNodes.length;

  if (totalStored <= maxRenderNodes) {
    const positioned = positionNodes3D(rawNodes);
    return {
      nodes: positioned,
      edges: [...rawEdges],
      totalStoredRecords: totalStored,
      clustered: false,
      clusterCount: 0,
      buildMs: Number(((typeof performance !== 'undefined' ? performance.now() : Date.now()) - t0).toFixed(2))
    };
  }

  // Group records by (kind, project) into semantic clusters
  const groups = new Map<string, NeuralNode[]>();
  for (const n of rawNodes) {
    const key = `${n.kind}::${n.project ?? 'general'}`;
    const list = groups.get(key);
    if (list) list.push(n);
    else groups.set(key, [n]);
  }

  const lodNodes: NeuralNode[] = [];
  const nodeToLod = new Map<string, string>();
  let clusterCount = 0;

  for (const [key, list] of groups.entries()) {
    const [kindStr, proj] = key.split('::');
    const shouldExpand = expandedClusterKind === key;
    if (list.length <= 4 || shouldExpand) {
      const slice = list.slice(0, Math.min(list.length, 48));
      for (const n of slice) {
        lodNodes.push({ ...n });
        nodeToLod.set(n.id, n.id);
      }
      if (list.length > slice.length) {
        const cid = `cluster:${key}:rem`;
        clusterCount++;
        lodNodes.push({
          id: cid,
          label: `+${list.length - slice.length} more ${kindStr} (${proj})`,
          kind: 'cluster',
          project: proj,
          provenance: 'confirmed',
          detail: `Semantic LOD cluster summarizing ${list.length - slice.length} stored ${kindStr} records in ${proj}.`,
          clusterCount: list.length - slice.length,
          x: 0,
          y: 0,
          z: 0
        });
        for (let i = slice.length; i < list.length; i++) nodeToLod.set(list[i].id, cid);
      }
    } else {
      const cid = `cluster:${key}`;
      clusterCount++;
      lodNodes.push({
        id: cid,
        label: `${kindStr.toUpperCase()} · ${proj} (${list.length})`,
        kind: 'cluster',
        project: proj,
        provenance: list[0].provenance,
        detail: `Expandable semantic cluster containing ${list.length} stored ${kindStr} records in project "${proj}".`,
        clusterCount: list.length,
        x: 0,
        y: 0,
        z: 0
      });
      for (const n of list) nodeToLod.set(n.id, cid);
    }
    if (lodNodes.length >= maxRenderNodes) break;
  }

  // Deduplicate & aggregate edges between LOD nodes
  const edgeMap = new Map<string, NeuralEdge>();
  for (const e of rawEdges) {
    const s = nodeToLod.get(e.source);
    const t = nodeToLod.get(e.target);
    if (!s || !t || s === t) continue;
    const ek = `${s}->${t}:${e.relation}`;
    const prev = edgeMap.get(ek);
    if (prev) prev.weight = (prev.weight ?? 1) + 1;
    else edgeMap.set(ek, { source: s, target: t, relation: e.relation, weight: 1 });
    if (edgeMap.size >= maxRenderNodes * 3) break;
  }

  const positioned = positionNodes3D(lodNodes);
  return {
    nodes: positioned,
    edges: Array.from(edgeMap.values()),
    totalStoredRecords: totalStored,
    clustered: true,
    clusterCount,
    buildMs: Number(((typeof performance !== 'undefined' ? performance.now() : Date.now()) - t0).toFixed(2))
  };
}

/**
 * Assigns deterministic 3D coordinates grouped semantically by node kind on concentric Fibonacci shells.
 */
export function positionNodes3D(nodes: readonly NeuralNode[]): NeuralNode[] {
  const n = Math.max(1, nodes.length);
  const goldenAngle = Math.PI * (3 - Math.sqrt(5));
  return nodes.map((node, i) => {
    const y = 1 - ((i + 0.5) / n) * 2;
    const r = Math.sqrt(Math.max(0, 1 - y * y));
    const theta = goldenAngle * i;
    const shell =
      node.kind === 'project' || node.kind === 'cluster'
        ? 0.55
        : node.kind === 'agent' || node.kind === 'mission'
          ? 0.8
          : 1.05;
    return {
      ...node,
      x: Math.cos(theta) * r * shell,
      y: y * shell,
      z: Math.sin(theta) * r * shell
    };
  });
}

export interface ProjectedPoint {
  node: NeuralNode;
  sx: number;
  sy: number;
  depth: number;
  scale: number;
}

export function projectNodes(
  nodes: readonly NeuralNode[],
  width: number,
  height: number,
  yaw: number,
  pitch: number,
  zoom: number,
  panX: number,
  panY: number,
  viewMode: '3d' | '2d'
): ProjectedPoint[] {
  const cx = width / 2 + panX;
  const cy = height / 2 + panY;
  const baseRadius = Math.min(width, height) * 0.34 * zoom;
  const cosY = Math.cos(yaw);
  const sinY = Math.sin(yaw);
  const cosP = Math.cos(pitch);
  const sinP = Math.sin(pitch);

  const out: ProjectedPoint[] = [];
  for (const node of nodes) {
    if (viewMode === '2d') {
      out.push({
        node,
        sx: cx + node.x * baseRadius,
        sy: cy + node.y * baseRadius,
        depth: 0,
        scale: Math.max(0.55, Math.min(1.6, zoom))
      });
    } else {
      const rx = node.x * cosY - node.z * sinY;
      const rz0 = node.x * sinY + node.z * cosY;
      const ry = node.y * cosP - rz0 * sinP;
      const rz = node.y * sinP + rz0 * cosP;
      const persp = 2.6 / (2.6 - rz * 0.9);
      out.push({
        node,
        sx: cx + rx * baseRadius * persp,
        sy: cy + ry * baseRadius * persp,
        depth: rz,
        scale: persp
      });
    }
  }
  out.sort((a, b) => a.depth - b.depth);
  return out;
}
