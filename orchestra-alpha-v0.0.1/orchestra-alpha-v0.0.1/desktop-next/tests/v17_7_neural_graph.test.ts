import { describe, expect, it } from 'vitest';
import {
  buildLodNeuralGraph,
  projectNodes,
  type NeuralEdge,
  type NeuralNode,
  type NeuralNodeKind
} from '../src/lib/utils/neural-graph-3d';

function makeSyntheticGraph(count: number): { nodes: NeuralNode[]; edges: NeuralEdge[] } {
  const kinds: NeuralNodeKind[] = [
    'conversation', 'memory', 'wiki', 'document', 'entity', 'project', 'agent', 'mission', 'source', 'decision'
  ];
  const projects = ['General', 'Orchestra', 'Security', 'Research', 'Android'];
  const nodes: NeuralNode[] = Array.from({ length: count }, (_, i) => ({
    id: `n-${i}`,
    label: `Record #${i}`,
    kind: kinds[i % kinds.length],
    project: projects[i % projects.length],
    provenance: i % 3 === 0 ? 'confirmed' : 'observed',
    detail: `Stored record #${i}`,
    x: 0, y: 0, z: 0
  }));
  const edges: NeuralEdge[] = Array.from({ length: Math.min(count, 20000) }, (_, i) => ({
    source: `n-${i}`,
    target: `n-${(i + 7) % count}`,
    relation: 'relates_to'
  }));
  return { nodes, edges };
}

describe('V17.7 3D Neural Knowledge Graph & 100K LOD Clustering', () => {
  it('renders 100-node graphs directly without collapsing', () => {
    const { nodes, edges } = makeSyntheticGraph(100);
    const lod = buildLodNeuralGraph(nodes, edges, 160);
    expect(lod.clustered).toBe(false);
    expect(lod.nodes).toHaveLength(100);
    const proj3d = projectNodes(lod.nodes, 1280, 720, 0.5, 0.3, 1.0, 0, 0, '3d');
    const proj2d = projectNodes(lod.nodes, 1280, 720, 0.5, 0.3, 1.0, 0, 0, '2d');
    expect(proj3d).toHaveLength(100);
    expect(proj2d).toHaveLength(100);
  });

  it('clusters 1,000, 10,000, and 100,000 stored records into bounded LOD super-nodes quickly', () => {
    for (const total of [1000, 10000, 100000]) {
      const { nodes, edges } = makeSyntheticGraph(total);
      const lod = buildLodNeuralGraph(nodes, edges, 160);
      expect(lod.clustered).toBe(true);
      expect(lod.totalStoredRecords).toBe(total);
      expect(lod.nodes.length).toBeLessThanOrEqual(160);
      expect(lod.clusterCount).toBeGreaterThan(0);
      expect(lod.buildMs).toBeLessThan(1500);
    }
  });
});
