// SPDX-License-Identifier: Apache-2.0
// Deterministic, fail-closed Mission DAG Scheduler & Checkpoint State Machine.
// Builds on authoritative types and guards in ../types/mission.ts.

import {
  MAX_TASKS_PER_MISSION,
  evaluateMissionTransition,
  isMissionState,
  isTerminalMissionState,
  isValidMissionId,
  validateCheckpointNote,
  validateMissionBudget,
  type BudgetCheckResult,
  type CheckpointValidationResult,
  type MissionCheckpoint,
  type MissionEventRecord,
  type MissionRecord,
  type MissionState,
  type MissionTaskRecord,
  type MissionTransitionCheck,
  type MissionTransitionContext
} from '../types/mission';

const RUNNABLE_MISSION_STATES: ReadonlySet<MissionState> = new Set<MissionState>(['ready', 'running']);
const DISPATCHABLE_TASK_STATES: ReadonlySet<string> = new Set<string>(['pending', 'ready']);
const SAFETY_TRANSITION_STATES: ReadonlySet<MissionState> = new Set<MissionState>([
  'paused',
  'blocked',
  'failed',
  'cancelled'
]);

export type MissionDagErrorCode =
  | 'INVALID_MISSION_ID'
  | 'INVALID_TASK_ID'
  | 'DUPLICATE_TASK_ID'
  | 'TASK_CAP_EXCEEDED'
  | 'UNKNOWN_DEPENDENCY'
  | 'SELF_DEPENDENCY'
  | 'CYCLE_DETECTED';

export type MissionSchedulerErrorCode =
  | MissionDagErrorCode
  | 'MISSION_NOT_RUNNABLE'
  | 'BUDGET_INVALID'
  | 'REQUEST_BUDGET_EXCEEDED'
  | 'TOKEN_BUDGET_EXCEEDED'
  | 'INVALID_BUDGET_DELTA'
  | 'INVALID_STATE'
  | 'SELF_TRANSITION'
  | 'INVALID_TRANSITION'
  | 'APPROVAL_REQUIRED'
  | 'TERMINAL_MISSION_STATE'
  | 'CHECKPOINT_MISMATCH'
  | 'EMPTY_NOTE'
  | 'NOTE_TOO_LONG';

export interface MissionDagFailure {
  ok: false;
  code: MissionDagErrorCode;
  reason: string;
  details?: string[];
}

export interface MissionDagPlan {
  ok: true;
  orderedIds: string[];
  orderedTasks: MissionTaskRecord[];
  layers: string[][];
  taskMap: ReadonlyMap<string, MissionTaskRecord>;
}

export type MissionDagValidationResult = MissionDagPlan | MissionDagFailure;

export interface MissionSchedulerFailure {
  ok: false;
  code: MissionSchedulerErrorCode;
  reason: string;
  details?: string[];
}

export interface RunnableTasksOptions {
  maxParallel?: number;
  allowedMissionStates?: readonly MissionState[];
  allowedTaskStates?: readonly string[];
}

export type RunnableTasksResult =
  | {
      ok: true;
      runnable: MissionTaskRecord[];
      taskIds: string[];
      blockedTaskIds: string[];
      completedTaskIds: string[];
    }
  | MissionSchedulerFailure;

export interface MissionBudgetDelta {
  requests?: number;
  tokens?: number;
}

export type MissionBudgetConsumeResult =
  | {
      ok: true;
      mission: MissionRecord;
      remainingRequests: number;
      remainingTokens: number;
    }
  | MissionSchedulerFailure;

export type MissionAdvanceResult =
  | {
      ok: true;
      mission: MissionRecord;
      event: MissionEventRecord;
      events: MissionEventRecord[];
      requiresApproval: boolean;
    }
  | MissionSchedulerFailure;

export interface MissionCheckpointSnapshot extends MissionCheckpoint {
  mission: MissionRecord;
  tasks: MissionTaskRecord[];
}

export type MissionCheckpointCreateResult =
  | {
      ok: true;
      checkpoint: MissionCheckpointSnapshot;
      mission: MissionRecord;
      event: MissionEventRecord;
      events: MissionEventRecord[];
    }
  | MissionSchedulerFailure;

export interface RollbackContext extends MissionTransitionContext {
  note?: string;
}

export type MissionRollbackResult =
  | {
      ok: true;
      mission: MissionRecord;
      tasks: MissionTaskRecord[];
      event: MissionEventRecord;
      events: MissionEventRecord[];
    }
  | MissionSchedulerFailure;

function compareIds(a: string, b: string): number {
  if (a < b) return -1;
  if (a > b) return 1;
  return 0;
}

function cloneTask(task: MissionTaskRecord): MissionTaskRecord {
  return {
    ...task,
    depends_on: [...task.depends_on]
  };
}

function cloneMission(mission: MissionRecord): MissionRecord {
  return {
    ...mission,
    acceptance_criteria: [...mission.acceptance_criteria]
  };
}

function defaultNowUnix(nowUnix?: number): number {
  if (nowUnix !== undefined && Number.isSafeInteger(nowUnix) && nowUnix >= 0) {
    return nowUnix;
  }
  return Math.floor(Date.now() / 1000);
}

function nextEventId(events: readonly MissionEventRecord[]): number {
  let maxId = 0;
  for (const event of events) {
    if (Number.isSafeInteger(event.id) && event.id > maxId) {
      maxId = event.id;
    }
  }
  return maxId + 1;
}

function mapBudgetFailure(result: Exclude<BudgetCheckResult, { ok: true }>): MissionSchedulerFailure {
  return {
    ok: false,
    code: result.code === 'INVALID_BUDGET' ? 'BUDGET_INVALID' : result.code,
    reason: result.reason
  };
}

function mapCheckpointFailure(
  result: Exclude<CheckpointValidationResult, { ok: true }>
): MissionSchedulerFailure {
  return {
    ok: false,
    code: result.code,
    reason: result.reason
  };
}

function mapTransitionFailure(
  result: Exclude<MissionTransitionCheck, { ok: true }>
): MissionSchedulerFailure {
  return {
    ok: false,
    code: result.code,
    reason: result.reason
  };
}

/**
 * Validate Mission DAG invariants and produce a deterministic topological ordering
 * (Kahn's algorithm with code-unit lexicographical tie-breaking).
 *
 * Enforces:
 * - task count <= MAX_TASKS_PER_MISSION (64)
 * - non-empty, unique task IDs
 * - no self-dependencies
 * - no unknown depends_on targets
 * - acyclic graph (no cycles)
 */
export function validateMissionDag(tasks: readonly MissionTaskRecord[]): MissionDagValidationResult {
  if (tasks.length > MAX_TASKS_PER_MISSION) {
    return {
      ok: false,
      code: 'TASK_CAP_EXCEEDED',
      reason: `Mission task count (${tasks.length}) exceeds MAX_TASKS_PER_MISSION (${MAX_TASKS_PER_MISSION})`
    };
  }

  const taskMap = new Map<string, MissionTaskRecord>();
  for (const task of tasks) {
    if (task.id.trim().length === 0 || task.id !== task.id.trim()) {
      return {
        ok: false,
        code: 'INVALID_TASK_ID',
        reason: `Task ID '${task.id}' must be non-empty without leading or trailing whitespace`
      };
    }
    if (taskMap.has(task.id)) {
      return {
        ok: false,
        code: 'DUPLICATE_TASK_ID',
        reason: `Duplicate task ID '${task.id}' in mission DAG`
      };
    }
    taskMap.set(task.id, cloneTask(task));
  }

  const indegree = new Map<string, number>();
  const dependents = new Map<string, string[]>();

  for (const id of taskMap.keys()) {
    indegree.set(id, 0);
    dependents.set(id, []);
  }

  for (const [taskId, task] of taskMap.entries()) {
    const seenDeps = new Set<string>();
    for (const depId of task.depends_on) {
      if (depId === taskId) {
        return {
          ok: false,
          code: 'SELF_DEPENDENCY',
          reason: `Task '${taskId}' cannot depend on itself`
        };
      }
      if (!taskMap.has(depId)) {
        return {
          ok: false,
          code: 'UNKNOWN_DEPENDENCY',
          reason: `Task '${taskId}' depends on unknown task '${depId}'`
        };
      }
      if (seenDeps.has(depId)) {
        continue;
      }
      seenDeps.add(depId);
      indegree.set(taskId, (indegree.get(taskId) ?? 0) + 1);
      dependents.get(depId)!.push(taskId);
    }
  }

  // Deterministic Kahn's topological sort with parallel execution layers.
  let frontier: string[] = [];
  for (const [id, deg] of indegree.entries()) {
    if (deg === 0) {
      frontier.push(id);
    }
  }
  frontier.sort(compareIds);

  const orderedIds: string[] = [];
  const layers: string[][] = [];

  while (frontier.length > 0) {
    const currentLayer = [...frontier];
    layers.push(currentLayer);

    const nextFrontier: string[] = [];
    for (const id of currentLayer) {
      orderedIds.push(id);
      const nextIds = dependents.get(id) ?? [];
      for (const dependentId of nextIds) {
        const remaining = (indegree.get(dependentId) ?? 0) - 1;
        indegree.set(dependentId, remaining);
        if (remaining === 0) {
          nextFrontier.push(dependentId);
        }
      }
    }
    nextFrontier.sort(compareIds);
    frontier = nextFrontier;
  }

  if (orderedIds.length !== taskMap.size) {
    const cycleNodes = [...indegree.entries()]
      .filter(([, deg]) => deg > 0)
      .map(([id]) => id)
      .sort(compareIds);
    return {
      ok: false,
      code: 'CYCLE_DETECTED',
      reason: `Cycle detected in mission DAG involving tasks: ${cycleNodes.join(', ')}`,
      details: cycleNodes
    };
  }

  const orderedTasks = orderedIds.map((id) => taskMap.get(id)!);
  return {
    ok: true,
    orderedIds,
    orderedTasks,
    layers,
    taskMap
  };
}

/**
 * Select the deterministic runnable task frontier for a mission.
 *
 * Fail-closed rules:
 * - mission.id must be valid
 * - mission.state must be in runnable states (default: ready, running)
 * - mission budget must be valid and within configured caps
 * - task DAG must pass all invariant checks
 * - a task is runnable only when its own state is dispatchable (default: pending, ready)
 *   AND every dependency has state === 'completed' && verified === true
 */
export function selectRunnableTasks(
  mission: MissionRecord,
  tasks: readonly MissionTaskRecord[],
  options: RunnableTasksOptions = {}
): RunnableTasksResult {
  if (!isValidMissionId(mission.id)) {
    return {
      ok: false,
      code: 'INVALID_MISSION_ID',
      reason: `Invalid mission ID '${mission.id}'`
    };
  }

  if (!isMissionState(mission.state)) {
    return {
      ok: false,
      code: 'INVALID_STATE',
      reason: `Unknown mission state '${mission.state}'`
    };
  }

  if (isTerminalMissionState(mission.state)) {
    return {
      ok: false,
      code: 'TERMINAL_MISSION_STATE',
      reason: `Cannot select runnable tasks for terminal mission state '${mission.state}'`
    };
  }

  const allowedMissionStates = options.allowedMissionStates
    ? new Set<MissionState>(options.allowedMissionStates)
    : RUNNABLE_MISSION_STATES;

  if (!allowedMissionStates.has(mission.state)) {
    return {
      ok: false,
      code: 'MISSION_NOT_RUNNABLE',
      reason: `Mission state '${mission.state}' is not runnable`
    };
  }

  const budgetCheck = validateMissionBudget(mission);
  if (!budgetCheck.ok) {
    return mapBudgetFailure(budgetCheck);
  }

  const dagCheck = validateMissionDag(tasks);
  if (!dagCheck.ok) {
    return dagCheck;
  }

  const allowedTaskStates = options.allowedTaskStates
    ? new Set<string>(options.allowedTaskStates)
    : DISPATCHABLE_TASK_STATES;

  const runnable: MissionTaskRecord[] = [];
  const blockedTaskIds: string[] = [];
  const completedTaskIds: string[] = [];

  for (const task of dagCheck.orderedTasks) {
    if (task.state === 'completed' && task.verified) {
      completedTaskIds.push(task.id);
      continue;
    }

    if (!allowedTaskStates.has(task.state)) {
      continue;
    }

    const allDepsSatisfied = task.depends_on.every((depId) => {
      const depTask = dagCheck.taskMap.get(depId);
      return depTask !== undefined && depTask.state === 'completed' && depTask.verified === true;
    });

    if (allDepsSatisfied) {
      runnable.push(cloneTask(task));
    } else {
      blockedTaskIds.push(task.id);
    }
  }

  runnable.sort((a, b) => compareIds(a.id, b.id));

  const maxParallel = options.maxParallel;
  const limited =
    maxParallel !== undefined && Number.isSafeInteger(maxParallel) && maxParallel >= 0
      ? runnable.slice(0, maxParallel)
      : runnable;

  return {
    ok: true,
    runnable: limited,
    taskIds: limited.map((task) => task.id),
    blockedTaskIds: blockedTaskIds.sort(compareIds),
    completedTaskIds: completedTaskIds.sort(compareIds)
  };
}

/**
 * Enforce mission budget caps before dispatching work.
 * Fails closed on invalid deltas, non-safe integers, or cap exhaustion without mutating input.
 */
export function consumeMissionBudget(
  mission: MissionRecord,
  delta: MissionBudgetDelta,
  nowUnix?: number
): MissionBudgetConsumeResult {
  if (!isValidMissionId(mission.id)) {
    return {
      ok: false,
      code: 'INVALID_MISSION_ID',
      reason: `Invalid mission ID '${mission.id}'`
    };
  }

  if (isTerminalMissionState(mission.state)) {
    return {
      ok: false,
      code: 'TERMINAL_MISSION_STATE',
      reason: `Cannot consume budget for terminal mission state '${mission.state}'`
    };
  }

  const requestsDelta = delta.requests ?? 0;
  const tokensDelta = delta.tokens ?? 0;

  if (
    !Number.isSafeInteger(requestsDelta) ||
    !Number.isSafeInteger(tokensDelta) ||
    requestsDelta < 0 ||
    tokensDelta < 0
  ) {
    return {
      ok: false,
      code: 'INVALID_BUDGET_DELTA',
      reason: 'Budget consumption deltas must be non-negative safe integers'
    };
  }

  const currentCheck = validateMissionBudget(mission);
  if (!currentCheck.ok) {
    return mapBudgetFailure(currentCheck);
  }

  const nextRequestsUsed = mission.requests_used + requestsDelta;
  const nextTokensUsed = mission.tokens_used + tokensDelta;

  if (!Number.isSafeInteger(nextRequestsUsed) || !Number.isSafeInteger(nextTokensUsed)) {
    return {
      ok: false,
      code: 'INVALID_BUDGET_DELTA',
      reason: 'Budget consumption overflowed safe integer bounds'
    };
  }

  const nextCheck = validateMissionBudget({
    request_budget: mission.request_budget,
    requests_used: nextRequestsUsed,
    token_budget: mission.token_budget,
    tokens_used: nextTokensUsed
  });

  if (!nextCheck.ok) {
    return mapBudgetFailure(nextCheck);
  }

  const updatedMission: MissionRecord = {
    ...cloneMission(mission),
    requests_used: nextRequestsUsed,
    tokens_used: nextTokensUsed,
    updated_at_unix: defaultNowUnix(nowUnix)
  };

  return {
    ok: true,
    mission: updatedMission,
    remainingRequests: nextCheck.remainingRequests,
    remainingTokens: nextCheck.remainingTokens
  };
}

/**
 * Advance a mission to a new lifecycle state using the authoritative fail-closed
 * transition guard (`evaluateMissionTransition`) and append an audit event.
 *
 * Budget validity is enforced before entering active execution (`running`), while
 * safety transitions (`paused`, `blocked`, `failed`, `cancelled`) remain permitted.
 */
export function advanceMissionState(
  mission: MissionRecord,
  targetState: MissionState,
  events: readonly MissionEventRecord[],
  context: MissionTransitionContext = {},
  nowUnix?: number
): MissionAdvanceResult {
  if (!isValidMissionId(mission.id)) {
    return {
      ok: false,
      code: 'INVALID_MISSION_ID',
      reason: `Invalid mission ID '${mission.id}'`
    };
  }

  const transition = evaluateMissionTransition(mission.state, targetState, context);
  if (!transition.ok) {
    return mapTransitionFailure(transition);
  }

  if (targetState === 'running' && !SAFETY_TRANSITION_STATES.has(targetState)) {
    const budgetCheck = validateMissionBudget(mission);
    if (!budgetCheck.ok) {
      return mapBudgetFailure(budgetCheck);
    }
  }

  const tsUnix = defaultNowUnix(nowUnix);
  const updatedMission: MissionRecord = {
    ...cloneMission(mission),
    state: targetState,
    updated_at_unix: tsUnix
  };

  const event: MissionEventRecord = {
    id: nextEventId(events),
    mission_id: mission.id,
    from_state: transition.from,
    to_state: transition.to,
    reason: context.reason?.trim() || `Transitioned ${transition.from} -> ${transition.to}`,
    ts_unix: tsUnix
  };

  return {
    ok: true,
    mission: updatedMission,
    event,
    events: [...events, event],
    requiresApproval: transition.requiresApproval
  };
}

/**
 * Create a validated, immutable mission checkpoint snapshot and append an audit event.
 */
export function createMissionCheckpoint(
  mission: MissionRecord,
  tasks: readonly MissionTaskRecord[],
  events: readonly MissionEventRecord[],
  note: string,
  nowUnix?: number
): MissionCheckpointCreateResult {
  if (!isValidMissionId(mission.id)) {
    return {
      ok: false,
      code: 'INVALID_MISSION_ID',
      reason: `Invalid mission ID '${mission.id}'`
    };
  }

  if (!isMissionState(mission.state)) {
    return {
      ok: false,
      code: 'INVALID_STATE',
      reason: `Unknown mission state '${mission.state}'`
    };
  }

  const noteCheck = validateCheckpointNote(note);
  if (!noteCheck.ok) {
    return mapCheckpointFailure(noteCheck);
  }

  const dagCheck = validateMissionDag(tasks);
  if (!dagCheck.ok) {
    return dagCheck;
  }

  const budgetCheck = validateMissionBudget(mission);
  if (!budgetCheck.ok) {
    return mapBudgetFailure(budgetCheck);
  }

  const tsUnix = defaultNowUnix(nowUnix);
  const updatedMission: MissionRecord = {
    ...cloneMission(mission),
    checkpoint_note: noteCheck.note,
    updated_at_unix: tsUnix
  };

  const snapshotTasks = dagCheck.orderedTasks.map(cloneTask);
  const checkpoint: MissionCheckpointSnapshot = {
    mission_id: mission.id,
    state: mission.state,
    note: noteCheck.note,
    created_at_unix: tsUnix,
    mission: cloneMission(updatedMission),
    tasks: snapshotTasks
  };

  const event: MissionEventRecord = {
    id: nextEventId(events),
    mission_id: mission.id,
    from_state: mission.state,
    to_state: mission.state,
    reason: `checkpoint: ${noteCheck.note}`,
    ts_unix: tsUnix
  };

  return {
    ok: true,
    checkpoint,
    mission: updatedMission,
    event,
    events: [...events, event]
  };
}

/**
 * Restore mission state, budget usage, and task DAG snapshot from a validated checkpoint.
 * Fails closed on:
 * - mismatched mission IDs
 * - terminal current mission states (completed, cancelled)
 * - invalid checkpoint notes or corrupted checkpoint DAG/budget
 * - disallowed state transitions (including waiting_approval without explicit approval)
 */
export function rollbackToCheckpoint(
  mission: MissionRecord,
  checkpoint: MissionCheckpointSnapshot,
  events: readonly MissionEventRecord[],
  context: RollbackContext = {},
  nowUnix?: number
): MissionRollbackResult {
  if (!isValidMissionId(mission.id)) {
    return {
      ok: false,
      code: 'INVALID_MISSION_ID',
      reason: `Invalid mission ID '${mission.id}'`
    };
  }

  if (checkpoint.mission_id !== mission.id || checkpoint.mission.id !== mission.id) {
    return {
      ok: false,
      code: 'CHECKPOINT_MISMATCH',
      reason: `Checkpoint mission ID '${checkpoint.mission_id}' does not match '${mission.id}'`
    };
  }

  if (!isMissionState(mission.state)) {
    return {
      ok: false,
      code: 'INVALID_STATE',
      reason: `Unknown mission state '${mission.state}'`
    };
  }

  if (isTerminalMissionState(mission.state)) {
    return {
      ok: false,
      code: 'TERMINAL_MISSION_STATE',
      reason: `Cannot rollback mission from terminal state '${mission.state}'`
    };
  }

  const noteCheck = validateCheckpointNote(context.note ?? checkpoint.note);
  if (!noteCheck.ok) {
    return mapCheckpointFailure(noteCheck);
  }

  const dagCheck = validateMissionDag(checkpoint.tasks);
  if (!dagCheck.ok) {
    return dagCheck;
  }

  const budgetCheck = validateMissionBudget(checkpoint.mission);
  if (!budgetCheck.ok) {
    return mapBudgetFailure(budgetCheck);
  }

  if (mission.state !== checkpoint.state) {
    const transition = evaluateMissionTransition(mission.state, checkpoint.state, context);
    if (!transition.ok) {
      return mapTransitionFailure(transition);
    }
  }

  const tsUnix = defaultNowUnix(nowUnix);
  const restoredMission: MissionRecord = {
    ...cloneMission(checkpoint.mission),
    state: checkpoint.state,
    checkpoint_note: noteCheck.note,
    updated_at_unix: tsUnix
  };

  const restoredTasks = dagCheck.orderedTasks.map(cloneTask);

  const event: MissionEventRecord = {
    id: nextEventId(events),
    mission_id: mission.id,
    from_state: mission.state,
    to_state: checkpoint.state,
    reason: context.reason?.trim() || `rollback: ${noteCheck.note}`,
    ts_unix: tsUnix
  };

  return {
    ok: true,
    mission: restoredMission,
    tasks: restoredTasks,
    event,
    events: [...events, event]
  };
}
