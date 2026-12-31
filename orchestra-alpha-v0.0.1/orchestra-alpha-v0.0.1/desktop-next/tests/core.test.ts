import { describe, expect, it } from 'vitest';
import { sanitizeConversationId } from '../src/lib/utils/sanitize';
import { executeWorkflow, submitChat } from '../src/lib/services/backend';

describe('sanitizeConversationId', () => {
  it('strips path traversal and unsafe chars', () => {
    expect(sanitizeConversationId('../../etc/passwd')).toBe('etc-passwd');
    expect(sanitizeConversationId('   ')).toBe('default');
    expect(sanitizeConversationId('My Chat #1!')).toBe('my-chat-1');
  });
});

describe('backend preview fallback', () => {
  it('computes deterministic multiplication without tokens', async () => {
    const res = await submitChat('Compute 42 * 13', 'automatic', 'qwen2.5:0.5b', 'balanced');
    expect(res.status).toBe('completed');
    expect(res.answer).toBe('546');
    expect(res.tokensUsed).toBe(0);
    expect(res.verification).toContain('verified');
  });

  it('fails closed for non-deterministic prompt without Tauri IPC', async () => {
    const res = await submitChat('Summarize this repo', 'automatic', 'qwen2.5:0.5b', 'balanced');
    expect(res.status).toBe('blocked');
    expect(res.verification).toContain('unverified');
  });

  it('executes exact zero-LLM orchestra-workflow/2.1 DAG', async () => {
    const res = await executeWorkflow({
      schema: 'orchestra-workflow/2.1',
      id: 'test-wf',
      name: 'Test',
      permissions_granted: false,
      nodes: [
        { id: 'n1', label: 'Start', node_type: 'manual_trigger', category: 'trigger', x: 0, y: 0, input_port: null, output_port: 'text', enabled: true, requires_approval: false, config: { payload: 'hello' } },
        { id: 'n2', label: 'Upper', node_type: 'transform_upper', category: 'logic', x: 200, y: 0, input_port: 'text', output_port: 'text', enabled: true, requires_approval: false, config: {} },
        { id: 'n3', label: 'Count', node_type: 'transform_count_chars', category: 'logic', x: 400, y: 0, input_port: 'text', output_port: 'any', enabled: true, requires_approval: false, config: {} }
      ],
      edges: [
        { id: 'e1', from_node: 'n1', to_node: 'n2' },
        { id: 'e2', from_node: 'n2', to_node: 'n3' }
      ]
    });
    expect(res.ok).toBe(true);
    expect(res.ai_tokens_used).toBe(0);
    expect(res.records[1].output_preview).toBe('HELLO');
    expect(res.records[2].output_preview).toBe('5');
  });
});
