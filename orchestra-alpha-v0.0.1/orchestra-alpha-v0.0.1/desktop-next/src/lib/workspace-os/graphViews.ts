// SPDX-License-Identifier: Apache-2.0
/**
 * V18.3 Phase 9 — One Graph, Four Views (Authoritative Runtime Projections).
 * Reuses Orchestra's single Neural Knowledge Graph engine across 4 projections:
 *   1. knowledge              — persistent memories, documents, discoveries
 *   2. skills                 — reviewed tools, specialist capabilities, workflows
 *   3. system_blueprint       — local models, architecture, devices, dependencies
 *   4. live_mission_topology  — active agents, tasks, dependencies, verification
 * Zero fabricated agent activity or synthetic relationships.
 */

export type GraphViewId =
  | "knowledge"
  | "skills"
  | "system_blueprint"
  | "live_mission_topology";

export interface AuthoritativeGraphNode {
  id: string;
  label: string;
  kind: "memory" | "document" | "skill" | "tool" | "model" | "device" | "agent" | "task";
  verified?: boolean;
  metadata?: Record<string, string | number | boolean>;
}

export interface AuthoritativeGraphEdge {
  source: string;
  target: string;
  relation: string;
}

export interface ProjectedGraph {
  view: GraphViewId;
  nodes: AuthoritativeGraphNode[];
  edges: AuthoritativeGraphEdge[];
}

const VIEW_KINDS: Record<GraphViewId, Set<AuthoritativeGraphNode["kind"]>> = {
  knowledge: new Set(["memory", "document"]),
  skills: new Set(["skill", "tool"]),
  system_blueprint: new Set(["model", "device"]),
  live_mission_topology: new Set(["agent", "task"]),
};

export function projectAuthoritativeGraph(
  view: GraphViewId,
  allNodes: readonly AuthoritativeGraphNode[],
  allEdges: readonly AuthoritativeGraphEdge[],
): ProjectedGraph {
  const allowed = VIEW_KINDS[view];
  const nodes = allNodes.filter((n) => allowed.has(n.kind));
  const ids = new Set(nodes.map((n) => n.id));
  const edges = allEdges.filter((e) => ids.has(e.source) && ids.has(e.target));
  return { view, nodes, edges };
}
