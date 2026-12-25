// SPDX-License-Identifier: Apache-2.0
// Comprehensive offline Vitest suite for the Desktop Bounded Mission Runner & Verification Pipeline.

import { describe, expect, it } from 'vitest';
import { MissionEngine } from '../src/lib/utils/mission-engine';
import {
  MissionRunner,
  runMission,
  type RunnerTaskRecord
} from '../src/lib/utils/mission-runner';

function makeClock(start = 1_700_000_000): () => number {
  let current = start;
  return () => {
    current += 1;
    return current;
  };
}

function makeTask(id: string, overrides: Partial<RunnerTaskRecord> = {}): RunnerTaskRecord {
  return {
    id,
    title: `Task ${id}`,
    command_kind: 'shell',
    payload: `run ${id}`,
    depends_on: [],
    assigned_agent: 'agent-1',
    state: 'pending',
    output_preview: '',
    verified: false,
    updated_at_unix: 1_700_000_000,
    ...overrides
  };
}

describe('MissionRunner end-to-end happy path', () => {
  it('runs plan -> DAG dispatch -> execute -> verify -> completed deterministically', async () => {
    const engine = new MissionEngine({ clock: makeClock() });
    const created = engine.createMission({
      id: 'omg-20-happy',
      objective: 'Run full diamond DAG and verify',
      request_budget: 10,
      token_budget: 10_000
    });
    expect(created.ok).toBe(true);

    const executedOrder: string[] = [];
    const stepKinds: string[] = [];

    const runner = new MissionRunner(engine);
    const result = await runner.run('omg-20-happy', {
      plan: [
        makeTask('d', { depends_on: ['b', 'c'] }),
        makeTask('c', { depends_on: ['a'] }),
        makeTask('b', { depends_on: ['a'] }),
        makeTask('a')
      ],
      maxSteps: 10,
      maxDefectRetries: 2,
      executor: ({ task }) => {
        executedOrder.push(task.id);
        return {
          status: 'ok',
          verified: true,
          outputPreview: `completed ${task.id}`,
          budgetDelta: { requests: 1, tokens: 500 }
        };
      },
      verifier: ({ tasks }) => {
        const allOk = tasks.every((t) => t.state === 'completed' && t.verified);
        return allOk
          ? {
              passed: true,
              summary: `verified ${tasks.length} tasks`,
              budgetDelta: { requests: 1, tokens: 250 }
            }
          : { passed: false, reason: 'not all tasks verified' };
      },
      onStep: (ev) => stepKinds.push(ev.kind)
    });

    expect(result.status).toBe('completed');
    expect(result.errorCode).toBeNull();
    expect(result.mission.state).toBe('completed');
    expect(result.mission.requests_used).toBe(5);
    expect(result.mission.tokens_used).toBe(2_250);
    expect(result.stepsExecuted).toBe(5); // 4 tasks + 1 verifier step
    expect(result.defectRetriesUsed).toBe(0);
    expect(result.verificationSummary).toBe('verified 4 tasks');
    expect(result.checkpointsCreated).toBeGreaterThanOrEqual(2);
    expect(executedOrder).toEqual(['a', 'b', 'c', 'd']);
    expect(stepKinds).toContain('plan');
    expect(stepKinds).toContain('dispatch');
    expect(stepKinds).toContain('execute');
    expect(stepKinds).toContain('complete');
  });

  it('completes cleanly with default verifier when all tasks are verified', async () => {
    const engine = new MissionEngine({ clock: makeClock() });
    engine.createMission({
      id: 'omg-20-default-verify',
      objective: 'Verify default completion check'
    });

    const res = await runMission(engine, 'omg-20-default-verify', {
      plan: [makeTask('only')],
      executor: () => ({ status: 'ok', verified: true, outputPreview: 'done' })
    });

    expect(res.status).toBe('completed');
    expect(res.mission.state).toBe('completed');
  });
});

describe('MissionRunner Shield approval gating', () => {
  it('fails closed to waiting_approval for requires_approval=true tasks and resumes only when approved', async () => {
    const engine = new MissionEngine({ clock: makeClock() });
    engine.createMission({
      id: 'omg-20-shield-task',
      objective: 'Gate privileged task behind Shield approval',
      request_budget: 10,
      token_budget: 10_000
    });

    const executed: string[] = [];
    const runner = new MissionRunner(engine);

    // First run without approval: task 'a' runs, task 'b' pauses before executing.
    const paused = await runner.run('omg-20-shield-task', {
      plan: [
        makeTask('a'),
        makeTask('b', { depends_on: ['a'], requires_approval: true })
      ],
      approvalGranted: false,
      executor: ({ task }) => {
        executed.push(task.id);
        return { status: 'ok', verified: true, budgetDelta: { requests: 1, tokens: 100 } };
      }
    });

    expect(paused.status).toBe('waiting_approval');
    expect(paused.errorCode).toBe('APPROVAL_REQUIRED');
    expect(paused.mission.state).toBe('waiting_approval');
    expect(paused.pendingApprovalTaskIds).toEqual(['b']);
    expect(executed).toEqual(['a']); // 'b' was NEVER executed

    // Attempting to resume without explicit approval still fails closed.
    const stillBlocked = await runner.run('omg-20-shield-task', {
      approvalGranted: false,
      executor: ({ task }) => {
        executed.push(task.id);
        return { status: 'ok', verified: true };
      }
    });
    expect(stillBlocked.status).toBe('waiting_approval');
    expect(stillBlocked.errorCode).toBe('APPROVAL_REQUIRED');
    expect(executed).toEqual(['a']);

    // Resuming with approvalGranted=true but empty approverId fails closed.
    const missingApprover = await runner.run('omg-20-shield-task', {
      approvalGranted: true,
      approverId: '   ',
      executor: ({ task }) => {
        executed.push(task.id);
        return { status: 'ok', verified: true };
      }
    });
    expect(missingApprover.status).toBe('waiting_approval');
    expect(missingApprover.errorCode).toBe('APPROVAL_REQUIRED');
    expect(executed).toEqual(['a']);

    // Resuming with explicit approval and valid approverId completes cleanly.
    const resumed = await runner.run('omg-20-shield-task', {
      approvalGranted: true,
      approverId: 'shield-admin-1',
      executor: ({ task }) => {
        executed.push(task.id);
        return { status: 'ok', verified: true, budgetDelta: { requests: 1, tokens: 100 } };
      }
    });

    expect(resumed.status).toBe('completed');
    expect(resumed.mission.state).toBe('completed');
    expect(executed).toEqual(['a', 'b']);
    expect(resumed.mission.requests_used).toBe(2);
    expect(resumed.mission.tokens_used).toBe(200);
  });

  it('pauses cleanly when executor requests confirmation via needs_approval', async () => {
    const engine = new MissionEngine({ clock: makeClock() });
    engine.createMission({
      id: 'omg-20-shield-exec',
      objective: 'Dynamic approval requested by executor'
    });

    let calls = 0;
    const paused = await runMission(engine, 'omg-20-shield-exec', {
      plan: [makeTask('deploy')],
      executor: () => {
        calls += 1;
        return {
          status: 'needs_approval',
          reason: 'deploy modifies production manifest'
        };
      }
    });

    expect(paused.status).toBe('waiting_approval');
    expect(paused.errorCode).toBe('APPROVAL_REQUIRED');
    expect(paused.pendingApprovalTaskIds).toEqual(['deploy']);
    expect(calls).toBe(1);

    const resumed = await runMission(engine, 'omg-20-shield-exec', {
      approvalGranted: true,
      approverId: 'ops-lead',
      executor: () => {
        calls += 1;
        return { status: 'ok', verified: true, outputPreview: 'deployed' };
      }
    });

    expect(resumed.status).toBe('completed');
    expect(calls).toBe(2);
  });

  it('resets unexecuted parallel sibling tasks to pending when a non-last task requests needs_approval and resumes cleanly', async () => {
    const engine = new MissionEngine({ clock: makeClock() });
    engine.createMission({
      id: 'omg-20-shield-parallel',
      objective: 'Pause and resume parallel batch on needs_approval'
    });

    const firstLegCalls: string[] = [];
    const paused = await runMission(engine, 'omg-20-shield-parallel', {
      plan: [makeTask('a'), makeTask('b'), makeTask('c')],
      maxParallel: 3,
      executor: ({ task }) => {
        firstLegCalls.push(task.id);
        if (task.id === 'b') {
          return {
            status: 'needs_approval',
            reason: 'task b requires Shield sign-off'
          };
        }
        return { status: 'ok', verified: true, outputPreview: `done-${task.id}` };
      }
    });

    expect(paused.status).toBe('waiting_approval');
    expect(paused.errorCode).toBe('APPROVAL_REQUIRED');
    expect(paused.pendingApprovalTaskIds).toEqual(['b']);
    expect(firstLegCalls).toEqual(['a', 'b']);

    const tasksWhenPaused = engine.getTasks('omg-20-shield-parallel');
    expect(tasksWhenPaused.find((t) => t.id === 'a')?.state).toBe('completed');
    expect(tasksWhenPaused.find((t) => t.id === 'b')?.state).toBe('pending');
    expect(tasksWhenPaused.find((t) => t.id === 'c')?.state).toBe('pending');

    const secondLegCalls: string[] = [];
    const resumed = await runMission(engine, 'omg-20-shield-parallel', {
      approvalGranted: true,
      approverId: 'ops-lead',
      maxParallel: 3,
      executor: ({ task }) => {
        secondLegCalls.push(task.id);
        return { status: 'ok', verified: true, outputPreview: `done-${task.id}` };
      }
    });

    expect(resumed.status).toBe('completed');
    expect(resumed.mission.state).toBe('completed');
    expect(secondLegCalls).toEqual(['b', 'c']);
    const finalTasks = engine.getTasks('omg-20-shield-parallel');
    expect(finalTasks.every((t) => t.state === 'completed' && t.verified)).toBe(true);
  });
});

describe('MissionRunner bounded retries, step caps, and budget guards', () => {
  it('retries failed verification defects up to maxDefectRetries and then succeeds', async () => {
    const engine = new MissionEngine({ clock: makeClock() });
    engine.createMission({
      id: 'omg-20-retry-pass',
      objective: 'Recover from defect during verification'
    });

    let execCount = 0;
    let verifyCount = 0;
    const res = await runMission(engine, 'omg-20-retry-pass', {
      plan: [makeTask('build')],
      maxSteps: 10,
      maxDefectRetries: 2,
      executor: () => {
        execCount += 1;
        return { status: 'ok', verified: true, outputPreview: `build-${execCount}` };
      },
      verifier: () => {
        verifyCount += 1;
        if (verifyCount === 1) {
          return {
            passed: false,
            reason: 'lint error in build-1',
            retryable: true,
            defectTaskIds: ['build']
          };
        }
        return { passed: true, summary: 'lint clean on retry' };
      }
    });

    expect(res.status).toBe('completed');
    expect(execCount).toBe(2);
    expect(verifyCount).toBe(2);
    expect(res.defectRetriesUsed).toBe(1);
    expect(res.verificationSummary).toBe('lint clean on retry');
  });

  it('fails closed with DEFECT_RETRY_EXHAUSTED when task retries exceed maxDefectRetries', async () => {
    const engine = new MissionEngine({ clock: makeClock() });
    engine.createMission({
      id: 'omg-20-retry-exhaust',
      objective: 'Stop infinite defect loop'
    });

    let attempts = 0;
    const res = await runMission(engine, 'omg-20-retry-exhaust', {
      plan: [makeTask('flaky')],
      maxSteps: 20,
      maxDefectRetries: 2,
      executor: () => {
        attempts += 1;
        return { status: 'fail', reason: `failure #${attempts}`, retryable: true };
      }
    });

    expect(res.status).toBe('failed');
    expect(res.errorCode).toBe('DEFECT_RETRY_EXHAUSTED');
    expect(res.mission.state).toBe('failed');
    expect(attempts).toBe(3); // initial + 2 retries
    expect(res.defectRetriesUsed).toBe(2);
    expect(res.events.some((e) => e.to_state === 'failed')).toBe(true);
  });

  it('fails closed with STEP_CAP_EXCEEDED when maxSteps is reached', async () => {
    const engine = new MissionEngine({ clock: makeClock() });
    engine.createMission({
      id: 'omg-20-step-cap',
      objective: 'Enforce strict step cap'
    });

    const executed: string[] = [];
    const res = await runMission(engine, 'omg-20-step-cap', {
      plan: [
        makeTask('t1'),
        makeTask('t2', { depends_on: ['t1'] }),
        makeTask('t3', { depends_on: ['t2'] }),
        makeTask('t4', { depends_on: ['t3'] })
      ],
      maxSteps: 2,
      executor: ({ task }) => {
        executed.push(task.id);
        return { status: 'ok', verified: true };
      }
    });

    expect(res.status).toBe('failed');
    expect(res.errorCode).toBe('STEP_CAP_EXCEEDED');
    expect(res.mission.state).toBe('failed');
    expect(res.stepsExecuted).toBe(2);
    expect(executed).toEqual(['t1', 't2']);
  });

  it('fails closed to blocked on MissionEngine request/token budget exhaustion', async () => {
    const engine = new MissionEngine({ clock: makeClock() });
    engine.createMission({
      id: 'omg-20-budget-cap',
      objective: 'Enforce hard request and token budgets',
      request_budget: 2,
      token_budget: 500
    });

    const res = await runMission(engine, 'omg-20-budget-cap', {
      plan: [
        makeTask('t1'),
        makeTask('t2', { depends_on: ['t1'] })
      ],
      executor: ({ task }) => ({
        status: 'ok',
        verified: true,
        budgetDelta: task.id === 't1' ? { requests: 1, tokens: 300 } : { requests: 1, tokens: 300 }
      })
    });

    expect(res.status).toBe('blocked');
    expect(res.errorCode).toBe('TOKEN_BUDGET_EXCEEDED');
    expect(res.mission.state).toBe('blocked');
    // First task succeeded within budget; second tripped token cap and was not charged over limit.
    expect(res.mission.requests_used).toBe(1);
    expect(res.mission.tokens_used).toBe(300);
    expect(res.events.some((e) => e.to_state === 'blocked')).toBe(true);
  });

  it('fails closed to blocked on invalid cyclic DAG plans', async () => {
    const engine = new MissionEngine({ clock: makeClock() });
    engine.createMission({
      id: 'omg-20-cycle',
      objective: 'Reject cyclic plan'
    });

    const res = await runMission(engine, 'omg-20-cycle', {
      plan: [
        makeTask('a', { depends_on: ['b'] }),
        makeTask('b', { depends_on: ['a'] })
      ],
      executor: () => ({ status: 'ok', verified: true })
    });

    expect(res.status).toBe('blocked');
    expect(res.errorCode).toBe('CYCLE_DETECTED');
    expect(res.mission.state).toBe('blocked');
  });
});

describe('MissionRunner snapshot checkpointing & restart/resume', () => {
  it('resumes cleanly across exportSnapshot() / importSnapshot() without losing task state, verification, or budgets', async () => {
    const engineA = new MissionEngine({ clock: makeClock() });
    engineA.createMission({
      id: 'omg-20-snap',
      objective: 'Checkpoint across restart',
      request_budget: 10,
      token_budget: 5_000
    });

    const seenOnA: string[] = [];
    const firstLeg = await runMission(engineA, 'omg-20-snap', {
      plan: [
        makeTask('step-1'),
        makeTask('step-2', { depends_on: ['step-1'], requires_approval: true }),
        makeTask('step-3', { depends_on: ['step-2'] })
      ],
      approvalGranted: false,
      executor: ({ task }) => {
        seenOnA.push(task.id);
        return {
          status: 'ok',
          verified: true,
          outputPreview: `done-${task.id}`,
          budgetDelta: { requests: 1, tokens: 400 }
        };
      }
    });

    expect(firstLeg.status).toBe('waiting_approval');
    expect(seenOnA).toEqual(['step-1']);
    const snapshot = engineA.exportSnapshot();

    // Cold-start a brand-new MissionEngine via MissionRunner.resumeFromSnapshot.
    const seenOnB: string[] = [];
    const resumed = await MissionRunner.resumeFromSnapshot('omg-20-snap', {
      snapshot,
      approvalGranted: true,
      approverId: 'reviewer-2',
      executor: ({ task }) => {
        seenOnB.push(task.id);
        return {
          status: 'ok',
          verified: true,
          outputPreview: `done-${task.id}`,
          budgetDelta: { requests: 1, tokens: 300 }
        };
      },
      verifier: ({ tasks }) => {
        const allOk = tasks.every((t) => t.state === 'completed' && t.verified);
        return allOk
          ? { passed: true, summary: 'snapshot resume verified' }
          : { passed: false, reason: 'not all tasks verified after resume' };
      }
    });

    expect(resumed.ok).toBe(true);
    if (!resumed.ok) return;

    expect(resumed.result.status).toBe('completed');
    expect(resumed.result.mission.state).toBe('completed');
    // step-1 must NOT have been re-executed after import.
    expect(seenOnB).toEqual(['step-2', 'step-3']);
    // Budget counters accumulated across both engine instances.
    expect(resumed.result.mission.requests_used).toBe(3);
    expect(resumed.result.mission.tokens_used).toBe(1_000);
    // Task verification status preserved.
    const tasks = resumed.engine.getTasks('omg-20-snap');
    expect(tasks.every((t) => t.state === 'completed' && t.verified)).toBe(true);
    expect(tasks.find((t) => t.id === 'step-1')?.output_preview).toBe('done-step-1');
  });

  it('rejects corrupted snapshot payloads fail-closed', async () => {
    const res = await MissionRunner.resumeFromSnapshot('missing', {
      snapshot: '{not valid json',
      executor: () => ({ status: 'ok', verified: true })
    });

    expect(res.ok).toBe(false);
    if (!res.ok) {
      expect(res.code).toBe('SNAPSHOT_INVALID_JSON');
    }
  });
});
