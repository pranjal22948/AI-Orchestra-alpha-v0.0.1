import { describe, expect, it } from 'vitest';
import {
  arePortsCompatible,
  containsSecretMarker,
  defaultPortsForNodeType,
  parseImportedWorkflow,
  pushCoalescedHistory,
  validateConnection,
  WORKFLOW_NODE_CATALOG
} from '../src/lib/utils/workflow';
import { applyVexClientFilters, parseChronicleRecords } from '../src/lib/types/memory';

describe('M3 typed ports & workflow catalog', () => {
  it('uses real typed ports across WORKFLOW_NODE_CATALOG and defaultPortsForNodeType', () => {
    for (const item of WORKFLOW_NODE_CATALOG) {
      expect(item.inputPort).not.toBe('any');
      expect(item.outputPort).not.toBe('any');
    }
    expect(defaultPortsForNodeType('manual_trigger')).toEqual({ inputPort: null, outputPort: 'text' });
    expect(defaultPortsForNodeType('event_trigger')).toEqual({ inputPort: null, outputPort: 'trigger' });
    expect(defaultPortsForNodeType('transform_count_chars')).toEqual({ inputPort: 'text', outputPort: 'number' });
    expect(defaultPortsForNodeType('number_gt')).toEqual({ inputPort: 'number', outputPort: 'bool' });
    expect(defaultPortsForNodeType('json_format')).toEqual({ inputPort: 'text', outputPort: 'json' });
  });

  it('enforces real port compatibility and rejects mismatched ports', () => {
    expect(arePortsCompatible('text', 'text')).toBe(true);
    expect(arePortsCompatible('number', 'number')).toBe(true);
    expect(arePortsCompatible('trigger', 'trigger')).toBe(true);
    expect(arePortsCompatible('bool', 'bool')).toBe(true);
    expect(arePortsCompatible('json', 'json')).toBe(true);

    expect(arePortsCompatible('text', 'number')).toBe(false);
    expect(arePortsCompatible('number', 'bool')).toBe(false);
    expect(arePortsCompatible('trigger', 'json')).toBe(false);
    expect(arePortsCompatible(null, 'text')).toBe(false);
    expect(arePortsCompatible('text', null)).toBe(false);

    const typedNodes = [
      { id: 't', inputPort: null, outputPort: 'text' as const },
      { id: 'c', inputPort: 'text' as const, outputPort: 'number' as const },
      { id: 'u', inputPort: 'text' as const, outputPort: 'text' as const },
      { id: 'g', inputPort: 'number' as const, outputPort: 'bool' as const }
    ];
    expect(validateConnection(typedNodes, [], 't', 'c')).toEqual({ ok: true });
    expect(validateConnection(typedNodes, [], 'c', 'g')).toEqual({ ok: true });
    expect(validateConnection(typedNodes, [], 'c', 'u').ok).toBe(false);
    expect(validateConnection(typedNodes, [], 'g', 'u').ok).toBe(false);
    expect(validateConnection(typedNodes, [], 'u', 't').ok).toBe(false);
  });

  it('rejects secret patterns and incompatible ports on workflow import while stripping permissions', () => {
    const secretImport = JSON.stringify({
      schema: 'orchestra-workflow/2.1',
      permissions_granted: true,
      nodes: [
        {
          id: 't1',
          label: 'Trigger',
          node_type: 'manual_trigger',
          input_port: null,
          output_port: 'text',
          config: { payload: 'sk-proj1234567890' }
        }
      ],
      edges: []
    });
    expect(containsSecretMarker('sk-proj1234567890')).toBe(true);
    expect(parseImportedWorkflow(secretImport).ok).toBe(false);

    const incompatibleImport = JSON.stringify({
      schema: 'orchestra-workflow/2.1',
      permissions_granted: true,
      nodes: [
        { id: 'n1', node_type: 'transform_count_chars', input_port: 'text', output_port: 'number' },
        { id: 'n2', node_type: 'transform_upper', input_port: 'text', output_port: 'text' }
      ],
      edges: [{ id: 'e1', from_node: 'n1', to_node: 'n2' }]
    });
    const badRes = parseImportedWorkflow(incompatibleImport);
    expect(badRes.ok).toBe(false);

    const validImport = JSON.stringify({
      schema: 'orchestra-workflow/2.1',
      permissions_granted: true,
      nodes: [
        { id: 'n1', node_type: 'manual_trigger', input_port: null, output_port: 'text', config: { payload: 'ok' } },
        { id: 'n2', node_type: 'transform_count_chars', input_port: 'text', output_port: 'number' },
        { id: 'n3', node_type: 'save_result', input_port: 'number', output_port: null }
      ],
      edges: [
        { id: 'e1', from_node: 'n1', to_node: 'n2' },
        { id: 'e2', from_node: 'n2', to_node: 'n3' }
      ]
    });
    const goodRes = parseImportedWorkflow(validImport);
    expect(goodRes.ok).toBe(true);
    if (goodRes.ok) {
      expect(goodRes.workflow.permissions_granted).toBe(false);
    }
  });

  it('coalesces rapid edits and bounds undo history', () => {
    let stack = pushCoalescedHistory([], 'snap-0', { coalesceKey: 'drag:n1', nowMs: 1000, maxEntries: 3 });
    stack = pushCoalescedHistory(stack, 'snap-1', { coalesceKey: 'drag:n1', nowMs: 1100, maxEntries: 3 });
    expect(stack).toHaveLength(1);
    expect(stack[0].snapshot).toBe('snap-0');

    stack = pushCoalescedHistory(stack, 'snap-2', { coalesceKey: 'drag:n1', nowMs: 2000, maxEntries: 3 });
    stack = pushCoalescedHistory(stack, 'snap-3', { coalesceKey: 'add', nowMs: 2100, maxEntries: 3 });
    stack = pushCoalescedHistory(stack, 'snap-4', { coalesceKey: 'del', nowMs: 2200, maxEntries: 3 });
    expect(stack).toHaveLength(3);
    expect(stack.map((s) => s.snapshot)).toEqual(['snap-2', 'snap-3', 'snap-4']);
  });
});

describe('M3 VEX filtering & Chronicle linking', () => {
  it('filters VEX experiences by outcome, model, project, and limit', () => {
    const rows = [
      { id: '1', task: 'a', model: 'qwen2.5:0.5b', outcome: 'verified_success', verifier: 'cargo-test', createdAt: 'unix:1', projectId: 'alpha' },
      { id: '2', task: 'b', model: 'qwen2.5:7b', outcome: 'failed', verifier: '', createdAt: 'unix:2', projectId: 'alpha' },
      { id: '3', task: 'c', model: 'qwen2.5:0.5b', outcome: 'verified_success', verifier: 'vitest', createdAt: 'unix:3', projectId: 'beta' }
    ];
    const filtered = applyVexClientFilters(rows, {
      query: '',
      outcome: 'verified_success',
      model: 'qwen2.5:0.5b',
      projectId: 'beta',
      limit: 10
    });
    expect(filtered).toHaveLength(1);
    expect(filtered[0].id).toBe('3');
  });

  it('links Chronicle entries to Forge files, Atlas nodes, and Memory Fabric tiers', () => {
    const links = parseChronicleRecords(
      {
        available: true,
        decisions: '- VEX Storage: Updated vex.rs SQLite FTS5 & WAL for L3 Memory Fabric.',
        completed: '- Workflow Studio: Verified DAG execution in graph_studio.rs.'
      },
      ['rust-core/src/vex.rs', 'rust-core/src/graph_studio.rs'],
      ['vex', 'studio', 'shield']
    );
    expect(links).toHaveLength(2);
    expect(links[0].forgeFiles).toContain('rust-core/src/vex.rs');
    expect(links[0].atlasNodeIds).toContain('vex');
    expect(links[0].memoryTiers).toContain('L3');
    expect(links[1].forgeFiles).toContain('rust-core/src/graph_studio.rs');
    expect(links[1].atlasNodeIds).toContain('studio');
  });
});
