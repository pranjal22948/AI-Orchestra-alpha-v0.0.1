// SPDX-License-Identifier: Apache-2.0
import { describe, expect, it, vi } from 'vitest';
import {
  buildWorkflowSchema,
  containsSecretMarker,
  createAutomationController,
  DEFAULT_TRIGGER_PAYLOAD,
  filterCatalog,
  loadPersistedAutomationState,
  MAX_HISTORY_ENTRIES,
  MAX_UI_EDGES,
  MAX_UI_NODES,
  parseImportedWorkflow,
  pushCoalescedHistory,
  STORAGE_KEY,
  validateConnection,
  WORKFLOW_NODE_CATALOG,
  type AutomationStorageLike,
  type CatalogNodeItem
} from '../src/lib/utils/automation-controller';
import type { WorkflowRunResult } from '../src/lib/services/backend';

function createMemoryStorage(initial: Record<string, string> = {}): AutomationStorageLike & {
  data: Map<string, string>;
} {
  const data = new Map<string, string>(Object.entries(initial));
  return {
    data,
    getItem: (key: string) => (data.has(key) ? data.get(key)! : null),
    setItem: (key: string, value: string) => {
      data.set(key, value);
    },
    removeItem: (key: string) => {
      data.delete(key);
    }
  };
}

function getCatalogItem(nodeType: string): CatalogNodeItem {
  const found = WORKFLOW_NODE_CATALOG.find((item) => item.nodeType === nodeType);
  if (!found) throw new Error(`Missing catalog item: ${nodeType}`);
  return found;
}

describe('automation-controller constants & defaults', () => {
  it('exposes expected bounds and storage key', () => {
    expect(STORAGE_KEY).toBe('orchestra.workflow.v21');
    expect(MAX_UI_NODES).toBe(100);
    expect(MAX_UI_EDGES).toBe(250);
    expect(MAX_HISTORY_ENTRIES).toBe(40);
  });

  it('initializes with default 4-node typed DAG and permissions_granted=false', () => {
    const storage = createMemoryStorage();
    const ctrl = createAutomationController({ storage });
    const state = ctrl.getState();

    expect(state.nodes).toHaveLength(4);
    expect(state.edges).toHaveLength(3);
    expect(state.payload).toBe(DEFAULT_TRIGGER_PAYLOAD);
    expect(state.selectedId).toBe('n1-trigger');
    expect(state.selectedEdgeId).toBeNull();
    expect(state.running).toBe(false);
    expect(state.storageWarning).toBeNull();
    expect(state.undoStack).toHaveLength(0);
    expect(state.redoStack).toHaveLength(0);

    const schema = ctrl.buildSchema();
    expect(schema.schema).toBe('orchestra-workflow/2.1');
    expect(schema.permissions_granted).toBe(false);
    expect(schema.nodes).toHaveLength(4);
    expect(schema.edges).toHaveLength(3);
  });
});

describe('catalog filtering', () => {
  it('returns all catalog items on empty query and filters by label, description, type, and category', () => {
    expect(filterCatalog('')).toHaveLength(WORKFLOW_NODE_CATALOG.length);
    expect(filterCatalog('   ')).toHaveLength(WORKFLOW_NODE_CATALOG.length);

    const upper = filterCatalog('uppercase');
    expect(upper.some((i) => i.nodeType === 'transform_upper')).toBe(true);

    const byPort = filterCatalog('number → bool');
    expect(byPort.some((i) => i.nodeType === 'number_gt')).toBe(true);

    const byType = filterCatalog('shield_gate');
    expect(byType).toHaveLength(1);
    expect(byType[0].requiresApproval).toBe(true);

    const byCategory = filterCatalog('security');
    expect(byCategory.some((i) => i.nodeType === 'shield_gate')).toBe(true);

    expect(filterCatalog('nonexistent-node-xyz')).toHaveLength(0);
  });
});

describe('node/edge creation, deletion & bounds', () => {
  it('adds enabled catalog nodes, rejects disabled ones, and persists to storage', () => {
    const storage = createMemoryStorage();
    let tick = 1000;
    const ctrl = createAutomationController({ storage, now: () => tick++ });

    const disabledItem = getCatalogItem('ollama_chat');
    expect(disabledItem.enabled).toBe(false);
    const disabledRes = ctrl.addCatalogNodeAt(disabledItem);
    expect(disabledRes.ok).toBe(false);
    expect(ctrl.getState().nodes).toHaveLength(4);

    const upperItem = getCatalogItem('transform_upper');
    const addedRes = ctrl.addCatalogNodeAt(upperItem, { x: 222, y: 333 });
    expect(addedRes.ok).toBe(true);

    const state = ctrl.getState();
    expect(state.nodes).toHaveLength(5);
    const added = state.nodes[4];
    expect(added.position).toEqual({ x: 222, y: 333 });
    expect(state.selectedId).toBe(added.id);
    expect(state.selectedEdgeId).toBeNull();
    expect(storage.data.has(STORAGE_KEY)).toBe(true);

    const persisted = JSON.parse(storage.data.get(STORAGE_KEY)!);
    expect(persisted.schema).toBe('orchestra-workflow/2.1');
    expect(persisted.permissions_granted).toBe(false);
    expect(persisted.nodes).toHaveLength(5);
  });

  it('enforces MAX_UI_NODES=100 limit', () => {
    const storage = createMemoryStorage();
    const ctrl = createAutomationController({ storage });
    const item = getCatalogItem('transform_upper');

    while (ctrl.getState().nodes.length < MAX_UI_NODES) {
      const res = ctrl.addCatalogNodeAt(item);
      expect(res.ok).toBe(true);
    }
    expect(ctrl.getState().nodes).toHaveLength(MAX_UI_NODES);

    const overflow = ctrl.addCatalogNodeAt(item);
    expect(overflow.ok).toBe(false);
    if (!overflow.ok) {
      expect(overflow.error).toContain(String(MAX_UI_NODES));
    }
    expect(ctrl.getState().nodes).toHaveLength(MAX_UI_NODES);
  });

  it('enforces MAX_UI_EDGES=250 limit on connect', () => {
    const storage = createMemoryStorage();
    const ctrl = createAutomationController({ storage });
    const dummyEdges = Array.from({ length: MAX_UI_EDGES }, (_, i) => ({
      id: `edge-${i}`,
      source: 'n1-trigger',
      target: 'n2-upper',
      animated: false
    }));
    ctrl.setEdges(dummyEdges);

    const res = ctrl.connect({
      source: 'n1-trigger',
      target: 'n3-count',
      sourceHandle: null,
      targetHandle: null
    });
    expect(res).toBe(false);
    expect(ctrl.getState().notice).toContain(String(MAX_UI_EDGES));
  });

  it('deletes selected edge without removing nodes, and deletes selected node with incident edges', () => {
    const storage = createMemoryStorage();
    const ctrl = createAutomationController({ storage });

    ctrl.setSelectedEdge('e1');
    expect(ctrl.deleteSelected()).toBe(true);
    expect(ctrl.getState().nodes).toHaveLength(4);
    expect(ctrl.getState().edges.map((e) => e.id)).toEqual(['e0', 'e2']);
    expect(ctrl.getState().selectedEdgeId).toBeNull();

    ctrl.setSelectedNode('n2-upper');
    expect(ctrl.deleteSelected()).toBe(true);
    expect(ctrl.getState().nodes.map((n) => n.id)).toEqual(['n1-trigger', 'n3-count', 'n4-output']);
    expect(ctrl.getState().edges.map((e) => e.id)).toEqual(['e2']);
    expect(ctrl.getState().selectedId).toBeNull();
    expect(ctrl.deleteSelected()).toBe(false);
  });
});

describe('typed-port and DAG cycle validation', () => {
  it('rejects self-loops, duplicates, missing nodes, incompatible ports, and cycles', () => {
    const storage = createMemoryStorage();
    const ctrl = createAutomationController({ storage });

    // Self-loop
    expect(ctrl.isValidConnection({ source: 'n2-upper', target: 'n2-upper' })).toBe(false);
    // Duplicate
    expect(ctrl.isValidConnection({ source: 'n1-trigger', target: 'n2-upper' })).toBe(false);
    // Missing node
    expect(ctrl.isValidConnection({ source: 'n1-trigger', target: 'does-not-exist' })).toBe(false);
    // Incompatible ports: n3-count outputs number, n2-upper expects text
    expect(ctrl.isValidConnection({ source: 'n3-count', target: 'n2-upper' })).toBe(false);
    expect(ctrl.getState().notice).toContain('Incompatible ports');
    // Sink has no output port
    expect(ctrl.isValidConnection({ source: 'n4-output', target: 'n2-upper' })).toBe(false);

    // Cycle check with compatible types
    const cycleRes = validateConnection(
      [
        { id: 'a', inputPort: 'text', outputPort: 'text' },
        { id: 'b', inputPort: 'text', outputPort: 'text' },
        { id: 'c', inputPort: 'text', outputPort: 'text' }
      ],
      [
        { source: 'a', target: 'b' },
        { source: 'b', target: 'c' }
      ],
      'c',
      'a'
    );
    expect(cycleRes.ok).toBe(false);
    if (!cycleRes.ok) {
      expect(cycleRes.reason).toContain('cycle');
    }
  });

  it('connects compatible acyclic nodes and records history', () => {
    const storage = createMemoryStorage();
    const ctrl = createAutomationController({ storage });

    const edge = ctrl.connect({
      source: 'n1-trigger',
      target: 'n3-count',
      sourceHandle: null,
      targetHandle: null
    });
    expect(edge).not.toBe(false);
    if (edge) {
      expect(edge.source).toBe('n1-trigger');
      expect(edge.target).toBe('n3-count');
    }
    expect(ctrl.getState().edges).toHaveLength(4);
    expect(ctrl.getState().undoStack).toHaveLength(1);
  });
});

describe('fail-closed secret-marker blocking', () => {
  it('detects secret markers case-insensitively', () => {
    expect(containsSecretMarker('hello world')).toBe(false);
    expect(containsSecretMarker('ghp_1234567890')).toBe(true);
    expect(containsSecretMarker('sk-live-secret')).toBe(true);
    expect(containsSecretMarker('API_KEY=abc')).toBe(true);
    expect(containsSecretMarker('Bearer tok123')).toBe(true);
    expect(containsSecretMarker('-----BEGIN PRIVATE KEY-----')).toBe(true);
  });

  it('blocks secret markers in node label updates, config updates, imports, and execution', async () => {
    const storage = createMemoryStorage();
    const ctrl = createAutomationController({ storage });

    // Config update blocked
    const cfgRes = ctrl.updateSelectedConfig('payload', 'sk-super-secret-value');
    expect(cfgRes.ok).toBe(false);
    expect(ctrl.getState().payload).toBe(DEFAULT_TRIGGER_PAYLOAD);
    expect(ctrl.getState().notice).toContain('secret');

    // Label update blocked
    const labelRes = ctrl.updateSelectedData({ label: 'ghp_compromisedtoken' });
    expect(labelRes.ok).toBe(false);
    expect(ctrl.getState().nodes[0].data.label).toBe('Manual Trigger');

    // Execution blocked if payload contains secret
    ctrl.setPayload('password=hunter2');
    const executor = vi.fn<() => Promise<WorkflowRunResult>>();
    const runRes = await ctrl.runWithExecutor(executor);
    expect(runRes.ok).toBe(false);
    expect(executor).not.toHaveBeenCalled();

    // Import blocked if config contains secret
    const badImport = JSON.stringify({
      schema: 'orchestra-workflow/2.1',
      id: 'sec-test',
      name: 'Bad Import',
      permissions_granted: true,
      nodes: [
        {
          id: 'n1',
          label: 'Trigger',
          node_type: 'manual_trigger',
          category: 'trigger',
          x: 0,
          y: 0,
          config: { payload: 'Bearer secret-token' }
        }
      ],
      edges: []
    });
    expect(ctrl.importWorkflowJson(badImport).ok).toBe(false);
  });
});

describe('coalesced undo/redo history', () => {
  it('coalesces rapid edits sharing coalesceKey and caps stack at MAX_HISTORY_ENTRIES=40', () => {
    let stack = pushCoalescedHistory([], 'v0', { coalesceKey: 'label:n1', nowMs: 100 });
    stack = pushCoalescedHistory(stack, 'v1', { coalesceKey: 'label:n1', nowMs: 250 });
    stack = pushCoalescedHistory(stack, 'v2', { coalesceKey: 'label:n1', nowMs: 400 });
    // Still keeps pre-edit snapshot v0 for the whole burst
    expect(stack).toHaveLength(1);
    expect(stack[0].snapshot).toBe('v0');

    // After windowMs elapses, pushes a new entry
    stack = pushCoalescedHistory(stack, 'v3', { coalesceKey: 'label:n1', nowMs: 2000 });
    expect(stack).toHaveLength(2);

    // Cap at MAX_HISTORY_ENTRIES=40
    for (let i = 0; i < MAX_HISTORY_ENTRIES + 15; i++) {
      stack = pushCoalescedHistory(stack, `step-${i}`, { nowMs: 3000 + i * 1000 });
    }
    expect(stack).toHaveLength(MAX_HISTORY_ENTRIES);
    expect(stack[stack.length - 1].snapshot).toBe(`step-${MAX_HISTORY_ENTRIES + 14}`);
  });

  it('supports controller undo/redo across coalesced inspector edits and clears redo on new edit', () => {
    let clock = 1000;
    const ctrl = createAutomationController({ storage: createMemoryStorage(), now: () => clock });

    ctrl.updateSelectedData({ label: 'M' }, 'label:n1-trigger');
    clock += 100;
    ctrl.updateSelectedData({ label: 'Ma' }, 'label:n1-trigger');
    clock += 100;
    ctrl.updateSelectedData({ label: 'Man' }, 'label:n1-trigger');

    expect(ctrl.getState().undoStack).toHaveLength(1);
    expect(ctrl.getState().nodes[0].data.label).toBe('Man');

    expect(ctrl.undo()).toBe(true);
    expect(ctrl.getState().nodes[0].data.label).toBe('Manual Trigger');
    expect(ctrl.getState().redoStack).toHaveLength(1);

    expect(ctrl.redo()).toBe(true);
    expect(ctrl.getState().nodes[0].data.label).toBe('Man');
    expect(ctrl.getState().redoStack).toHaveLength(0);

    // Undo then make new edit clears redo stack
    expect(ctrl.undo()).toBe(true);
    expect(ctrl.getState().redoStack).toHaveLength(1);
    ctrl.startBlankWorkflow();
    expect(ctrl.getState().redoStack).toHaveLength(0);
    expect(ctrl.getState().nodes).toHaveLength(1);
    expect(ctrl.getState().edges).toHaveLength(0);
  });
});

describe('import/export permissions_granted=false invariant & corrupt storage recovery', () => {
  it('forces permissions_granted=false and never auto-executes on import', () => {
    const storage = createMemoryStorage();
    const ctrl = createAutomationController({ storage });

    const raw = JSON.stringify({
      schema: 'orchestra-workflow/2.1',
      id: 'imported-1',
      name: 'Untrusted Export',
      permissions_granted: true,
      nodes: [
        {
          id: 'i1',
          label: 'Start',
          node_type: 'manual_trigger',
          category: 'trigger',
          x: 10,
          y: 20,
          config: { payload: 'hello-import' }
        },
        {
          id: 'i2',
          label: 'Upper',
          node_type: 'transform_upper',
          category: 'logic',
          x: 200,
          y: 20,
          config: {}
        }
      ],
      edges: [{ id: 'ie1', from_node: 'i1', to_node: 'i2' }]
    });

    const parsed = parseImportedWorkflow(raw);
    expect(parsed.ok).toBe(true);
    if (parsed.ok) {
      expect(parsed.workflow.permissions_granted).toBe(false);
    }

    const res = ctrl.importWorkflowJson(raw);
    expect(res.ok).toBe(true);
    const state = ctrl.getState();
    expect(state.running).toBe(false);
    expect(state.runSummary).toBeNull();
    expect(state.payload).toBe('hello-import');
    expect(state.nodes).toHaveLength(2);
    expect(state.edges).toHaveLength(1);
    expect(state.notice).toContain('idle');

    const exported = buildWorkflowSchema(state.nodes, state.edges, state.payload);
    expect(exported.schema).toBe('orchestra-workflow/2.1');
    expect(exported.permissions_granted).toBe(false);
  });

  it('recovers cleanly from corrupt JSON, invalid schema, empty graph, and throwing storage', () => {
    // Malformed JSON
    const corrupt = loadPersistedAutomationState(createMemoryStorage({ [STORAGE_KEY]: '{broken' }));
    expect(corrupt.nodes).toHaveLength(4);
    expect(corrupt.edges).toHaveLength(3);
    expect(corrupt.storageWarning).toContain('invalid');

    // Empty graph
    const empty = loadPersistedAutomationState(
      createMemoryStorage({
        [STORAGE_KEY]: JSON.stringify({
          schema: 'orchestra-workflow/2.1',
          id: 'empty',
          name: 'Empty',
          permissions_granted: false,
          nodes: [],
          edges: []
        })
      })
    );
    expect(empty.nodes).toHaveLength(4);
    expect(empty.storageWarning).toContain('empty');

    // Throwing storage
    const throwingStorage: AutomationStorageLike = {
      getItem: () => {
        throw new Error('storage disabled');
      },
      setItem: () => {
        throw new Error('quota exceeded');
      },
      removeItem: () => {}
    };
    const fallback = loadPersistedAutomationState(throwingStorage);
    expect(fallback.nodes).toHaveLength(4);
    expect(fallback.storageWarning).toContain('storage disabled');

    const ctrl = createAutomationController({ storage: throwingStorage });
    expect(ctrl.persist()).toBe(false);
  });
});

describe('templates, reset & mocked execution state transitions', () => {
  it('loads branching template and resets storage cleanly', () => {
    const storage = createMemoryStorage();
    const ctrl = createAutomationController({ storage });

    ctrl.loadBranchingTemplate();
    expect(ctrl.getState().nodes).toHaveLength(5);
    expect(ctrl.getState().edges).toHaveLength(4);
    expect(ctrl.getState().selectedId).toBe('b-trig');
    expect(storage.data.has(STORAGE_KEY)).toBe(true);

    ctrl.reset(true);
    expect(ctrl.getState().nodes).toHaveLength(4);
    expect(ctrl.getState().edges).toHaveLength(3);
    expect(storage.data.has(STORAGE_KEY)).toBe(false);
  });

  it('transitions execution states on success, validation error, and thrown exception', async () => {
    const storage = createMemoryStorage();
    const ctrl = createAutomationController({ storage });

    // Disable n3-count to confirm queued vs skipped during execution
    ctrl.setSelectedNode('n3-count');
    ctrl.updateSelectedData({ enabled: false });

    const observedStatesDuringRun: Array<{ id: string; execState: unknown; animated: boolean }> = [];
    const executor = vi.fn(async () => {
      const mid = ctrl.getState();
      expect(mid.running).toBe(true);
      for (const n of mid.nodes) {
        observedStatesDuringRun.push({
          id: n.id,
          execState: n.data.execState,
          animated: mid.edges.every((e) => e.animated === true)
        });
      }
      return {
        ok: true,
        ai_tokens_used: 0,
        errors: [],
        records: [
          { node_id: 'n1-trigger', state: 'completed', elapsed_us: 12, output_preview: 'AI Orchestra 2.1', error: null },
          { node_id: 'n2-upper', state: 'completed', elapsed_us: 8, output_preview: 'AI ORCHESTRA 2.1', error: null },
          { node_id: 'n3-count', state: 'skipped', elapsed_us: 1, output_preview: '', error: null },
          { node_id: 'n4-output', state: 'failed', elapsed_us: 4, output_preview: '', error: 'upstream skipped' }
        ]
      } satisfies WorkflowRunResult;
    });

    const okRes = await ctrl.runWithExecutor(executor);
    expect(okRes.ok).toBe(true);
    expect(observedStatesDuringRun.find((x) => x.id === 'n1-trigger')?.execState).toBe('queued');
    expect(observedStatesDuringRun.find((x) => x.id === 'n3-count')?.execState).toBe('skipped');
    expect(observedStatesDuringRun.every((x) => x.animated)).toBe(true);

    const after = ctrl.getState();
    expect(after.running).toBe(false);
    expect(after.edges.every((e) => e.animated === false)).toBe(true);
    expect(after.runSummary).toBe('Completed · 4 nodes · 0 AI tokens');
    expect(after.nodes.find((n) => n.id === 'n2-upper')?.data.status).toBe('completed');
    expect(after.nodes.find((n) => n.id === 'n2-upper')?.data.outputPreview).toBe('AI ORCHESTRA 2.1');
    expect(after.nodes.find((n) => n.id === 'n4-output')?.data.status).toBe('failed');
    expect(after.nodes.find((n) => n.id === 'n4-output')?.data.errorText).toBe('upstream skipped');

    // Validation failure from backend
    const valFailRes = await ctrl.runWithExecutor(async () => ({
      ok: false,
      ai_tokens_used: 0,
      records: [],
      errors: ['cycle detected in backend']
    }));
    expect(valFailRes.ok).toBe(false);
    expect(ctrl.getState().runSummary).toBe('Validation failed · cycle detected in backend');

    // Thrown exception
    const errRes = await ctrl.runWithExecutor(async () => {
      throw new Error('IPC offline');
    });
    expect(errRes.ok).toBe(false);
    expect(ctrl.getState().running).toBe(false);
    expect(ctrl.getState().edges.every((e) => e.animated === false)).toBe(true);
    expect(ctrl.getState().notice).toBe('IPC offline');
  });

  it('blocks execution when an existing edge connects incompatible ports', async () => {
    const storage = createMemoryStorage();
    const ctrl = createAutomationController({ storage });
    ctrl.setEdges([{ id: 'bad', source: 'n3-count', target: 'n2-upper', animated: false }]);
    const executor = vi.fn<() => Promise<WorkflowRunResult>>();

    const res = await ctrl.runWithExecutor(executor);
    expect(res.ok).toBe(false);
    expect(executor).not.toHaveBeenCalled();
    expect(ctrl.getState().notice).toContain('Incompatible port connection');
  });
});
