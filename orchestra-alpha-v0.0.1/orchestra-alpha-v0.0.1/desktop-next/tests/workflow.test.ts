import { describe, expect, it } from 'vitest';
import { parseImportedWorkflow, validateConnection } from '../src/lib/utils/workflow';

describe('validateConnection', () => {
  const nodes = [{ id: 'a' }, { id: 'b' }, { id: 'c' }];

  it('allows valid acyclic edges', () => {
    expect(validateConnection(nodes, [], 'a', 'b')).toEqual({ ok: true });
    expect(validateConnection(nodes, [{ source: 'a', target: 'b' }], 'b', 'c')).toEqual({ ok: true });
  });

  it('rejects self-loops and duplicate edges', () => {
    expect(validateConnection(nodes, [], 'a', 'a').ok).toBe(false);
    expect(validateConnection(nodes, [{ source: 'a', target: 'b' }], 'a', 'b').ok).toBe(false);
  });

  it('rejects missing nodes', () => {
    expect(validateConnection(nodes, [], 'a', 'missing').ok).toBe(false);
    expect(validateConnection(nodes, [], null, 'b').ok).toBe(false);
  });

  it('rejects direct and indirect cycles', () => {
    expect(validateConnection(nodes, [{ source: 'a', target: 'b' }], 'b', 'a').ok).toBe(false);
    expect(
      validateConnection(
        nodes,
        [
          { source: 'a', target: 'b' },
          { source: 'b', target: 'c' }
        ],
        'c',
        'a'
      ).ok
    ).toBe(false);
  });
});

describe('parseImportedWorkflow', () => {
  it('forces permissions_granted to false on import', () => {
    const raw = JSON.stringify({
      schema: 'orchestra-workflow/2.1',
      id: 'imp-1',
      name: 'Imported',
      permissions_granted: true,
      nodes: [
        { id: 'n1', label: 'Start', node_type: 'manual_trigger', category: 'trigger', x: 0, y: 0, config: { payload: 'hi' } },
        { id: 'n2', label: 'Upper', node_type: 'transform_upper', category: 'logic', x: 200, y: 0, config: {} }
      ],
      edges: [{ id: 'e1', from_node: 'n1', to_node: 'n2' }]
    });
    const res = parseImportedWorkflow(raw);
    expect(res.ok).toBe(true);
    if (res.ok) {
      expect(res.workflow.permissions_granted).toBe(false);
      expect(res.workflow.nodes).toHaveLength(2);
      expect(res.workflow.edges).toHaveLength(1);
    }
  });

  it('rejects wrong schema, malformed JSON, and cyclic imports', () => {
    expect(parseImportedWorkflow('{not-json').ok).toBe(false);
    expect(parseImportedWorkflow(JSON.stringify({ schema: 'wrong/1.0', nodes: [], edges: [] })).ok).toBe(false);
    expect(
      parseImportedWorkflow(
        JSON.stringify({
          schema: 'orchestra-workflow/2.1',
          nodes: [
            { id: 'a', node_type: 'manual_trigger' },
            { id: 'b', node_type: 'transform_upper' }
          ],
          edges: [
            { id: 'e1', from_node: 'a', to_node: 'b' },
            { id: 'e2', from_node: 'b', to_node: 'a' }
          ]
        })
      ).ok
    ).toBe(false);
  });
});
