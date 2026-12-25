import { describe, expect, it } from 'vitest';
import { parseImportedWorkflow } from '../src/lib/utils/workflow';

describe('security boundaries', () => {
  it('rejects oversized workflow JSON (>512 KiB)', () => {
    const big = '{"schema":"orchestra-workflow/2.1","nodes":[],"edges":[],"pad":"' + 'a'.repeat(600 * 1024) + '"}';
    const res = parseImportedWorkflow(big);
    expect(res.ok).toBe(false);
  });

  it('rejects duplicate node IDs and excessive node counts', () => {
    const dup = JSON.stringify({
      schema: 'orchestra-workflow/2.1',
      nodes: [
        { id: 'dup', node_type: 'manual_trigger' },
        { id: 'dup', node_type: 'transform_upper' }
      ],
      edges: []
    });
    expect(parseImportedWorkflow(dup).ok).toBe(false);

    const tooMany = JSON.stringify({
      schema: 'orchestra-workflow/2.1',
      nodes: Array.from({ length: 101 }, (_, i) => ({ id: `n${i}`, node_type: 'transform_upper' })),
      edges: []
    });
    expect(parseImportedWorkflow(tooMany).ok).toBe(false);
  });

  it('strips permissions_granted=true even on valid imported branching DAG', () => {
    const raw = JSON.stringify({
      schema: 'orchestra-workflow/2.1',
      id: 'branch-sec',
      name: 'Branching Test',
      permissions_granted: true,
      nodes: [
        { id: 't', node_type: 'manual_trigger', category: 'trigger', config: { payload: 'hello' } },
        { id: 'b1', node_type: 'transform_upper', category: 'logic' },
        { id: 'b2', node_type: 'transform_count_chars', category: 'logic' }
      ],
      edges: [
        { id: 'e1', from_node: 't', to_node: 'b1' },
        { id: 'e2', from_node: 't', to_node: 'b2' }
      ]
    });
    const res = parseImportedWorkflow(raw);
    expect(res.ok).toBe(true);
    if (res.ok) {
      expect(res.workflow.permissions_granted).toBe(false);
      expect(res.workflow.edges).toHaveLength(2);
    }
  });
});
