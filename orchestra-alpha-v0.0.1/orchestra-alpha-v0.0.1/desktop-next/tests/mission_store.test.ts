// SPDX-License-Identifier: Apache-2.0
// Offline Vitest suite for MissionController (store backend), MissionRunner wiring,
// bounded snapshot persistence, Shield fail-closed approvals, checkpoint/rollback,
// and all 16 Singularity slash commands.

import { describe, expect, it } from 'vitest';
import {
  MISSION_STORAGE_KEY,
  createMissionController,
  createSupervisedDryRunExecutor,
  type MissionStorageAdapter
} from '../src/lib/utils/mission-controller';
import { MAX_SNAPSHOT_BYTES } from '../src/lib/utils/mission-engine';
import type { RunnerTaskRecord } from '../src/lib/utils/mission-runner';
import { SINGULARITY_SLASH_COMMANDS } from '../src/lib/utils/slash-commands';

function createMemoryStorage(initial: Record<string, string> = {}): MissionStorageAdapter & {
  data: Map<string, string>;
  setCalls: number;
} {
  const data = new Map<string, string>(Object.entries(initial));
  return {
    data,
    setCalls: 0,
    getItem(key: string) {
      return data.get(key) ?? null;
    },
    setItem(key: string, value: string) {
      this.setCalls += 1;
      data.set(key, value);
    },
    removeItem(key: string) {
      data.delete(key);
    }
  };
}

function makeTask(overrides: Partial<RunnerTaskRecord> & { id: string }): RunnerTaskRecord {
  return {
    title: `Task ${overrides.id}`,
    command_kind: 'read',
    payload: `dry-run:${overrides.id}`,
    depends_on: [],
    assigned_agent: 'worker',
    state: 'pending',
    output_preview: '',
    verified: false,
    updated_at_unix: 1_700_000_000,
    ...overrides
  };
}

function fixedClock(start = 1_700_000_000): () => number {
  let t = start;
  return () => {
    t += 1;
    return t;
  };
}

describe('MissionController storage fallback & bounded snapshot persistence', () => {
  it('works safely when storage is absent (null)', () => {
    const ctrl = createMissionController({ storage: null, engineOptions: { clock: fixedClock() } });
    expect(ctrl.getState().storageWarning).toBeNull();
    const created = ctrl.createMission({ id: 'm-nostore', objective: 'Run without storage' });
    expect(created.ok).toBe(true);
    expect(ctrl.getState().missions).toHaveLength(1);
    expect(ctrl.getState().snapshotBytes).toBeGreaterThan(0);
  });

  it('falls back safely when storage.getItem throws', () => {
    const broken: MissionStorageAdapter = {
      getItem() {
        throw new Error('storage read denied');
      },
      setItem() {
        throw new Error('storage write denied');
      }
    };
    const ctrl = createMissionController({ storage: broken, engineOptions: { clock: fixedClock() } });
    expect(ctrl.getState().storageWarning).toContain('Unable to read mission snapshot');
    const created = ctrl.createMission({ id: 'm-broken', objective: 'Recover cleanly' });
    expect(created.ok).toBe(true);
    expect(ctrl.getState().storageWarning).toContain('Failed to persist');
  });

  it('ignores corrupted JSON and invalid schema in storage', () => {
    const corrupted = createMemoryStorage({ [MISSION_STORAGE_KEY]: '{not valid json' });
    const ctrl1 = createMissionController({ storage: corrupted });
    expect(ctrl1.getState().missions).toHaveLength(0);
    expect(ctrl1.getState().storageWarning).toContain('SNAPSHOT_INVALID_JSON');

    const badSchema = createMemoryStorage({
      [MISSION_STORAGE_KEY]: JSON.stringify({ version: 99, missions: [] })
    });
    const ctrl2 = createMissionController({ storage: badSchema });
    expect(ctrl2.getState().missions).toHaveLength(0);
    expect(ctrl2.getState().storageWarning).toContain('SNAPSHOT_INVALID_SCHEMA');
  });

  it('ignores oversized stored snapshots exceeding maxSnapshotBytes', () => {
    const oversized = 'x'.repeat(2048);
    const storage = createMemoryStorage({ [MISSION_STORAGE_KEY]: oversized });
    const ctrl = createMissionController({ storage, maxSnapshotBytes: 1024 });
    expect(ctrl.getState().missions).toHaveLength(0);
    expect(ctrl.getState().storageWarning).toContain('MAX_SNAPSHOT_BYTES');
  });

  it('enforces maxSnapshotBytes on persistence and skips oversized writes', () => {
    const storage = createMemoryStorage();
    const ctrl = createMissionController({
      storage,
      maxSnapshotBytes: 1024,
      engineOptions: { clock: fixedClock() }
    });
    ctrl.createMission({ id: 'm-1', objective: 'a'.repeat(500) });
    const writesBefore = storage.setCalls;
    ctrl.createMission({ id: 'm-2', objective: 'b'.repeat(500) });
    expect(storage.setCalls).toBe(writesBefore);
    expect(ctrl.getState().storageWarning).toContain('MAX_SNAPSHOT_BYTES');
    expect(ctrl.maxSnapshotBytes).toBe(1024);
  });

  it('defaults maxSnapshotBytes to engine MAX_SNAPSHOT_BYTES', () => {
    const ctrl = createMissionController({ storage: null });
    expect(ctrl.maxSnapshotBytes).toBe(MAX_SNAPSHOT_BYTES);
  });
});

describe('MissionController lifecycle transitions & reactive subscriptions', () => {
  it('creates missions deterministically, switches active mission, and notifies subscribers', () => {
    const storage = createMemoryStorage();
    const seenCounts: number[] = [];
    const ctrl = createMissionController({
      storage,
      engineOptions: { clock: fixedClock() },
      onChange: (state) => seenCounts.push(state.missions.length)
    });

    const m1 = ctrl.createMission({ id: 'm-alpha', objective: 'Alpha mission' });
    const m2 = ctrl.createMission({ id: 'm-beta', objective: 'Beta mission' });
    expect(m1.ok && m2.ok).toBe(true);
    expect(ctrl.getState().activeMissionId).toBe('m-beta');
    expect(seenCounts.length).toBeGreaterThanOrEqual(2);

    const dup = ctrl.createMission({ id: 'm-alpha', objective: 'Duplicate' });
    expect(dup.ok).toBe(false);
    if (!dup.ok) expect(dup.code).toBe('MISSION_ALREADY_EXISTS');

    const badId = ctrl.createMission({ id: 'bad id!', objective: 'Invalid id' });
    expect(badId.ok).toBe(false);
    if (!badId.ok) expect(badId.code).toBe('INVALID_MISSION_ID');

    const switched = ctrl.setActiveMission('m-alpha');
    expect(switched.ok).toBe(true);
    expect(ctrl.getState().activeMissionId).toBe('m-alpha');
  });

  it('enforces 12-state transitions and rejects invalid/self/terminal transitions', () => {
    const ctrl = createMissionController({ storage: null, engineOptions: { clock: fixedClock() } });
    ctrl.createMission({ id: 'm-fsm', objective: 'Verify FSM' });

    const selfTx = ctrl.advanceMission('m-fsm', 'draft');
    expect(selfTx.ok).toBe(false);
    if (!selfTx.ok) expect(selfTx.code).toBe('SELF_TRANSITION');

    const skipTx = ctrl.advanceMission('m-fsm', 'completed');
    expect(skipTx.ok).toBe(false);
    if (!skipTx.ok) expect(skipTx.code).toBe('INVALID_TRANSITION');

    expect(ctrl.advanceMission('m-fsm', 'planning').ok).toBe(true);
    expect(ctrl.advanceMission('m-fsm', 'ready').ok).toBe(true);
    expect(ctrl.advanceMission('m-fsm', 'running').ok).toBe(true);
    expect(ctrl.advanceMission('m-fsm', 'verifying').ok).toBe(true);
    expect(ctrl.advanceMission('m-fsm', 'completed').ok).toBe(true);

    const fromTerminal = ctrl.advanceMission('m-fsm', 'running');
    expect(fromTerminal.ok).toBe(false);
    if (!fromTerminal.ok) expect(fromTerminal.code).toBe('INVALID_TRANSITION');
  });
});

describe('MissionController DAG loading & MissionRunner dispatch + defect retry', () => {
  it('rejects cyclic DAG plans and loads valid topological plans', () => {
    const ctrl = createMissionController({ storage: null, engineOptions: { clock: fixedClock() } });
    ctrl.createMission({ id: 'm-dag', objective: 'DAG checks' });
    ctrl.advanceMission('m-dag', 'planning');

    const cyclic = ctrl.loadPlan('m-dag', [
      makeTask({ id: 'a', depends_on: ['b'] }),
      makeTask({ id: 'b', depends_on: ['a'] })
    ]);
    expect(cyclic.ok).toBe(false);
    if (!cyclic.ok) expect(cyclic.code).toBe('CYCLE_DETECTED');

    const valid = ctrl.loadPlan(
      'm-dag',
      [
        makeTask({ id: 'verify', depends_on: ['build'] }),
        makeTask({ id: 'inspect', depends_on: [] }),
        makeTask({ id: 'build', depends_on: ['inspect'] })
      ],
      { transitionToReady: true }
    );
    expect(valid.ok).toBe(true);
    if (valid.ok) {
      expect(valid.value.plan.orderedIds).toEqual(['inspect', 'build', 'verify']);
      expect(valid.value.mission.state).toBe('ready');
    }
  });

  it('recovers from retryable task and verifier defects within maxDefectRetries', async () => {
    const ctrl = createMissionController({
      storage: createMemoryStorage(),
      engineOptions: { clock: fixedClock() }
    });
    ctrl.createMission({ id: 'm-retry', objective: 'Recover from defects' });

    let buildCalls = 0;
    let verifyCalls = 0;
    const res = await ctrl.runMission('m-retry', {
      plan: [
        makeTask({ id: 'inspect' }),
        makeTask({ id: 'build', depends_on: ['inspect'] })
      ],
      maxSteps: 20,
      maxDefectRetries: 2,
      executor: ({ task }) => {
        if (task.id === 'build' && buildCalls === 0) {
          buildCalls += 1;
          return { status: 'fail', reason: 'transient lint defect', retryable: true };
        }
        if (task.id === 'build') buildCalls += 1;
        return {
          status: 'ok',
          verified: true,
          outputPreview: `completed ${task.id}`,
          budgetDelta: { requests: 1, tokens: 50 }
        };
      },
      verifier: () => {
        verifyCalls += 1;
        if (verifyCalls === 1) {
          return {
            passed: false,
            reason: 'missing snapshot marker',
            retryable: true,
            defectTaskIds: ['build']
          };
        }
        return { passed: true, summary: 'all checks passed' };
      }
    });

    expect(res.ok).toBe(true);
    if (res.ok) {
      expect(res.value.status).toBe('completed');
      expect(res.value.defectRetriesUsed).toBe(2);
      expect(res.value.verificationSummary).toBe('all checks passed');
    }
  });

  it('fails closed when defect retries are exhausted', async () => {
    const ctrl = createMissionController({ storage: null, engineOptions: { clock: fixedClock() } });
    ctrl.createMission({ id: 'm-exhaust', objective: 'Exhaust retries' });

    const res = await ctrl.runMission('m-exhaust', {
      plan: [makeTask({ id: 'flaky' })],
      maxSteps: 10,
      maxDefectRetries: 1,
      executor: () => ({ status: 'fail', reason: 'persistent defect', retryable: true })
    });

    expect(res.ok).toBe(true);
    if (res.ok) {
      expect(res.value.status).toBe('failed');
      expect(res.value.errorCode).toBe('DEFECT_RETRY_EXHAUSTED');
    }
  });

  it('executes cleanly with createSupervisedDryRunExecutor', async () => {
    const ctrl = createMissionController({ storage: null, engineOptions: { clock: fixedClock() } });
    ctrl.createMission({ id: 'm-dry', objective: 'Dry run check' });
    const res = await ctrl.runMission('m-dry', {
      plan: [makeTask({ id: 'step-1' }), makeTask({ id: 'step-2', depends_on: ['step-1'] })],
      executor: createSupervisedDryRunExecutor(),
      verifier: () => ({ passed: true, summary: 'dry-run verified' })
    });
    expect(res.ok).toBe(true);
    if (res.ok) {
      expect(res.value.status).toBe('completed');
      expect(res.value.tasks.every((t) => t.verified)).toBe(true);
    }
  });
});

describe('Shield fail-closed approval gating', () => {
  it('pauses at waiting_approval and blocks resume until approvalGranted + non-empty approverId', async () => {
    const storage = createMemoryStorage();
    const ctrl = createMissionController({ storage, engineOptions: { clock: fixedClock() } });
    ctrl.createMission({ id: 'm-shield', objective: 'Privileged workflow' });

    const plan: RunnerTaskRecord[] = [
      makeTask({ id: 'prep' }),
      makeTask({ id: 'priv', depends_on: ['prep'], requires_approval: true })
    ];

    // Initial run without approval pauses at waiting_approval
    const paused = await ctrl.runMission('m-shield', {
      plan,
      executor: createSupervisedDryRunExecutor()
    });
    expect(paused.ok).toBe(true);
    if (paused.ok) {
      expect(paused.value.status).toBe('waiting_approval');
      expect(paused.value.pendingApprovalTaskIds).toContain('priv');
    }

    // approveAndTransition with empty approverId fails closed
    const badApprove = ctrl.approveAndTransition('m-shield', 'running', '   ');
    expect(badApprove.ok).toBe(false);
    if (!badApprove.ok) expect(badApprove.code).toBe('APPROVAL_REQUIRED');

    // runMission with approvalGranted: true but empty approverId fails closed
    const badRun = await ctrl.runMission('m-shield', {
      approvalGranted: true,
      approverId: '',
      executor: createSupervisedDryRunExecutor()
    });
    expect(badRun.ok).toBe(false);
    if (!badRun.ok) expect(badRun.code).toBe('APPROVAL_REQUIRED');

    // approveAndResume with empty approverId fails closed
    const badResume = await ctrl.approveAndResume('m-shield', '  ', {
      executor: createSupervisedDryRunExecutor()
    });
    expect(badResume.ok).toBe(false);
    if (!badResume.ok) expect(badResume.code).toBe('APPROVAL_REQUIRED');

    // Mission remains waiting_approval until explicitly approved
    expect(ctrl.getState().activeMission?.state).toBe('waiting_approval');

    // Valid approval + non-empty approverId resumes to completion
    const resumed = await ctrl.approveAndResume('m-shield', 'shield-operator-1', {
      executor: createSupervisedDryRunExecutor(),
      verifier: () => ({ passed: true, summary: 'approved and verified' })
    });
    expect(resumed.ok).toBe(true);
    if (resumed.ok) {
      expect(resumed.value.status).toBe('completed');
      expect(resumed.value.verificationSummary).toBe('approved and verified');
    }
  });
});

describe('Checkpoints, verified rollback, and snapshot export/import', () => {
  it('creates checkpoints, enforces rollback approval, and restores prior state & tasks', () => {
    const ctrl = createMissionController({ storage: null, engineOptions: { clock: fixedClock() } });
    ctrl.createMission({ id: 'm-cp', objective: 'Checkpoint rollback test' });
    ctrl.advanceMission('m-cp', 'planning');
    ctrl.loadPlan('m-cp', [makeTask({ id: 't1' })], { transitionToReady: true });

    const cp = ctrl.createCheckpoint('m-cp', 'before-run');
    expect(cp.ok).toBe(true);

    ctrl.advanceMission('m-cp', 'running');
    ctrl.advanceMission('m-cp', 'paused');

    // Missing approval fails closed
    const denied = ctrl.rollback('m-cp', { checkpointNote: 'before-run', approvalGranted: false });
    expect(denied.ok).toBe(false);
    if (!denied.ok) expect(denied.code).toBe('APPROVAL_REQUIRED');

    // approvalGranted true with blank approverId fails closed
    const noApprover = ctrl.rollback('m-cp', {
      checkpointNote: 'before-run',
      approvalGranted: true,
      approverId: '   '
    });
    expect(noApprover.ok).toBe(false);
    if (!noApprover.ok) expect(noApprover.code).toBe('APPROVAL_REQUIRED');

    // Verified rollback succeeds
    const restored = ctrl.rollback('m-cp', {
      checkpointNote: 'before-run',
      approvalGranted: true,
      approverId: 'reviewer-1'
    });
    expect(restored.ok).toBe(true);
    if (restored.ok) {
      expect(restored.value.mission.state).toBe('ready');
      expect(restored.value.tasks).toHaveLength(1);
    }

    // Missing checkpoint fails closed
    const missing = ctrl.rollback('m-cp', {
      checkpointNote: 'does-not-exist',
      approvalGranted: true,
      approverId: 'reviewer-1'
    });
    expect(missing.ok).toBe(false);
    if (!missing.ok) expect(missing.code).toBe('CHECKPOINT_NOT_FOUND');
  });

  it('round-trips snapshots cleanly and rejects malformed or oversized payloads', () => {
    const storage = createMemoryStorage();
    const ctrlA = createMissionController({ storage, engineOptions: { clock: fixedClock() } });
    ctrlA.createMission({ id: 'm-snap', objective: 'Persist me' });
    ctrlA.advanceMission('m-snap', 'planning');
    ctrlA.createCheckpoint('m-snap', 'snap-cp');

    const exported = ctrlA.exportSnapshot();

    // Restores automatically from shared storage
    const ctrlB = createMissionController({ storage, engineOptions: { clock: fixedClock() } });
    expect(ctrlB.getState().activeMissionId).toBe('m-snap');
    expect(ctrlB.getState().checkpoints).toHaveLength(1);

    // Explicit import into a fresh controller
    const ctrlC = createMissionController({ storage: null, maxSnapshotBytes: 4096 });
    expect(ctrlC.importSnapshot('{bad').ok).toBe(false);
    expect(ctrlC.importSnapshot(JSON.stringify({ version: 2, missions: [] })).ok).toBe(false);
    const tooLarge = ctrlC.importSnapshot('x'.repeat(5000));
    expect(tooLarge.ok).toBe(false);
    if (!tooLarge.ok) expect(tooLarge.code).toBe('SNAPSHOT_TOO_LARGE');

    const okImport = ctrlC.importSnapshot(exported);
    expect(okImport.ok).toBe(true);
    expect(ctrlC.getState().activeMission?.id).toBe('m-snap');
  });
});

describe('16 Singularity slash commands & SlashExecutionContext enforcement', () => {
  it('registers and dispatches all 16 Singularity slash commands', () => {
    expect(SINGULARITY_SLASH_COMMANDS).toHaveLength(16);

    const ctrl = createMissionController({ storage: null, engineOptions: { clock: fixedClock() } });
    const fullContext = {
      isDesktop: true,
      approvalGranted: true,
      online: true,
      readOnlyMode: false,
      allowOfflineLocal: true
    };

    const inputs: Array<[string, string]> = [
      ['goal', '/goal Ship Mission Control'],
      ['plan', '/plan outline DAG stages'],
      ['teamwork', '/teamwork coordinate review'],
      ['learn', '/learn snapshot bounds verified'],
      ['review', '/review Agents.svelte'],
      ['test', '/test mission_store.test.ts'],
      ['debug', '/debug check approval gate'],
      ['research', '/research local mission fsm'],
      ['build', '/build desktop-next'],
      ['benchmark', '/benchmark dry-run'],
      ['checkpoint', '/checkpoint mid-flight'],
      ['rollback', '/rollback mid-flight'],
      ['resume', '/resume'],
      ['audit', '/audit mission'],
      ['optimize', '/optimize bundle'],
      ['stop', '/stop emergency halt']
    ];

    expect(inputs.map(([name]) => name).sort()).toEqual(
      SINGULARITY_SLASH_COMMANDS.map((c) => c.name).sort()
    );

    for (const [expectedName, raw] of inputs) {
      const res = ctrl.executeSlash(raw, fullContext);
      expect(res.ok, `${raw} should succeed under full context`).toBe(true);
      if (res.ok) {
        expect(res.value.command).toBe(expectedName);
      }
    }
    expect(ctrl.getState().activeMission?.state).toBe('cancelled');
  });

  it('enforces desktop_only, confirmation_required, web_optional, readOnlyMode, missing args, and always allows /stop', () => {
    const ctrl = createMissionController({ storage: null, engineOptions: { clock: fixedClock() } });
    ctrl.createMission({ id: 'm-slash', objective: 'Guard checks' });
    ctrl.createCheckpoint('m-slash', 'cp-1');

    // desktop_only blocked when isDesktop is false
    const deskBlocked = ctrl.executeSlash('/test', { isDesktop: false });
    expect(deskBlocked.ok).toBe(false);
    if (!deskBlocked.ok) expect(deskBlocked.code).toBe('DESKTOP_ONLY_REQUIRED');

    // confirmation_required blocked without approvalGranted
    const approvalBlocked = ctrl.executeSlash('/rollback cp-1', {
      isDesktop: true,
      approvalGranted: false
    });
    expect(approvalBlocked.ok).toBe(false);
    if (!approvalBlocked.ok) expect(approvalBlocked.code).toBe('APPROVAL_REQUIRED');

    // web_optional blocked when offline and allowOfflineLocal is false
    const offlineBlocked = ctrl.executeSlash('/research docs', {
      online: false,
      allowOfflineLocal: false
    });
    expect(offlineBlocked.ok).toBe(false);
    if (!offlineBlocked.ok) expect(offlineBlocked.code).toBe('OFFLINE_BLOCKED');

    // readOnlyMode blocks mission_write & memory_write
    const roGoal = ctrl.executeSlash('/goal Blocked goal', { readOnlyMode: true });
    expect(roGoal.ok).toBe(false);
    if (!roGoal.ok) expect(roGoal.code).toBe('READ_ONLY_MODE');

    const roLearn = ctrl.executeSlash('/learn Blocked note', { readOnlyMode: true });
    expect(roLearn.ok).toBe(false);
    if (!roLearn.ok) expect(roLearn.code).toBe('READ_ONLY_MODE');

    // Missing required args
    const missingArgs = ctrl.executeSlash('/goal', { isDesktop: true });
    expect(missingArgs.ok).toBe(false);
    if (!missingArgs.ok) expect(missingArgs.code).toBe('MISSING_ARGS');

    // Safety command /stop always passes even in readOnlyMode without approval/desktop
    const stopRes = ctrl.executeSlash('/stop user halt', {
      isDesktop: false,
      approvalGranted: false,
      readOnlyMode: true,
      online: false
    });
    expect(stopRes.ok).toBe(true);
    if (stopRes.ok) expect(stopRes.value.command).toBe('stop');
    expect(ctrl.getState().activeMission?.state).toBe('cancelled');
  });
});
