// SPDX-License-Identifier: Apache-2.0
// Unit tests for Mission DAG Scheduler & Checkpoint State Machine.

import { describe, expect, it } from 'vitest';
import {
  MAX_CHECKPOINT_NOTE_LENGTH,
  MAX_TASKS_PER_MISSION,
  type MissionEventRecord,
  type MissionRecord,
  type MissionTaskRecord
} from '../src/lib/types/mission';
import {
  advanceMissionState,
  consumeMissionBudget,
  createMissionCheckpoint,
  rollbackToCheckpoint,
  selectRunnableTasks,
  validateMissionDag
} from '../src/lib/utils/mission-dag';

function makeMission(overrides: Partial<MissionRecord> = {}): MissionRecord {
  return {
    id: 'mission-omega-18',
    owner: 'owner-local',
    objective: 'Run deterministic mission DAG',
    project_scope: 'desktop-next',
    priority: 'normal',
    state: 'running',
    request_budget: 20,
    requests_used: 2,
    token_budget: 50_000,
    tokens_used: 1_500,
    permission_scope: 'workspace:write',
    acceptance_criteria: ['All DAG invariants enforced'],
    checkpoint_note: '',
    created_at_unix: 1_700_000_000,
    updated_at_unix: 1_700_000_000,
    ...overrides
  };
}

function makeTask(id: string, overrides: Partial<MissionTaskRecord> = {}): MissionTaskRecord {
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

describe('validateMissionDag', () => {
  it('accepts an empty task list', () => {
    const res = validateMissionDag([]);
    expect(res.ok).toBe(true);
    if (res.ok) {
      expect(res.orderedIds).toEqual([]);
      expect(res.orderedTasks).toEqual([]);
      expect(res.layers).toEqual([]);
    }
  });

  it('produces deterministic topological order and parallel layers for a diamond DAG', () => {
    const tasks = [
      makeTask('d', { depends_on: ['c', 'b'] }),
      makeTask('c', { depends_on: ['a'] }),
      makeTask('b', { depends_on: ['a'] }),
      makeTask('a')
    ];

    const res = validateMissionDag(tasks);
    expect(res.ok).toBe(true);
    if (res.ok) {
      expect(res.orderedIds).toEqual(['a', 'b', 'c', 'd']);
      expect(res.layers).toEqual([['a'], ['b', 'c'], ['d']]);
    }
  });

  it('rejects duplicate task IDs', () => {
    const res = validateMissionDag([makeTask('a'), makeTask('a')]);
    expect(res.ok).toBe(false);
    if (!res.ok) {
      expect(res.code).toBe('DUPLICATE_TASK_ID');
    }
  });

  it('rejects blank or padded task IDs', () => {
    const empty = validateMissionDag([makeTask('   ')]);
    expect(empty.ok).toBe(false);
    if (!empty.ok) {
      expect(empty.code).toBe('INVALID_TASK_ID');
    }

    const padded = validateMissionDag([makeTask(' task-a ')]);
    expect(padded.ok).toBe(false);
    if (!padded.ok) {
      expect(padded.code).toBe('INVALID_TASK_ID');
    }
  });

  it('rejects unknown depends_on targets', () => {
    const res = validateMissionDag([makeTask('a', { depends_on: ['ghost'] })]);
    expect(res.ok).toBe(false);
    if (!res.ok) {
      expect(res.code).toBe('UNKNOWN_DEPENDENCY');
    }
  });

  it('rejects self-dependencies', () => {
    const res = validateMissionDag([makeTask('a', { depends_on: ['a'] })]);
    expect(res.ok).toBe(false);
    if (!res.ok) {
      expect(res.code).toBe('SELF_DEPENDENCY');
    }
  });

  it('rejects cycles via topological sort', () => {
    const res = validateMissionDag([
      makeTask('a', { depends_on: ['c'] }),
      makeTask('b', { depends_on: ['a'] }),
      makeTask('c', { depends_on: ['b'] }),
      makeTask('root')
    ]);
    expect(res.ok).toBe(false);
    if (!res.ok) {
      expect(res.code).toBe('CYCLE_DETECTED');
      expect(res.details).toEqual(['a', 'b', 'c']);
    }
  });

  it('enforces MAX_TASKS_PER_MISSION (64)', () => {
    const atCap = Array.from({ length: MAX_TASKS_PER_MISSION }, (_, i) =>
      makeTask(`t-${String(i).padStart(2, '0')}`)
    );
    expect(validateMissionDag(atCap).ok).toBe(true);

    const overCap = [...atCap, makeTask('t-64')];
    const res = validateMissionDag(overCap);
    expect(res.ok).toBe(false);
    if (!res.ok) {
      expect(res.code).toBe('TASK_CAP_EXCEEDED');
    }
  });

  it('deduplicates repeated dependencies on the same task', () => {
    const tasks = [makeTask('a'), makeTask('b', { depends_on: ['a', 'a'] })];
    const res = validateMissionDag(tasks);
    expect(res.ok).toBe(true);
    if (res.ok) {
      expect(res.orderedIds).toEqual(['a', 'b']);
    }
  });
});

describe('selectRunnableTasks', () => {
  it('selects only parallel tasks whose dependencies are all completed and verified', () => {
    const mission = makeMission({ state: 'running' });
    const tasks = [
      makeTask('root', { state: 'completed', verified: true }),
      makeTask('branch-b', { depends_on: ['root'], state: 'pending' }),
      makeTask('branch-a', { depends_on: ['root'], state: 'ready' }),
      makeTask('unverified-parent', { state: 'completed', verified: false }),
      makeTask('blocked-child', { depends_on: ['unverified-parent'], state: 'pending' }),
      makeTask('join', { depends_on: ['branch-a', 'branch-b'], state: 'pending' }),
      makeTask('already-running', { state: 'running' })
    ];

    const res = selectRunnableTasks(mission, tasks);
    expect(res.ok).toBe(true);
    if (res.ok) {
      expect(res.taskIds).toEqual(['branch-a', 'branch-b']);
      expect(res.blockedTaskIds).toEqual(['blocked-child', 'join']);
      expect(res.completedTaskIds).toEqual(['root']);
    }
  });

  it('respects maxParallel limit deterministically', () => {
    const mission = makeMission({ state: 'running' });
    const tasks = [makeTask('c'), makeTask('a'), makeTask('b')];
    const res = selectRunnableTasks(mission, tasks, { maxParallel: 2 });
    expect(res.ok).toBe(true);
    if (res.ok) {
      expect(res.taskIds).toEqual(['a', 'b']);
    }
  });

  it('fails closed when mission is in waiting_approval, paused, or terminal state', () => {
    const tasks = [makeTask('a')];

    const waiting = selectRunnableTasks(makeMission({ state: 'waiting_approval' }), tasks);
    expect(waiting.ok).toBe(false);
    if (!waiting.ok) {
      expect(waiting.code).toBe('MISSION_NOT_RUNNABLE');
    }

    const paused = selectRunnableTasks(makeMission({ state: 'paused' }), tasks);
    expect(paused.ok).toBe(false);
    if (!paused.ok) {
      expect(paused.code).toBe('MISSION_NOT_RUNNABLE');
    }

    for (const terminal of ['completed', 'cancelled'] as const) {
      const term = selectRunnableTasks(makeMission({ state: terminal }), tasks);
      expect(term.ok).toBe(false);
      if (!term.ok) {
        expect(term.code).toBe('TERMINAL_MISSION_STATE');
      }
    }
  });

  it('fails closed on invalid mission ID or exhausted/invalid budget', () => {
    const tasks = [makeTask('a')];
    const badId = selectRunnableTasks(makeMission({ id: 'bad id!' }), tasks);
    expect(badId.ok).toBe(false);
    if (!badId.ok) {
      expect(badId.code).toBe('INVALID_MISSION_ID');
    }

    const overBudget = selectRunnableTasks(
      makeMission({ request_budget: 5, requests_used: 6 }),
      tasks
    );
    expect(overBudget.ok).toBe(false);
    if (!overBudget.ok) {
      expect(overBudget.code).toBe('REQUEST_BUDGET_EXCEEDED');
    }
  });
});

describe('advanceMissionState', () => {
  it('enforces waiting_approval -> running/ready approval gate fail-closed', () => {
    const mission = makeMission({ state: 'waiting_approval' });
    const events: MissionEventRecord[] = [];

    const deniedRunning = advanceMissionState(mission, 'running', events);
    expect(deniedRunning.ok).toBe(false);
    if (!deniedRunning.ok) {
      expect(deniedRunning.code).toBe('APPROVAL_REQUIRED');
    }

    const deniedReady = advanceMissionState(mission, 'ready', events, { approvalGranted: false });
    expect(deniedReady.ok).toBe(false);
    if (!deniedReady.ok) {
      expect(deniedReady.code).toBe('APPROVAL_REQUIRED');
    }

    const allowedRunning = advanceMissionState(
      mission,
      'running',
      events,
      { approvalGranted: true, reason: 'Operator approved step' },
      1_700_000_100
    );
    expect(allowedRunning.ok).toBe(true);
    if (allowedRunning.ok) {
      expect(allowedRunning.mission.state).toBe('running');
      expect(allowedRunning.requiresApproval).toBe(true);
      expect(allowedRunning.event).toEqual({
        id: 1,
        mission_id: mission.id,
        from_state: 'waiting_approval',
        to_state: 'running',
        reason: 'Operator approved step',
        ts_unix: 1_700_000_100
      });
      expect(allowedRunning.events).toHaveLength(1);
    }

    // Safety transitions remain allowed without approval.
    const paused = advanceMissionState(mission, 'paused', events);
    expect(paused.ok).toBe(true);
  });

  it('rejects transitions from terminal states and invalid transitions', () => {
    const events: MissionEventRecord[] = [];
    const completed = makeMission({ state: 'completed' });
    const fromCompleted = advanceMissionState(completed, 'running', events, {
      approvalGranted: true
    });
    expect(fromCompleted.ok).toBe(false);
    if (!fromCompleted.ok) {
      expect(fromCompleted.code).toBe('INVALID_TRANSITION');
    }

    const draft = makeMission({ state: 'draft' });
    const skipToRunning = advanceMissionState(draft, 'running', events);
    expect(skipToRunning.ok).toBe(false);
    if (!skipToRunning.ok) {
      expect(skipToRunning.code).toBe('INVALID_TRANSITION');
    }
  });

  it('blocks entering running when budget is exceeded but still allows pausing', () => {
    const events: MissionEventRecord[] = [];
    const exhausted = makeMission({
      state: 'ready',
      token_budget: 1000,
      tokens_used: 1200
    });

    const runRes = advanceMissionState(exhausted, 'running', events);
    expect(runRes.ok).toBe(false);
    if (!runRes.ok) {
      expect(runRes.code).toBe('TOKEN_BUDGET_EXCEEDED');
    }

    const pauseRes = advanceMissionState(exhausted, 'paused', events);
    expect(pauseRes.ok).toBe(true);
  });
});

describe('consumeMissionBudget', () => {
  it('consumes budget cleanly and returns updated remaining counters without mutating input', () => {
    const mission = makeMission({
      request_budget: 10,
      requests_used: 3,
      token_budget: 5000,
      tokens_used: 1000
    });

    const res = consumeMissionBudget(mission, { requests: 2, tokens: 500 }, 1_700_000_200);
    expect(res.ok).toBe(true);
    if (res.ok) {
      expect(res.mission.requests_used).toBe(5);
      expect(res.mission.tokens_used).toBe(1500);
      expect(res.remainingRequests).toBe(5);
      expect(res.remainingTokens).toBe(3500);
      expect(mission.requests_used).toBe(3);
      expect(mission.tokens_used).toBe(1000);
    }
  });

  it('blocks dispatch when request or token budget would be exceeded', () => {
    const mission = makeMission({
      request_budget: 5,
      requests_used: 4,
      token_budget: 1000,
      tokens_used: 900
    });

    const reqFail = consumeMissionBudget(mission, { requests: 2 });
    expect(reqFail.ok).toBe(false);
    if (!reqFail.ok) {
      expect(reqFail.code).toBe('REQUEST_BUDGET_EXCEEDED');
    }

    const tokFail = consumeMissionBudget(mission, { tokens: 101 });
    expect(tokFail.ok).toBe(false);
    if (!tokFail.ok) {
      expect(tokFail.code).toBe('TOKEN_BUDGET_EXCEEDED');
    }
  });

  it('rejects negative deltas and terminal mission states', () => {
    const neg = consumeMissionBudget(makeMission(), { requests: -1 });
    expect(neg.ok).toBe(false);
    if (!neg.ok) {
      expect(neg.code).toBe('INVALID_BUDGET_DELTA');
    }

    const term = consumeMissionBudget(makeMission({ state: 'cancelled' }), { requests: 1 });
    expect(term.ok).toBe(false);
    if (!term.ok) {
      expect(term.code).toBe('TERMINAL_MISSION_STATE');
    }
  });
});

describe('createMissionCheckpoint & rollbackToCheckpoint', () => {
  it('creates a validated checkpoint and rolls back mission, budget, and task snapshot with audit events', () => {
    const initialMission = makeMission({ state: 'ready', requests_used: 1, tokens_used: 200 });
    const initialTasks = [
      makeTask('a', { state: 'completed', verified: true, output_preview: 'ok' }),
      makeTask('b', { depends_on: ['a'], state: 'pending' })
    ];
    const events: MissionEventRecord[] = [];

    const cpRes = createMissionCheckpoint(
      initialMission,
      initialTasks,
      events,
      '  Verified task a before fan-out  ',
      1_700_000_300
    );
    expect(cpRes.ok).toBe(true);
    if (!cpRes.ok) return;

    expect(cpRes.checkpoint.note).toBe('Verified task a before fan-out');
    expect(cpRes.event.reason).toBe('checkpoint: Verified task a before fan-out');

    // Simulate forward progress followed by failure
    const progressedMission: MissionRecord = {
      ...cpRes.mission,
      state: 'failed',
      requests_used: 9,
      tokens_used: 9000,
      checkpoint_note: 'mutated later'
    };

    const rollbackRes = rollbackToCheckpoint(
      progressedMission,
      cpRes.checkpoint,
      cpRes.events,
      { reason: 'Restore clean pre-failure checkpoint' },
      1_700_000_400
    );
    expect(rollbackRes.ok).toBe(true);
    if (!rollbackRes.ok) return;

    expect(rollbackRes.mission.state).toBe('ready');
    expect(rollbackRes.mission.requests_used).toBe(1);
    expect(rollbackRes.mission.tokens_used).toBe(200);
    expect(rollbackRes.mission.checkpoint_note).toBe('Verified task a before fan-out');
    expect(rollbackRes.tasks).toEqual(initialTasks);
    expect(rollbackRes.events).toHaveLength(2);
    expect(rollbackRes.event.from_state).toBe('failed');
    expect(rollbackRes.event.to_state).toBe('ready');
  });

  it('rejects empty or oversized checkpoint notes', () => {
    const mission = makeMission();
    const tasks = [makeTask('a')];
    const empty = createMissionCheckpoint(mission, tasks, [], '   ');
    expect(empty.ok).toBe(false);
    if (!empty.ok) {
      expect(empty.code).toBe('EMPTY_NOTE');
    }

    const tooLong = createMissionCheckpoint(
      mission,
      tasks,
      [],
      'x'.repeat(MAX_CHECKPOINT_NOTE_LENGTH + 1)
    );
    expect(tooLong.ok).toBe(false);
    if (!tooLong.ok) {
      expect(tooLong.code).toBe('NOTE_TOO_LONG');
    }
  });

  it('fails closed on cross-mission rollback, terminal states, and unapproved waiting_approval exits', () => {
    const readyMission = makeMission({ state: 'ready' });
    const cpRes = createMissionCheckpoint(readyMission, [makeTask('a')], [], 'baseline');
    expect(cpRes.ok).toBe(true);
    if (!cpRes.ok) return;

    const otherMission = makeMission({ id: 'different-mission', state: 'failed' });
    const mismatch = rollbackToCheckpoint(otherMission, cpRes.checkpoint, cpRes.events);
    expect(mismatch.ok).toBe(false);
    if (!mismatch.ok) {
      expect(mismatch.code).toBe('CHECKPOINT_MISMATCH');
    }

    const completedMission = makeMission({ state: 'completed' });
    const terminal = rollbackToCheckpoint(completedMission, cpRes.checkpoint, cpRes.events);
    expect(terminal.ok).toBe(false);
    if (!terminal.ok) {
      expect(terminal.code).toBe('TERMINAL_MISSION_STATE');
    }

    const waitingMission = makeMission({ state: 'waiting_approval' });
    const denied = rollbackToCheckpoint(waitingMission, cpRes.checkpoint, cpRes.events);
    expect(denied.ok).toBe(false);
    if (!denied.ok) {
      expect(denied.code).toBe('APPROVAL_REQUIRED');
    }

    const approved = rollbackToCheckpoint(waitingMission, cpRes.checkpoint, cpRes.events, {
      approvalGranted: true
    });
    expect(approved.ok).toBe(true);
  });
});
