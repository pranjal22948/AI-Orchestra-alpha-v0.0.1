// SPDX-License-Identifier: Apache-2.0
// Comprehensive unit tests for the Mission Engine Runtime Controller.

import { describe, expect, it } from 'vitest';
import {
  MAX_REQUEST_BUDGET,
  MAX_TASKS_PER_MISSION,
  MAX_TOKEN_BUDGET,
  type MissionTaskRecord
} from '../src/lib/types/mission';
import {
  MISSION_ENGINE_SNAPSHOT_VERSION,
  MissionEngine
} from '../src/lib/utils/mission-engine';
import { SINGULARITY_SLASH_COMMANDS } from '../src/lib/utils/slash-commands';

function makeClock(start = 1_700_000_000): () => number {
  let current = start;
  return () => {
    current += 1;
    return current;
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

describe('MissionEngine lifecycle & Shield approval gating', () => {
  it('executes full draft -> planning -> ready -> running -> waiting_approval -> verifying -> completed lifecycle', () => {
    const engine = new MissionEngine({ clock: makeClock() });

    const created = engine.createMission({
      id: 'omega-19-full',
      objective: 'Verify full 12-state mission lifecycle',
      request_budget: 10,
      token_budget: 10_000
    });
    expect(created.ok).toBe(true);
    if (!created.ok) return;
    expect(created.value.state).toBe('draft');
    expect(engine.getActiveMissionId()).toBe('omega-19-full');

    const toPlanning = engine.advanceMission('omega-19-full', 'planning', { reason: 'draft plan' });
    expect(toPlanning.ok).toBe(true);
    if (!toPlanning.ok) return;
    expect(toPlanning.value.mission.state).toBe('planning');

    const toReady = engine.advanceMission('omega-19-full', 'ready', { reason: 'plan ready' });
    expect(toReady.ok).toBe(true);
    if (!toReady.ok) return;
    expect(toReady.value.mission.state).toBe('ready');

    const toRunning = engine.advanceMission('omega-19-full', 'running', { reason: 'start run' });
    expect(toRunning.ok).toBe(true);
    if (!toRunning.ok) return;
    expect(toRunning.value.mission.state).toBe('running');

    const reqApproval = engine.requestApproval('omega-19-full', 'Shield approval gate');
    expect(reqApproval.ok).toBe(true);
    if (!reqApproval.ok) return;
    expect(reqApproval.value.mission.state).toBe('waiting_approval');

    // Forward progress out of waiting_approval fails closed without approval
    const blockedResume = engine.advanceMission('omega-19-full', 'running');
    expect(blockedResume.ok).toBe(false);
    if (!blockedResume.ok) {
      expect(blockedResume.code).toBe('APPROVAL_REQUIRED');
    }

    // Empty approver ID fails closed
    const badApprover = engine.approveTransition('omega-19-full', 'running', '   ');
    expect(badApprover.ok).toBe(false);
    if (!badApprover.ok) {
      expect(badApprover.code).toBe('APPROVAL_REQUIRED');
    }

    // Explicit approval succeeds
    const approved = engine.approveTransition(
      'omega-19-full',
      'running',
      'reviewer-1',
      'verified safe'
    );
    expect(approved.ok).toBe(true);
    if (!approved.ok) return;
    expect(approved.value.mission.state).toBe('running');

    const verifying = engine.advanceMission('omega-19-full', 'verifying', { reason: 'run tests' });
    expect(verifying.ok).toBe(true);

    const completed = engine.advanceMission('omega-19-full', 'completed', { reason: 'all green' });
    expect(completed.ok).toBe(true);
    if (!completed.ok) return;
    expect(completed.value.mission.state).toBe('completed');

    // Terminal state rejects outgoing transitions
    const postTerminal = engine.advanceMission('omega-19-full', 'running');
    expect(postTerminal.ok).toBe(false);
    if (!postTerminal.ok) {
      expect(postTerminal.code).toBe('INVALID_TRANSITION');
    }

    const events = engine.getEvents('omega-19-full');
    expect(events.length).toBeGreaterThanOrEqual(8);
    expect(events[events.length - 1]?.to_state).toBe('completed');
  });

  it('enforces mission caps, ID validation, objective bounds, and budget caps', () => {
    const engine = new MissionEngine({ clock: makeClock(), maxMissions: 2 });

    expect(engine.createMission({ id: 'bad id!', objective: 'nope' }).ok).toBe(false);
    expect(engine.createMission({ id: 'm1', objective: '   ' }).ok).toBe(false);
    expect(
      engine.createMission({ id: 'm1', objective: 'ok', request_budget: MAX_REQUEST_BUDGET + 1 }).ok
    ).toBe(false);
    expect(
      engine.createMission({ id: 'm1', objective: 'ok', token_budget: MAX_TOKEN_BUDGET + 1 }).ok
    ).toBe(false);

    const tooManyTasks = Array.from({ length: MAX_TASKS_PER_MISSION + 1 }, (_, i) =>
      makeTask(`t-${i}`)
    );
    const overTaskCap = engine.createMission({
      id: 'm-tasks',
      objective: 'too many tasks',
      tasks: tooManyTasks
    });
    expect(overTaskCap.ok).toBe(false);
    if (!overTaskCap.ok) {
      expect(overTaskCap.code).toBe('TASK_CAP_EXCEEDED');
    }

    expect(engine.createMission({ id: 'm1', objective: 'first' }).ok).toBe(true);
    expect(engine.createMission({ id: 'm1', objective: 'dup' }).ok).toBe(false);
    expect(engine.createMission({ id: 'm2', objective: 'second' }).ok).toBe(true);

    const capHit = engine.createMission({ id: 'm3', objective: 'third' });
    expect(capHit.ok).toBe(false);
    if (!capHit.ok) {
      expect(capHit.code).toBe('MISSION_CAP_EXCEEDED');
    }
  });
});

describe('MissionEngine DAG scheduling, task tracking & budget exhaustion', () => {
  it('unlocks dependent tasks only after upstream tasks are completed and verified', () => {
    const engine = new MissionEngine({ clock: makeClock() });
    engine.createMission({
      id: 'dag-1',
      objective: 'Diamond DAG execution',
      request_budget: 5,
      token_budget: 5_000
    });

    const planRes = engine.setMissionPlan(
      'dag-1',
      [
        makeTask('d', { depends_on: ['b', 'c'] }),
        makeTask('c', { depends_on: ['a'] }),
        makeTask('b', { depends_on: ['a'] }),
        makeTask('a')
      ],
      { transitionToReady: true }
    );
    expect(planRes.ok).toBe(true);
    if (!planRes.ok) return;
    expect(planRes.value.mission.state).toBe('ready');
    expect(planRes.value.plan.layers).toEqual([['a'], ['b', 'c'], ['d']]);

    // Dispatch layer 1 ('a') -> transitions mission ready -> running
    const d1 = engine.dispatchNextTasks('dag-1', { budgetDelta: { requests: 1, tokens: 500 } });
    expect(d1.ok).toBe(true);
    if (!d1.ok) return;
    expect(d1.value.mission.state).toBe('running');
    expect(d1.value.dispatched.map((t) => t.id)).toEqual(['a']);

    // Completing 'a' unverified must NOT unlock 'b' and 'c'
    const cUnverified = engine.completeTask('dag-1', 'a', { verified: false });
    expect(cUnverified.ok).toBe(true);
    const blockedAfterUnverified = engine.getRunnableTasks('dag-1');
    expect(blockedAfterUnverified.ok).toBe(true);
    if (blockedAfterUnverified.ok) {
      expect(blockedAfterUnverified.value.taskIds).toEqual([]);
      expect(blockedAfterUnverified.value.blockedTaskIds).toEqual(['b', 'c', 'd']);
    }

    // Complete 'a' verified -> unlocks 'b' and 'c'
    const cVerified = engine.completeTask('dag-1', 'a', { verified: true, outputPreview: 'ok' });
    expect(cVerified.ok).toBe(true);
    const nextRunnable = engine.getRunnableTasks('dag-1');
    expect(nextRunnable.ok).toBe(true);
    if (nextRunnable.ok) {
      expect(nextRunnable.value.taskIds).toEqual(['b', 'c']);
      expect(nextRunnable.value.blockedTaskIds).toEqual(['d']);
    }

    // Dispatch parallel layer with maxParallel=1 then complete both
    const d2 = engine.dispatchNextTasks('dag-1', { maxParallel: 1 });
    expect(d2.ok).toBe(true);
    if (d2.ok) {
      expect(d2.value.dispatched.map((t) => t.id)).toEqual(['b']);
    }
    expect(engine.completeTask('dag-1', 'b', { verified: true }).ok).toBe(true);
    expect(engine.dispatchNextTasks('dag-1').ok).toBe(true);
    expect(engine.completeTask('dag-1', 'c', { verified: true }).ok).toBe(true);

    // Now 'd' is unlocked
    const dRunnable = engine.getRunnableTasks('dag-1');
    expect(dRunnable.ok).toBe(true);
    if (dRunnable.ok) {
      expect(dRunnable.value.taskIds).toEqual(['d']);
    }
  });

  it('rejects cyclic DAGs without mutating existing mission plan', () => {
    const engine = new MissionEngine({ clock: makeClock() });
    engine.createMission({ id: 'cyc-1', objective: 'Reject cycle', tasks: [makeTask('a')] });

    const res = engine.setMissionPlan('cyc-1', [
      makeTask('x', { depends_on: ['y'] }),
      makeTask('y', { depends_on: ['x'] })
    ]);
    expect(res.ok).toBe(false);
    if (!res.ok) {
      expect(res.code).toBe('CYCLE_DETECTED');
    }
    expect(engine.getTasks('cyc-1').map((t) => t.id)).toEqual(['a']);
  });

  it('enforces budget exhaustion and tracks task failure with optional mission failure', () => {
    const engine = new MissionEngine({ clock: makeClock() });
    engine.createMission({
      id: 'bud-1',
      objective: 'Budget guard test',
      request_budget: 2,
      token_budget: 1_000,
      tasks: [makeTask('t1')]
    });
    engine.advanceMission('bud-1', 'ready');
    engine.advanceMission('bud-1', 'running');

    const ok1 = engine.consumeBudget('bud-1', { requests: 1, tokens: 600 });
    expect(ok1.ok).toBe(true);

    const overReq = engine.consumeBudget('bud-1', { requests: 2, tokens: 100 });
    expect(overReq.ok).toBe(false);
    if (!overReq.ok) {
      expect(overReq.code).toBe('REQUEST_BUDGET_EXCEEDED');
    }

    const overTok = engine.consumeBudget('bud-1', { requests: 0, tokens: 500 });
    expect(overTok.ok).toBe(false);
    if (!overTok.ok) {
      expect(overTok.code).toBe('TOKEN_BUDGET_EXCEEDED');
    }

    // Prior usage unchanged after rejected deltas
    expect(engine.getMission('bud-1')?.requests_used).toBe(1);
    expect(engine.getMission('bud-1')?.tokens_used).toBe(600);

    const failed = engine.failTask('bud-1', 't1', {
      outputPreview: 'exit 1',
      failMission: true,
      reason: 'boom'
    });
    expect(failed.ok).toBe(true);
    if (failed.ok) {
      expect(failed.value.task.state).toBe('failed');
      expect(failed.value.mission.state).toBe('failed');
    }
  });
});

describe('MissionEngine checkpoints & verified rollback', () => {
  it('restores mission state, budgets, and task DAG snapshot, and enforces approval gating', () => {
    const engine = new MissionEngine({ clock: makeClock(), maxCheckpointsPerMission: 3 });
    engine.createMission({
      id: 'cp-1',
      objective: 'Checkpoint recovery test',
      request_budget: 10,
      token_budget: 10_000,
      tasks: [makeTask('a'), makeTask('b', { depends_on: ['a'] })]
    });
    engine.advanceMission('cp-1', 'ready');
    engine.advanceMission('cp-1', 'running');
    engine.consumeBudget('cp-1', { requests: 2, tokens: 2_000 });

    const cp = engine.createCheckpoint('cp-1', 'before-risky-step');
    expect(cp.ok).toBe(true);

    // Mutate after checkpoint
    engine.completeTask('cp-1', 'a', { verified: true });
    engine.consumeBudget('cp-1', { requests: 3, tokens: 3_000 });
    engine.requestApproval('cp-1', 'need approval');

    // Rolling back from waiting_approval -> running requires explicit approval
    const blockedRb = engine.rollback('cp-1', { checkpointNote: 'before-risky-step' });
    expect(blockedRb.ok).toBe(false);
    if (!blockedRb.ok) {
      expect(blockedRb.code).toBe('APPROVAL_REQUIRED');
    }

    const okRb = engine.rollback('cp-1', {
      checkpointNote: 'before-risky-step',
      approvalGranted: true,
      approverId: 'lead-1'
    });
    expect(okRb.ok).toBe(true);
    if (!okRb.ok) return;
    expect(okRb.value.mission.state).toBe('running');
    expect(okRb.value.mission.requests_used).toBe(2);
    expect(okRb.value.mission.tokens_used).toBe(2_000);
    expect(okRb.value.tasks.find((t) => t.id === 'a')?.state).toBe('pending');
    expect(okRb.value.tasks.find((t) => t.id === 'a')?.verified).toBe(false);
  });
});

describe('MissionEngine 16 Singularity slash commands & bounded audit log', () => {
  it('enforces permission scopes, supports all 16 commands, and allows /stop in read-only mode', () => {
    const engine = new MissionEngine({ clock: makeClock(), maxEventsPerMission: 10 });
    const fullContext = {
      isDesktop: true,
      approvalGranted: true,
      online: true,
      readOnlyMode: false
    };

    // Unknown command rejected
    const unknown = engine.executeSlashCommand('/doesnotexist', fullContext);
    expect(unknown.ok).toBe(false);
    if (!unknown.ok) expect(unknown.code).toBe('unknown_command');

    // /goal creates draft mission
    const goal = engine.executeSlashCommand('/goal Ship Mission Engine Controller', fullContext);
    expect(goal.ok).toBe(true);
    if (!goal.ok) return;
    expect(goal.value.mission?.state).toBe('draft');
    const id = goal.value.activeMissionId!;

    // /goal missing args blocked
    const goalEmpty = engine.executeSlashCommand('/goal', fullContext);
    expect(goalEmpty.ok).toBe(false);
    if (!goalEmpty.ok) expect(goalEmpty.code).toBe('MISSING_ARGS');

    // Permission checks
    const testNoDesktop = engine.executeSlashCommand('/test unit', { isDesktop: false });
    expect(testNoDesktop.ok).toBe(false);
    if (!testNoDesktop.ok) expect(testNoDesktop.code).toBe('DESKTOP_ONLY_REQUIRED');

    const rollbackNoApproval = engine.executeSlashCommand('/rollback', {
      isDesktop: true,
      approvalGranted: false
    });
    expect(rollbackNoApproval.ok).toBe(false);
    if (!rollbackNoApproval.ok) expect(rollbackNoApproval.code).toBe('APPROVAL_REQUIRED');

    const researchOffline = engine.executeSlashCommand('/research dag', {
      online: false,
      allowOfflineLocal: false
    });
    expect(researchOffline.ok).toBe(false);
    if (!researchOffline.ok) expect(researchOffline.code).toBe('OFFLINE_BLOCKED');

    const learnReadOnly = engine.executeSlashCommand('/learn note', { readOnlyMode: true });
    expect(learnReadOnly.ok).toBe(false);
    if (!learnReadOnly.ok) expect(learnReadOnly.code).toBe('READ_ONLY_MODE');

    // Exercise remaining commands deterministically
    const sequence = [
      '/plan outline DAG',
      '/teamwork delegate audit',
      '/learn verified transition table',
      '/review mission-engine',
      '/test mission_engine',
      '/debug check events',
      '/research vitest patterns',
      '/build desktop-next',
      '/benchmark cold-start',
      '/checkpoint safe-point',
      '/optimize bundle',
      '/audit full'
    ];
    for (const cmd of sequence) {
      const res = engine.executeSlashCommand(cmd, fullContext);
      expect(res.ok, `Expected ${cmd} to succeed`).toBe(true);
    }

    // /rollback succeeds with approval + desktop
    const rb = engine.executeSlashCommand('/rollback safe-point', fullContext);
    expect(rb.ok).toBe(true);

    // Move to paused, then /resume brings it back to ready
    expect(engine.advanceMission(id, 'paused').ok).toBe(true);
    const resumed = engine.executeSlashCommand('/resume', fullContext);
    expect(resumed.ok).toBe(true);
    if (resumed.ok) expect(resumed.value.mission?.state).toBe('ready');

    // /stop safety command ALWAYS succeeds even in readOnlyMode without approval
    const stopped = engine.executeSlashCommand('/stop emergency halt', {
      readOnlyMode: true,
      isDesktop: false,
      approvalGranted: false,
      online: false
    });
    expect(stopped.ok).toBe(true);
    if (stopped.ok) {
      expect(stopped.value.mission?.state).toBe('cancelled');
    }

    // Audit log stays bounded at maxEventsPerMission (10)
    const events = engine.getEvents(id);
    expect(events.length).toBeLessThanOrEqual(10);

    // Verify catalog has all 16 commands covered
    expect(SINGULARITY_SLASH_COMMANDS).toHaveLength(16);
  });
});

describe('MissionEngine fail-closed JSON snapshot serialization', () => {
  it('round-trips valid snapshots with full fidelity', () => {
    const engine = new MissionEngine({ clock: makeClock() });
    engine.createMission({
      id: 'snap-1',
      objective: 'Snapshot round-trip test',
      tasks: [makeTask('a'), makeTask('b', { depends_on: ['a'] })]
    });
    engine.advanceMission('snap-1', 'ready');
    engine.advanceMission('snap-1', 'running');
    engine.completeTask('snap-1', 'a', { verified: true, outputPreview: 'done' });
    engine.createCheckpoint('snap-1', 'cp-after-a');

    const json = engine.exportSnapshot();

    const restored = new MissionEngine({ clock: makeClock(1_800_000_000) });
    const imp = restored.importSnapshot(json);
    expect(imp.ok).toBe(true);
    if (!imp.ok) return;
    expect(imp.value.missionCount).toBe(1);
    expect(imp.value.taskCount).toBe(2);
    expect(imp.value.checkpointCount).toBe(1);
    expect(imp.value.activeMissionId).toBe('snap-1');
    expect(restored.getMission('snap-1')?.state).toBe('running');
    expect(restored.getTasks('snap-1').find((t) => t.id === 'a')?.verified).toBe(true);
  });

  it('rejects oversized, malformed, invalid-budget, cyclic-DAG, and mismatched snapshots without mutating state', () => {
    const engine = new MissionEngine({ clock: makeClock(), maxSnapshotBytes: 2048 });
    engine.createMission({ id: 'keep-me', objective: 'Must survive rejected imports' });
    const validPayload = JSON.parse(engine.exportSnapshot());

    // 1. Oversized
    const huge = JSON.stringify({ ...validPayload, pad: 'x'.repeat(4096) });
    const oversized = engine.importSnapshot(huge);
    expect(oversized.ok).toBe(false);
    if (!oversized.ok) expect(oversized.code).toBe('SNAPSHOT_TOO_LARGE');

    // 2. Malformed JSON
    const malformed = engine.importSnapshot('{not-json');
    expect(malformed.ok).toBe(false);
    if (!malformed.ok) expect(malformed.code).toBe('SNAPSHOT_INVALID_JSON');

    // 3. Wrong version
    const wrongVersion = engine.importSnapshot(JSON.stringify({ ...validPayload, version: 99 }));
    expect(wrongVersion.ok).toBe(false);
    if (!wrongVersion.ok) expect(wrongVersion.code).toBe('SNAPSHOT_INVALID_SCHEMA');

    // 4. Exceeded budget
    const badBudget = structuredClone(validPayload);
    badBudget.missions[0].requests_used = badBudget.missions[0].request_budget + 10;
    const budgetFail = engine.importSnapshot(JSON.stringify(badBudget));
    expect(budgetFail.ok).toBe(false);
    if (!budgetFail.ok) expect(budgetFail.code).toBe('REQUEST_BUDGET_EXCEEDED');

    // 5. Invalid state
    const badState = structuredClone(validPayload);
    badState.missions[0].state = 'teleported';
    const stateFail = engine.importSnapshot(JSON.stringify(badState));
    expect(stateFail.ok).toBe(false);
    if (!stateFail.ok) expect(stateFail.code).toBe('INVALID_STATE');

    // 6. Cyclic DAG
    const badDag = structuredClone(validPayload);
    badDag.tasksByMission['keep-me'] = [
      makeTask('a', { depends_on: ['b'] }),
      makeTask('b', { depends_on: ['a'] })
    ];
    const dagFail = engine.importSnapshot(JSON.stringify(badDag));
    expect(dagFail.ok).toBe(false);
    if (!dagFail.ok) expect(dagFail.code).toBe('CYCLE_DETECTED');

    // 7. Unknown activeMissionId
    const badActive = structuredClone(validPayload);
    badActive.activeMissionId = 'ghost-mission';
    const activeFail = engine.importSnapshot(JSON.stringify(badActive));
    expect(activeFail.ok).toBe(false);
    if (!activeFail.ok) expect(activeFail.code).toBe('MISSION_NOT_FOUND');

    // 8. Checkpoints mismatch
    const badCp = structuredClone(validPayload);
    badCp.checkpointsByMission['keep-me'] = [
      {
        mission_id: 'other-id',
        state: 'draft',
        note: 'bad',
        created_at_unix: 1_700_000_000,
        mission: validPayload.missions[0],
        tasks: []
      }
    ];
    const cpFail = engine.importSnapshot(JSON.stringify(badCp));
    expect(cpFail.ok).toBe(false);
    if (!cpFail.ok) expect(cpFail.code).toBe('CHECKPOINT_MISMATCH');

    // Verify zero mutation of active engine state
    expect(engine.getActiveMissionId()).toBe('keep-me');
    expect(engine.getMission('keep-me')?.objective).toBe('Must survive rejected imports');
    expect(engine.listMissions()).toHaveLength(1);
    expect(MISSION_ENGINE_SNAPSHOT_VERSION).toBe(1);
  });
});
