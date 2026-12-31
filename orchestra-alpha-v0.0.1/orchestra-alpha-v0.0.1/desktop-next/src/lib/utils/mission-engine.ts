// SPDX-License-Identifier: Apache-2.0
// Deterministic, fail-closed Mission Engine Runtime Controller.
// Unifies mission.ts (12-state FSM, budget/ID/checkpoint guards),
// mission-dag.ts (DAG validation, runnable frontier, budget consumption, checkpoints, rollback),
// and slash-commands.ts (16 Singularity slash commands & permission-scope guard).

import {
  MAX_CHECKPOINT_NOTE_LENGTH,
  MAX_MISSIONS,
  MAX_OBJECTIVE_LENGTH,
  MAX_REQUEST_BUDGET,
  MAX_TASKS_PER_MISSION,
  MAX_TOKEN_BUDGET,
  isMissionState,
  isTerminalMissionState,
  isValidMissionId,
  validateCheckpointNote,
  validateMissionBudget,
  type MissionEventRecord,
  type MissionPriority,
  type MissionRecord,
  type MissionState,
  type MissionTaskRecord,
  type MissionTransitionContext
} from '../types/mission';
import {
  advanceMissionState,
  consumeMissionBudget,
  createMissionCheckpoint,
  rollbackToCheckpoint,
  selectRunnableTasks,
  validateMissionDag,
  type MissionBudgetDelta,
  type MissionCheckpointSnapshot,
  type MissionDagPlan,
  type MissionSchedulerErrorCode,
  type RunnableTasksOptions
} from './mission-dag';
import {
  evaluateSlashCommand,
  parseSlashCommand,
  type SingularityCommandName,
  type SlashBlockCode,
  type SlashCommandSpec,
  type SlashExecutionContext,
  type SlashParseErrorReason
} from './slash-commands';

export const MISSION_ENGINE_SNAPSHOT_VERSION = 1;
export const MAX_EVENTS_PER_MISSION = 250;
export const MAX_CHECKPOINTS_PER_MISSION = 50;
export const MAX_SNAPSHOT_BYTES = 2 * 1024 * 1024; // 2 MiB
export const DEFAULT_REQUEST_BUDGET = 100;
export const DEFAULT_TOKEN_BUDGET = 100_000;

const UTF8_ENCODER = new TextEncoder();

export type MissionEngineErrorCode =
  | MissionSchedulerErrorCode
  | SlashBlockCode
  | SlashParseErrorReason
  | 'MISSION_NOT_FOUND'
  | 'NO_ACTIVE_MISSION'
  | 'MISSION_ALREADY_EXISTS'
  | 'MISSION_CAP_EXCEEDED'
  | 'OBJECTIVE_INVALID'
  | 'TASK_NOT_FOUND'
  | 'CHECKPOINT_NOT_FOUND'
  | 'CHECKPOINT_CAP_EXCEEDED'
  | 'SNAPSHOT_TOO_LARGE'
  | 'SNAPSHOT_INVALID_JSON'
  | 'SNAPSHOT_INVALID_SCHEMA'
  | 'UNSUPPORTED_COMMAND';

export interface MissionEngineError {
  ok: false;
  code: MissionEngineErrorCode;
  reason: string;
  details?: string[];
}

export type MissionEngineResult<T> = { ok: true; value: T } | MissionEngineError;

export interface MissionEngineOptions {
  clock?: () => number;
  maxMissions?: number;
  maxEventsPerMission?: number;
  maxCheckpointsPerMission?: number;
  maxSnapshotBytes?: number;
  defaultRequestBudget?: number;
  defaultTokenBudget?: number;
  defaultOwner?: string;
  defaultProjectScope?: string;
  defaultPermissionScope?: string;
}

export interface CreateMissionInput {
  id: string;
  objective: string;
  owner?: string;
  project_scope?: string;
  priority?: MissionPriority | string;
  request_budget?: number;
  token_budget?: number;
  permission_scope?: string;
  acceptance_criteria?: string[];
  tasks?: readonly MissionTaskRecord[];
  setActive?: boolean;
}

export interface SetMissionPlanOptions {
  transitionToReady?: boolean;
  reason?: string;
}

export interface CompleteTaskOptions {
  verified?: boolean;
  outputPreview?: string;
  budgetDelta?: MissionBudgetDelta;
  reason?: string;
}

export interface FailTaskOptions {
  outputPreview?: string;
  budgetDelta?: MissionBudgetDelta;
  failMission?: boolean;
  reason?: string;
}

export interface MissionSummary {
  mission: MissionRecord;
  tasks: MissionTaskRecord[];
  checkpoints: MissionCheckpointSnapshot[];
  events: MissionEventRecord[];
  isActive: boolean;
}

export interface SlashDispatchResult {
  command: SingularityCommandName;
  spec: SlashCommandSpec;
  args: string;
  activeMissionId: string | null;
  mission: MissionRecord | null;
  checkpoint?: MissionCheckpointSnapshot;
  auditSummary?: {
    missionCount: number;
    activeMissionId: string | null;
    eventCount: number;
    checkpointCount: number;
    state: MissionState | null;
    requestsUsed: number;
    requestBudget: number;
    tokensUsed: number;
    tokenBudget: number;
  };
  event: MissionEventRecord | null;
  message: string;
}

export interface MissionEngineSnapshotPayload {
  version: typeof MISSION_ENGINE_SNAPSHOT_VERSION;
  activeMissionId: string | null;
  missionSequence: number;
  missions: MissionRecord[];
  tasksByMission: Record<string, MissionTaskRecord[]>;
  checkpointsByMission: Record<string, MissionCheckpointSnapshot[]>;
  eventsByMission: Record<string, MissionEventRecord[]>;
}

export interface SnapshotImportSummary {
  missionCount: number;
  taskCount: number;
  checkpointCount: number;
  eventCount: number;
  activeMissionId: string | null;
}

function compareIds(a: string, b: string): number {
  if (a < b) return -1;
  if (a > b) return 1;
  return 0;
}

function isPlainObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isSafeNonNegativeInt(value: unknown): value is number {
  return typeof value === 'number' && Number.isSafeInteger(value) && value >= 0;
}

function cloneMission(mission: MissionRecord): MissionRecord {
  return {
    ...mission,
    acceptance_criteria: [...mission.acceptance_criteria]
  };
}

function cloneTask(task: MissionTaskRecord): MissionTaskRecord {
  return {
    ...task,
    depends_on: [...task.depends_on]
  };
}

function cloneEvent(event: MissionEventRecord): MissionEventRecord {
  return { ...event };
}

function cloneCheckpoint(checkpoint: MissionCheckpointSnapshot): MissionCheckpointSnapshot {
  return {
    ...checkpoint,
    mission: cloneMission(checkpoint.mission),
    tasks: checkpoint.tasks.map(cloneTask)
  };
}

function fail(
  code: MissionEngineErrorCode,
  reason: string,
  details?: string[]
): MissionEngineError {
  return details ? { ok: false, code, reason, details } : { ok: false, code, reason };
}

function validateObjective(objective: string): MissionEngineResult<string> {
  const trimmed = objective.trim();
  const byteLength = UTF8_ENCODER.encode(trimmed).length;
  if (byteLength === 0 || byteLength > MAX_OBJECTIVE_LENGTH) {
    return fail(
      'OBJECTIVE_INVALID',
      `Mission objective must be 1..=${MAX_OBJECTIVE_LENGTH} UTF-8 bytes`
    );
  }
  return { ok: true, value: trimmed };
}

function validateTaskShape(raw: unknown): raw is MissionTaskRecord {
  if (!isPlainObject(raw)) return false;
  if (typeof raw.id !== 'string' || typeof raw.title !== 'string') return false;
  if (typeof raw.command_kind !== 'string' || typeof raw.payload !== 'string') return false;
  if (!Array.isArray(raw.depends_on) || !raw.depends_on.every((d) => typeof d === 'string')) {
    return false;
  }
  if (typeof raw.assigned_agent !== 'string' || typeof raw.state !== 'string') return false;
  if (typeof raw.output_preview !== 'string' || typeof raw.verified !== 'boolean') return false;
  if (!isSafeNonNegativeInt(raw.updated_at_unix)) return false;
  return true;
}

function validateMissionShape(raw: unknown): MissionEngineResult<MissionRecord> {
  if (!isPlainObject(raw)) {
    return fail('SNAPSHOT_INVALID_SCHEMA', 'Mission entry must be an object');
  }
  if (typeof raw.id !== 'string' || !isValidMissionId(raw.id)) {
    return fail('INVALID_MISSION_ID', `Invalid mission ID '${String(raw.id)}'`);
  }
  if (typeof raw.owner !== 'string' || typeof raw.project_scope !== 'string') {
    return fail('SNAPSHOT_INVALID_SCHEMA', `Mission '${raw.id}' is missing owner or project_scope`);
  }
  if (typeof raw.objective !== 'string') {
    return fail('OBJECTIVE_INVALID', `Mission '${raw.id}' objective must be a string`);
  }
  const objCheck = validateObjective(raw.objective);
  if (!objCheck.ok) return objCheck;

  if (typeof raw.priority !== 'string' || typeof raw.permission_scope !== 'string') {
    return fail(
      'SNAPSHOT_INVALID_SCHEMA',
      `Mission '${raw.id}' is missing priority or permission_scope`
    );
  }
  if (typeof raw.state !== 'string' || !isMissionState(raw.state)) {
    return fail('INVALID_STATE', `Unknown mission state '${String(raw.state)}'`);
  }
  if (
    !isSafeNonNegativeInt(raw.request_budget) ||
    !isSafeNonNegativeInt(raw.requests_used) ||
    !isSafeNonNegativeInt(raw.token_budget) ||
    !isSafeNonNegativeInt(raw.tokens_used)
  ) {
    return fail('BUDGET_INVALID', `Mission '${raw.id}' has invalid budget fields`);
  }
  const budgetCheck = validateMissionBudget({
    request_budget: raw.request_budget,
    requests_used: raw.requests_used,
    token_budget: raw.token_budget,
    tokens_used: raw.tokens_used
  });
  if (!budgetCheck.ok) {
    return fail(
      budgetCheck.code === 'INVALID_BUDGET' ? 'BUDGET_INVALID' : budgetCheck.code,
      budgetCheck.reason
    );
  }
  if (
    !Array.isArray(raw.acceptance_criteria) ||
    !raw.acceptance_criteria.every((c) => typeof c === 'string')
  ) {
    return fail(
      'SNAPSHOT_INVALID_SCHEMA',
      `Mission '${raw.id}' acceptance_criteria must be a string array`
    );
  }
  if (typeof raw.checkpoint_note !== 'string') {
    return fail('SNAPSHOT_INVALID_SCHEMA', `Mission '${raw.id}' checkpoint_note must be a string`);
  }
  if (UTF8_ENCODER.encode(raw.checkpoint_note).length > MAX_CHECKPOINT_NOTE_LENGTH) {
    return fail('NOTE_TOO_LONG', `Mission '${raw.id}' checkpoint_note exceeds max byte length`);
  }
  if (!isSafeNonNegativeInt(raw.created_at_unix) || !isSafeNonNegativeInt(raw.updated_at_unix)) {
    return fail('SNAPSHOT_INVALID_SCHEMA', `Mission '${raw.id}' timestamps must be safe integers`);
  }

  return {
    ok: true,
    value: {
      id: raw.id,
      owner: raw.owner,
      objective: objCheck.value,
      project_scope: raw.project_scope,
      priority: raw.priority,
      state: raw.state,
      request_budget: raw.request_budget,
      requests_used: raw.requests_used,
      token_budget: raw.token_budget,
      tokens_used: raw.tokens_used,
      permission_scope: raw.permission_scope,
      acceptance_criteria: [...raw.acceptance_criteria],
      checkpoint_note: raw.checkpoint_note,
      created_at_unix: raw.created_at_unix,
      updated_at_unix: raw.updated_at_unix
    }
  };
}

function validateEventShape(raw: unknown, missionId: string): MissionEngineResult<MissionEventRecord> {
  if (!isPlainObject(raw)) {
    return fail('SNAPSHOT_INVALID_SCHEMA', `Event for mission '${missionId}' must be an object`);
  }
  if (!isSafeNonNegativeInt(raw.id) || raw.id < 1) {
    return fail('SNAPSHOT_INVALID_SCHEMA', `Event ID for mission '${missionId}' must be >= 1`);
  }
  if (raw.mission_id !== missionId) {
    return fail(
      'SNAPSHOT_INVALID_SCHEMA',
      `Event mission_id '${String(raw.mission_id)}' does not match '${missionId}'`
    );
  }
  if (raw.from_state !== null && (typeof raw.from_state !== 'string' || !isMissionState(raw.from_state))) {
    return fail('INVALID_STATE', `Event has invalid from_state '${String(raw.from_state)}'`);
  }
  if (typeof raw.to_state !== 'string' || !isMissionState(raw.to_state)) {
    return fail('INVALID_STATE', `Event has invalid to_state '${String(raw.to_state)}'`);
  }
  if (typeof raw.reason !== 'string' || !isSafeNonNegativeInt(raw.ts_unix)) {
    return fail('SNAPSHOT_INVALID_SCHEMA', `Event for mission '${missionId}' has invalid fields`);
  }

  return {
    ok: true,
    value: {
      id: raw.id,
      mission_id: missionId,
      from_state: raw.from_state,
      to_state: raw.to_state,
      reason: raw.reason,
      ts_unix: raw.ts_unix
    }
  };
}

/**
 * Deterministic Mission Engine Runtime Controller.
 *
 * Unifies:
 * - 12-state mission FSM & fail-closed Shield approval guards (`mission.ts`)
 * - DAG topological validation, runnable task selection, budget tracking, checkpoints, rollback (`mission-dag.ts`)
 * - 16 Singularity slash commands & permission-scope evaluation (`slash-commands.ts`)
 * - Fail-closed versioned JSON snapshot serialization/deserialization
 */
export class MissionEngine {
  private readonly clock: () => number;
  private readonly maxMissions: number;
  private readonly maxEventsPerMission: number;
  private readonly maxCheckpointsPerMission: number;
  private readonly maxSnapshotBytes: number;
  private readonly defaultRequestBudget: number;
  private readonly defaultTokenBudget: number;
  private readonly defaultOwner: string;
  private readonly defaultProjectScope: string;
  private readonly defaultPermissionScope: string;

  private missions = new Map<string, MissionRecord>();
  private tasksByMission = new Map<string, MissionTaskRecord[]>();
  private checkpointsByMission = new Map<string, MissionCheckpointSnapshot[]>();
  private eventsByMission = new Map<string, MissionEventRecord[]>();
  private activeMissionId: string | null = null;
  private missionSequence = 0;

  constructor(options: MissionEngineOptions = {}) {
    this.clock = options.clock ?? (() => Math.floor(Date.now() / 1000));
    this.maxMissions = Math.max(1, Math.min(options.maxMissions ?? MAX_MISSIONS, MAX_MISSIONS));
    this.maxEventsPerMission = Math.max(
      1,
      Math.min(options.maxEventsPerMission ?? MAX_EVENTS_PER_MISSION, 10_000)
    );
    this.maxCheckpointsPerMission = Math.max(
      1,
      Math.min(options.maxCheckpointsPerMission ?? MAX_CHECKPOINTS_PER_MISSION, 500)
    );
    this.maxSnapshotBytes = Math.max(
      1024,
      Math.min(options.maxSnapshotBytes ?? MAX_SNAPSHOT_BYTES, 16 * 1024 * 1024)
    );
    this.defaultRequestBudget = Math.max(
      0,
      Math.min(options.defaultRequestBudget ?? DEFAULT_REQUEST_BUDGET, MAX_REQUEST_BUDGET)
    );
    this.defaultTokenBudget = Math.max(
      0,
      Math.min(options.defaultTokenBudget ?? DEFAULT_TOKEN_BUDGET, MAX_TOKEN_BUDGET)
    );
    this.defaultOwner = options.defaultOwner ?? 'owner-local';
    this.defaultProjectScope = options.defaultProjectScope ?? 'desktop-next';
    this.defaultPermissionScope = options.defaultPermissionScope ?? 'workspace:write';
  }

  private now(): number {
    const raw = this.clock();
    return Number.isSafeInteger(raw) && raw >= 0 ? raw : Math.floor(Date.now() / 1000);
  }

  private nextEventId(events: readonly MissionEventRecord[]): number {
    let maxId = 0;
    for (const event of events) {
      if (Number.isSafeInteger(event.id) && event.id > maxId) {
        maxId = event.id;
      }
    }
    return maxId + 1;
  }

  private trimEvents(events: readonly MissionEventRecord[]): MissionEventRecord[] {
    if (events.length <= this.maxEventsPerMission) {
      return events.map(cloneEvent);
    }
    return events.slice(events.length - this.maxEventsPerMission).map(cloneEvent);
  }

  private appendEvent(
    missionId: string,
    fromState: MissionState | null,
    toState: MissionState,
    reason: string
  ): MissionEventRecord {
    const existing = this.eventsByMission.get(missionId) ?? [];
    const event: MissionEventRecord = {
      id: this.nextEventId(existing),
      mission_id: missionId,
      from_state: fromState,
      to_state: toState,
      reason: reason.trim() || `event:${toState}`,
      ts_unix: this.now()
    };
    this.eventsByMission.set(missionId, this.trimEvents([...existing, event]));
    return cloneEvent(event);
  }

  private requireMission(missionId?: string | null): MissionEngineResult<MissionRecord> {
    const targetId = missionId ?? this.activeMissionId;
    if (!targetId) {
      return fail('NO_ACTIVE_MISSION', 'No active mission is selected');
    }
    const mission = this.missions.get(targetId);
    if (!mission) {
      return fail('MISSION_NOT_FOUND', `Mission '${targetId}' was not found`);
    }
    return { ok: true, value: mission };
  }

  // ---------------------------------------------------------------------------
  // Mission Creation & Selection
  // ---------------------------------------------------------------------------

  createMission(input: CreateMissionInput): MissionEngineResult<MissionRecord> {
    if (this.missions.size >= this.maxMissions) {
      return fail(
        'MISSION_CAP_EXCEEDED',
        `Mission count reached MAX_MISSIONS (${this.maxMissions})`
      );
    }

    if (!isValidMissionId(input.id)) {
      return fail('INVALID_MISSION_ID', `Invalid mission ID '${input.id}'`);
    }
    const id = input.id.trim();

    if (this.missions.has(id)) {
      return fail('MISSION_ALREADY_EXISTS', `Mission '${id}' already exists`);
    }

    const objectiveCheck = validateObjective(input.objective);
    if (!objectiveCheck.ok) {
      return objectiveCheck;
    }

    const requestBudget = input.request_budget ?? this.defaultRequestBudget;
    const tokenBudget = input.token_budget ?? this.defaultTokenBudget;
    const budgetCheck = validateMissionBudget({
      request_budget: requestBudget,
      requests_used: 0,
      token_budget: tokenBudget,
      tokens_used: 0
    });
    if (!budgetCheck.ok) {
      return fail(
        budgetCheck.code === 'INVALID_BUDGET' ? 'BUDGET_INVALID' : budgetCheck.code,
        budgetCheck.reason
      );
    }

    let orderedTasks: MissionTaskRecord[] = [];
    if (input.tasks !== undefined) {
      if (input.tasks.length > MAX_TASKS_PER_MISSION) {
        return fail(
          'TASK_CAP_EXCEEDED',
          `Mission task count (${input.tasks.length}) exceeds MAX_TASKS_PER_MISSION (${MAX_TASKS_PER_MISSION})`
        );
      }
      const dag = validateMissionDag(input.tasks);
      if (!dag.ok) {
        return fail(dag.code, dag.reason, dag.details);
      }
      orderedTasks = dag.orderedTasks.map(cloneTask);
    }

    const tsUnix = this.now();
    const mission: MissionRecord = {
      id,
      owner: input.owner?.trim() || this.defaultOwner,
      objective: objectiveCheck.value,
      project_scope: input.project_scope?.trim() || this.defaultProjectScope,
      priority: input.priority ?? 'normal',
      state: 'draft',
      request_budget: requestBudget,
      requests_used: 0,
      token_budget: tokenBudget,
      tokens_used: 0,
      permission_scope: input.permission_scope?.trim() || this.defaultPermissionScope,
      acceptance_criteria: input.acceptance_criteria ? [...input.acceptance_criteria] : [],
      checkpoint_note: '',
      created_at_unix: tsUnix,
      updated_at_unix: tsUnix
    };

    this.missions.set(id, mission);
    this.tasksByMission.set(id, orderedTasks);
    this.checkpointsByMission.set(id, []);
    this.eventsByMission.set(id, []);
    this.appendEvent(id, null, 'draft', `created mission '${id}'`);

    if (input.setActive !== false) {
      this.activeMissionId = id;
    }

    return { ok: true, value: cloneMission(mission) };
  }

  getActiveMissionId(): string | null {
    return this.activeMissionId;
  }

  setActiveMission(missionId: string): MissionEngineResult<MissionRecord> {
    if (!this.missions.has(missionId)) {
      return fail('MISSION_NOT_FOUND', `Mission '${missionId}' was not found`);
    }
    this.activeMissionId = missionId;
    return { ok: true, value: cloneMission(this.missions.get(missionId)!) };
  }

  getMission(missionId: string): MissionRecord | null {
    const mission = this.missions.get(missionId);
    return mission ? cloneMission(mission) : null;
  }

  listMissions(): MissionRecord[] {
    return [...this.missions.values()]
      .sort((a, b) => compareIds(a.id, b.id))
      .map(cloneMission);
  }

  getTasks(missionId: string): MissionTaskRecord[] {
    return (this.tasksByMission.get(missionId) ?? []).map(cloneTask);
  }

  getEvents(missionId: string): MissionEventRecord[] {
    return (this.eventsByMission.get(missionId) ?? []).map(cloneEvent);
  }

  getCheckpoints(missionId: string): MissionCheckpointSnapshot[] {
    return (this.checkpointsByMission.get(missionId) ?? []).map(cloneCheckpoint);
  }

  getMissionSummary(missionId?: string): MissionEngineResult<MissionSummary> {
    const found = this.requireMission(missionId);
    if (!found.ok) return found;
    const id = found.value.id;
    return {
      ok: true,
      value: {
        mission: cloneMission(found.value),
        tasks: this.getTasks(id),
        checkpoints: this.getCheckpoints(id),
        events: this.getEvents(id),
        isActive: this.activeMissionId === id
      }
    };
  }

  // ---------------------------------------------------------------------------
  // Plan / DAG Validation & Runnable Dispatch
  // ---------------------------------------------------------------------------

  setMissionPlan(
    missionId: string,
    tasks: readonly MissionTaskRecord[],
    options: SetMissionPlanOptions = {}
  ): MissionEngineResult<{ mission: MissionRecord; plan: MissionDagPlan }> {
    const found = this.requireMission(missionId);
    if (!found.ok) return found;
    const mission = found.value;

    if (isTerminalMissionState(mission.state)) {
      return fail(
        'TERMINAL_MISSION_STATE',
        `Cannot update plan for terminal mission state '${mission.state}'`
      );
    }

    const dag = validateMissionDag(tasks);
    if (!dag.ok) {
      return fail(dag.code, dag.reason, dag.details);
    }

    let nextMission = mission;
    if (options.transitionToReady && mission.state !== 'ready') {
      const events = this.eventsByMission.get(missionId) ?? [];
      const adv = advanceMissionState(
        mission,
        'ready',
        events,
        { reason: options.reason ?? 'plan validated and ready' },
        this.now()
      );
      if (!adv.ok) {
        return fail(adv.code, adv.reason, adv.details);
      }
      nextMission = adv.mission;
      this.eventsByMission.set(missionId, this.trimEvents(adv.events));
    } else {
      nextMission = {
        ...cloneMission(mission),
        updated_at_unix: this.now()
      };
      this.appendEvent(
        missionId,
        mission.state,
        mission.state,
        options.reason ?? `plan validated (${dag.orderedIds.length} tasks)`
      );
    }

    this.missions.set(missionId, nextMission);
    this.tasksByMission.set(missionId, dag.orderedTasks.map(cloneTask));

    return {
      ok: true,
      value: {
        mission: cloneMission(nextMission),
        plan: dag
      }
    };
  }

  getRunnableTasks(
    missionId: string,
    options: RunnableTasksOptions = {}
  ): MissionEngineResult<{
    runnable: MissionTaskRecord[];
    taskIds: string[];
    blockedTaskIds: string[];
    completedTaskIds: string[];
  }> {
    const found = this.requireMission(missionId);
    if (!found.ok) return found;
    const tasks = this.tasksByMission.get(missionId) ?? [];
    const res = selectRunnableTasks(found.value, tasks, options);
    if (!res.ok) {
      return fail(res.code, res.reason, res.details);
    }
    return {
      ok: true,
      value: {
        runnable: res.runnable.map(cloneTask),
        taskIds: [...res.taskIds],
        blockedTaskIds: [...res.blockedTaskIds],
        completedTaskIds: [...res.completedTaskIds]
      }
    };
  }

  dispatchNextTasks(
    missionId: string,
    options: RunnableTasksOptions & { budgetDelta?: MissionBudgetDelta } = {}
  ): MissionEngineResult<{ mission: MissionRecord; dispatched: MissionTaskRecord[] }> {
    const found = this.requireMission(missionId);
    if (!found.ok) return found;
    const mission = found.value;
    const tasks = this.tasksByMission.get(missionId) ?? [];

    const selectable = selectRunnableTasks(mission, tasks, options);
    if (!selectable.ok) {
      return fail(selectable.code, selectable.reason, selectable.details);
    }

    if (selectable.runnable.length === 0) {
      return {
        ok: true,
        value: { mission: cloneMission(mission), dispatched: [] }
      };
    }

    let nextMission = cloneMission(mission);
    if (options.budgetDelta) {
      const consumed = consumeMissionBudget(nextMission, options.budgetDelta, this.now());
      if (!consumed.ok) {
        return fail(consumed.code, consumed.reason, consumed.details);
      }
      nextMission = consumed.mission;
    }

    const tsUnix = this.now();
    if (nextMission.state === 'ready') {
      const events = this.eventsByMission.get(missionId) ?? [];
      const adv = advanceMissionState(
        nextMission,
        'running',
        events,
        { reason: `dispatching ${selectable.taskIds.join(', ')}` },
        tsUnix
      );
      if (!adv.ok) {
        return fail(adv.code, adv.reason, adv.details);
      }
      nextMission = adv.mission;
      this.eventsByMission.set(missionId, this.trimEvents(adv.events));
    }

    const dispatchSet = new Set(selectable.taskIds);
    const updatedTasks = tasks.map((task) =>
      dispatchSet.has(task.id)
        ? { ...cloneTask(task), state: 'running', updated_at_unix: tsUnix }
        : cloneTask(task)
    );
    const dispatched = updatedTasks.filter((task) => dispatchSet.has(task.id)).map(cloneTask);

    this.missions.set(missionId, nextMission);
    this.tasksByMission.set(missionId, updatedTasks);
    if (mission.state === 'running') {
      this.appendEvent(
        missionId,
        nextMission.state,
        nextMission.state,
        `dispatched tasks: ${selectable.taskIds.join(', ')}`
      );
    }

    return {
      ok: true,
      value: {
        mission: cloneMission(nextMission),
        dispatched
      }
    };
  }

  completeTask(
    missionId: string,
    taskId: string,
    options: CompleteTaskOptions = {}
  ): MissionEngineResult<{ mission: MissionRecord; task: MissionTaskRecord }> {
    const found = this.requireMission(missionId);
    if (!found.ok) return found;
    const mission = found.value;

    if (isTerminalMissionState(mission.state)) {
      return fail(
        'TERMINAL_MISSION_STATE',
        `Cannot complete task in terminal mission state '${mission.state}'`
      );
    }

    const tasks = this.tasksByMission.get(missionId) ?? [];
    const idx = tasks.findIndex((t) => t.id === taskId);
    if (idx === -1) {
      return fail('TASK_NOT_FOUND', `Task '${taskId}' not found in mission '${missionId}'`);
    }

    let nextMission = cloneMission(mission);
    if (options.budgetDelta) {
      const consumed = consumeMissionBudget(nextMission, options.budgetDelta, this.now());
      if (!consumed.ok) {
        return fail(consumed.code, consumed.reason, consumed.details);
      }
      nextMission = consumed.mission;
    }

    const tsUnix = this.now();
    const updatedTask: MissionTaskRecord = {
      ...cloneTask(tasks[idx]!),
      state: 'completed',
      verified: options.verified ?? true,
      output_preview: options.outputPreview ?? tasks[idx]!.output_preview,
      updated_at_unix: tsUnix
    };
    const nextTasks = tasks.map((task, i) => (i === idx ? updatedTask : cloneTask(task)));

    this.missions.set(missionId, { ...nextMission, updated_at_unix: tsUnix });
    this.tasksByMission.set(missionId, nextTasks);
    this.appendEvent(
      missionId,
      nextMission.state,
      nextMission.state,
      options.reason ?? `task completed: ${taskId} (verified=${String(updatedTask.verified)})`
    );

    return {
      ok: true,
      value: {
        mission: cloneMission(this.missions.get(missionId)!),
        task: cloneTask(updatedTask)
      }
    };
  }

  failTask(
    missionId: string,
    taskId: string,
    options: FailTaskOptions = {}
  ): MissionEngineResult<{ mission: MissionRecord; task: MissionTaskRecord }> {
    const found = this.requireMission(missionId);
    if (!found.ok) return found;
    const mission = found.value;

    if (isTerminalMissionState(mission.state)) {
      return fail(
        'TERMINAL_MISSION_STATE',
        `Cannot fail task in terminal mission state '${mission.state}'`
      );
    }

    const tasks = this.tasksByMission.get(missionId) ?? [];
    const idx = tasks.findIndex((t) => t.id === taskId);
    if (idx === -1) {
      return fail('TASK_NOT_FOUND', `Task '${taskId}' not found in mission '${missionId}'`);
    }

    let nextMission = cloneMission(mission);
    if (options.budgetDelta) {
      const consumed = consumeMissionBudget(nextMission, options.budgetDelta, this.now());
      if (!consumed.ok) {
        return fail(consumed.code, consumed.reason, consumed.details);
      }
      nextMission = consumed.mission;
    }

    const tsUnix = this.now();
    const updatedTask: MissionTaskRecord = {
      ...cloneTask(tasks[idx]!),
      state: 'failed',
      verified: false,
      output_preview: options.outputPreview ?? tasks[idx]!.output_preview,
      updated_at_unix: tsUnix
    };
    const nextTasks = tasks.map((task, i) => (i === idx ? updatedTask : cloneTask(task)));

    if (options.failMission && nextMission.state !== 'failed') {
      const events = this.eventsByMission.get(missionId) ?? [];
      const adv = advanceMissionState(
        nextMission,
        'failed',
        events,
        { reason: options.reason ?? `task failed: ${taskId}` },
        tsUnix
      );
      if (!adv.ok) {
        return fail(adv.code, adv.reason, adv.details);
      }
      nextMission = adv.mission;
      this.eventsByMission.set(missionId, this.trimEvents(adv.events));
    } else {
      nextMission = { ...nextMission, updated_at_unix: tsUnix };
      this.appendEvent(
        missionId,
        nextMission.state,
        nextMission.state,
        options.reason ?? `task failed: ${taskId}`
      );
    }

    this.missions.set(missionId, nextMission);
    this.tasksByMission.set(missionId, nextTasks);

    return {
      ok: true,
      value: {
        mission: cloneMission(nextMission),
        task: cloneTask(updatedTask)
      }
    };
  }

  // ---------------------------------------------------------------------------
  // Lifecycle Transitions, Budget & Shield Approval Gating
  // ---------------------------------------------------------------------------

  consumeBudget(
    missionId: string,
    delta: MissionBudgetDelta
  ): MissionEngineResult<{
    mission: MissionRecord;
    remainingRequests: number;
    remainingTokens: number;
  }> {
    const found = this.requireMission(missionId);
    if (!found.ok) return found;
    const res = consumeMissionBudget(found.value, delta, this.now());
    if (!res.ok) {
      return fail(res.code, res.reason, res.details);
    }
    this.missions.set(missionId, res.mission);
    return {
      ok: true,
      value: {
        mission: cloneMission(res.mission),
        remainingRequests: res.remainingRequests,
        remainingTokens: res.remainingTokens
      }
    };
  }

  advanceMission(
    missionId: string,
    targetState: MissionState,
    context: MissionTransitionContext = {}
  ): MissionEngineResult<{
    mission: MissionRecord;
    event: MissionEventRecord;
    requiresApproval: boolean;
  }> {
    const found = this.requireMission(missionId);
    if (!found.ok) return found;
    const events = this.eventsByMission.get(missionId) ?? [];
    const res = advanceMissionState(found.value, targetState, events, context, this.now());
    if (!res.ok) {
      return fail(res.code, res.reason, res.details);
    }
    this.missions.set(missionId, res.mission);
    this.eventsByMission.set(missionId, this.trimEvents(res.events));
    return {
      ok: true,
      value: {
        mission: cloneMission(res.mission),
        event: cloneEvent(res.event),
        requiresApproval: res.requiresApproval
      }
    };
  }

  requestApproval(
    missionId: string,
    reason: string
  ): MissionEngineResult<{ mission: MissionRecord; event: MissionEventRecord }> {
    const res = this.advanceMission(missionId, 'waiting_approval', { reason });
    if (!res.ok) return res;
    return { ok: true, value: { mission: res.value.mission, event: res.value.event } };
  }

  approveTransition(
    missionId: string,
    targetState: 'running' | 'ready',
    approverId: string,
    reason?: string
  ): MissionEngineResult<{ mission: MissionRecord; event: MissionEventRecord }> {
    const trimmedApprover = approverId.trim();
    if (!trimmedApprover) {
      return fail('APPROVAL_REQUIRED', 'Approver ID is required to grant Shield approval');
    }
    const res = this.advanceMission(missionId, targetState, {
      approvalGranted: true,
      approverId: trimmedApprover,
      reason: reason?.trim() || `approved by ${trimmedApprover}`
    });
    if (!res.ok) return res;
    return { ok: true, value: { mission: res.value.mission, event: res.value.event } };
  }

  // ---------------------------------------------------------------------------
  // Checkpoints & Verified Rollback
  // ---------------------------------------------------------------------------

  createCheckpoint(
    missionId: string,
    note: string
  ): MissionEngineResult<{
    checkpoint: MissionCheckpointSnapshot;
    mission: MissionRecord;
    event: MissionEventRecord;
  }> {
    const found = this.requireMission(missionId);
    if (!found.ok) return found;
    const checkpoints = this.checkpointsByMission.get(missionId) ?? [];
    if (checkpoints.length >= this.maxCheckpointsPerMission) {
      return fail(
        'CHECKPOINT_CAP_EXCEEDED',
        `Mission '${missionId}' reached checkpoint cap (${this.maxCheckpointsPerMission})`
      );
    }

    const tasks = this.tasksByMission.get(missionId) ?? [];
    const events = this.eventsByMission.get(missionId) ?? [];
    const res = createMissionCheckpoint(found.value, tasks, events, note, this.now());
    if (!res.ok) {
      return fail(res.code, res.reason, res.details);
    }

    this.missions.set(missionId, res.mission);
    this.checkpointsByMission.set(missionId, [...checkpoints, cloneCheckpoint(res.checkpoint)]);
    this.eventsByMission.set(missionId, this.trimEvents(res.events));

    return {
      ok: true,
      value: {
        checkpoint: cloneCheckpoint(res.checkpoint),
        mission: cloneMission(res.mission),
        event: cloneEvent(res.event)
      }
    };
  }

  rollback(
    missionId: string,
    options: {
      checkpointIndex?: number;
      checkpointNote?: string;
      approvalGranted?: boolean;
      approverId?: string | null;
      reason?: string;
      note?: string;
    } = {}
  ): MissionEngineResult<{
    mission: MissionRecord;
    tasks: MissionTaskRecord[];
    event: MissionEventRecord;
    checkpoint: MissionCheckpointSnapshot;
  }> {
    const found = this.requireMission(missionId);
    if (!found.ok) return found;
    const checkpoints = this.checkpointsByMission.get(missionId) ?? [];
    if (checkpoints.length === 0) {
      return fail('CHECKPOINT_NOT_FOUND', `Mission '${missionId}' has no checkpoints`);
    }

    let checkpoint: MissionCheckpointSnapshot | undefined;
    if (options.checkpointIndex !== undefined) {
      checkpoint = checkpoints[options.checkpointIndex];
    } else if (options.checkpointNote !== undefined && options.checkpointNote.trim().length > 0) {
      const targetNote = options.checkpointNote.trim();
      for (let i = checkpoints.length - 1; i >= 0; i -= 1) {
        if (checkpoints[i]!.note === targetNote) {
          checkpoint = checkpoints[i];
          break;
        }
      }
    } else {
      checkpoint = checkpoints[checkpoints.length - 1];
    }

    if (!checkpoint) {
      return fail('CHECKPOINT_NOT_FOUND', `Matching checkpoint not found for '${missionId}'`);
    }

    const events = this.eventsByMission.get(missionId) ?? [];
    const res = rollbackToCheckpoint(
      found.value,
      checkpoint,
      events,
      {
        approvalGranted: options.approvalGranted,
        approverId: options.approverId,
        reason: options.reason,
        note: options.note
      },
      this.now()
    );
    if (!res.ok) {
      return fail(res.code, res.reason, res.details);
    }

    this.missions.set(missionId, res.mission);
    this.tasksByMission.set(missionId, res.tasks.map(cloneTask));
    this.eventsByMission.set(missionId, this.trimEvents(res.events));

    return {
      ok: true,
      value: {
        mission: cloneMission(res.mission),
        tasks: res.tasks.map(cloneTask),
        event: cloneEvent(res.event),
        checkpoint: cloneCheckpoint(checkpoint)
      }
    };
  }

  // ---------------------------------------------------------------------------
  // 16 Singularity Slash Command Dispatcher
  // ---------------------------------------------------------------------------

  executeSlashCommand(
    input: string,
    context: SlashExecutionContext = {}
  ): MissionEngineResult<SlashDispatchResult> {
    const parsed = parseSlashCommand(input);
    if (!parsed.ok) {
      return fail(parsed.reason, `Failed to parse slash command '${parsed.rawCommand}'`);
    }

    const check = evaluateSlashCommand(parsed, context);
    if (!check.allowed) {
      if (this.activeMissionId && this.missions.has(this.activeMissionId)) {
        const active = this.missions.get(this.activeMissionId)!;
        this.appendEvent(
          active.id,
          active.state,
          active.state,
          `slash blocked ${parsed.command.command} (${check.code}): ${check.reason}`
        );
      }
      return fail(check.code, check.reason);
    }

    const { command, args } = check;
    const base = {
      command: command.name,
      spec: command,
      args,
      activeMissionId: this.activeMissionId
    };

    switch (command.name) {
      case 'goal': {
        this.missionSequence += 1;
        const id = `mission-${this.missionSequence}`;
        const created = this.createMission({ id, objective: args, setActive: true });
        if (!created.ok) return created;
        const events = this.getEvents(id);
        return {
          ok: true,
          value: {
            ...base,
            activeMissionId: id,
            mission: created.value,
            event: events[events.length - 1] ?? null,
            message: `Created draft mission '${id}'`
          }
        };
      }

      case 'plan': {
        const found = this.requireMission();
        if (!found.ok) return found;
        const mission = found.value;
        if (mission.state === 'draft') {
          const adv = this.advanceMission(mission.id, 'planning', {
            reason: args ? `slash /plan: ${args}` : 'slash /plan'
          });
          if (!adv.ok) return adv;
          return {
            ok: true,
            value: {
              ...base,
              mission: adv.value.mission,
              event: adv.value.event,
              message: `Mission '${mission.id}' transitioned to planning`
            }
          };
        }
        const event = this.appendEvent(
          mission.id,
          mission.state,
          mission.state,
          args ? `slash /plan: ${args}` : 'slash /plan refined'
        );
        return {
          ok: true,
          value: {
            ...base,
            mission: cloneMission(mission),
            event,
            message: `Recorded plan refinement for '${mission.id}'`
          }
        };
      }

      case 'resume': {
        const targetId = args.length > 0 ? args : this.activeMissionId;
        if (!targetId) {
          return fail('NO_ACTIVE_MISSION', 'No active mission to resume');
        }
        const setRes = this.setActiveMission(targetId);
        if (!setRes.ok) return setRes;
        const mission = setRes.value;
        if (mission.state === 'ready' || mission.state === 'running') {
          const event = this.appendEvent(
            mission.id,
            mission.state,
            mission.state,
            `slash /resume: mission already ${mission.state}`
          );
          return {
            ok: true,
            value: {
              ...base,
              activeMissionId: mission.id,
              mission: cloneMission(mission),
              event,
              message: `Mission '${mission.id}' is already ${mission.state}`
            }
          };
        }
        const adv = this.advanceMission(mission.id, 'ready', {
          approvalGranted: context.approvalGranted,
          reason: `slash /resume`
        });
        if (!adv.ok) return adv;
        return {
          ok: true,
          value: {
            ...base,
            activeMissionId: mission.id,
            mission: adv.value.mission,
            event: adv.value.event,
            message: `Resumed mission '${mission.id}' to ready`
          }
        };
      }

      case 'checkpoint': {
        const found = this.requireMission();
        if (!found.ok) return found;
        const note = args.length > 0 ? args : `checkpoint at ${found.value.state}`;
        const cp = this.createCheckpoint(found.value.id, note);
        if (!cp.ok) return cp;
        return {
          ok: true,
          value: {
            ...base,
            mission: cp.value.mission,
            checkpoint: cp.value.checkpoint,
            event: cp.value.event,
            message: `Saved checkpoint for '${found.value.id}': ${note}`
          }
        };
      }

      case 'rollback': {
        const found = this.requireMission();
        if (!found.ok) return found;
        const rb = this.rollback(found.value.id, {
          checkpointNote: args.length > 0 ? args : undefined,
          approvalGranted: context.approvalGranted,
          reason: args.length > 0 ? `slash /rollback: ${args}` : 'slash /rollback'
        });
        if (!rb.ok) return rb;
        return {
          ok: true,
          value: {
            ...base,
            mission: rb.value.mission,
            checkpoint: rb.value.checkpoint,
            event: rb.value.event,
            message: `Rolled back mission '${found.value.id}' to '${rb.value.checkpoint.note}'`
          }
        };
      }

      case 'audit': {
        const active = this.activeMissionId ? this.missions.get(this.activeMissionId) ?? null : null;
        const eventCount = active ? (this.eventsByMission.get(active.id)?.length ?? 0) : 0;
        const checkpointCount = active
          ? (this.checkpointsByMission.get(active.id)?.length ?? 0)
          : 0;
        const event = active
          ? this.appendEvent(
              active.id,
              active.state,
              active.state,
              args ? `slash /audit: ${args}` : 'slash /audit'
            )
          : null;
        return {
          ok: true,
          value: {
            ...base,
            mission: active ? cloneMission(active) : null,
            auditSummary: {
              missionCount: this.missions.size,
              activeMissionId: this.activeMissionId,
              eventCount,
              checkpointCount,
              state: active?.state ?? null,
              requestsUsed: active?.requests_used ?? 0,
              requestBudget: active?.request_budget ?? 0,
              tokensUsed: active?.tokens_used ?? 0,
              tokenBudget: active?.token_budget ?? 0
            },
            event,
            message: active
              ? `Audited mission '${active.id}' (${eventCount} events, ${checkpointCount} checkpoints)`
              : `Audited engine (${this.missions.size} missions, no active mission)`
          }
        };
      }

      case 'stop': {
        const active = this.activeMissionId ? this.missions.get(this.activeMissionId) ?? null : null;
        if (!active) {
          return {
            ok: true,
            value: {
              ...base,
              mission: null,
              event: null,
              message: 'No active mission to stop'
            }
          };
        }
        if (isTerminalMissionState(active.state)) {
          return {
            ok: true,
            value: {
              ...base,
              mission: cloneMission(active),
              event: null,
              message: `Mission '${active.id}' is already in terminal state '${active.state}'`
            }
          };
        }
        const adv = this.advanceMission(active.id, 'cancelled', {
          reason: args ? `slash /stop: ${args}` : 'slash /stop emergency halt'
        });
        if (!adv.ok) return adv;
        return {
          ok: true,
          value: {
            ...base,
            mission: adv.value.mission,
            event: adv.value.event,
            message: `Stopped mission '${active.id}' (cancelled)`
          }
        };
      }

      case 'teamwork':
      case 'learn':
      case 'review':
      case 'test':
      case 'debug':
      case 'research':
      case 'build':
      case 'benchmark':
      case 'optimize': {
        const active = this.activeMissionId ? this.missions.get(this.activeMissionId) ?? null : null;
        const reason = args ? `slash /${command.name}: ${args}` : `slash /${command.name}`;
        const event = active
          ? this.appendEvent(active.id, active.state, active.state, reason)
          : null;
        return {
          ok: true,
          value: {
            ...base,
            mission: active ? cloneMission(active) : null,
            event,
            message: active
              ? `Dispatched ${command.command} on mission '${active.id}'`
              : `Dispatched ${command.command} (no active mission)`
          }
        };
      }
    }
  }

  // ---------------------------------------------------------------------------
  // Fail-Closed JSON Snapshot Serialization / Deserialization
  // ---------------------------------------------------------------------------

  exportSnapshot(): string {
    const missionIds = [...this.missions.keys()].sort(compareIds);
    const missions = missionIds.map((id) => cloneMission(this.missions.get(id)!));
    const tasksByMission: Record<string, MissionTaskRecord[]> = {};
    const checkpointsByMission: Record<string, MissionCheckpointSnapshot[]> = {};
    const eventsByMission: Record<string, MissionEventRecord[]> = {};

    for (const id of missionIds) {
      tasksByMission[id] = (this.tasksByMission.get(id) ?? []).map(cloneTask);
      checkpointsByMission[id] = (this.checkpointsByMission.get(id) ?? []).map(cloneCheckpoint);
      eventsByMission[id] = (this.eventsByMission.get(id) ?? []).map(cloneEvent);
    }

    const payload: MissionEngineSnapshotPayload = {
      version: MISSION_ENGINE_SNAPSHOT_VERSION,
      activeMissionId: this.activeMissionId,
      missionSequence: this.missionSequence,
      missions,
      tasksByMission,
      checkpointsByMission,
      eventsByMission
    };

    return JSON.stringify(payload);
  }

  importSnapshot(rawJson: string): MissionEngineResult<SnapshotImportSummary> {
    if (typeof rawJson !== 'string') {
      return fail('SNAPSHOT_INVALID_JSON', 'Snapshot payload must be a JSON string');
    }

    const byteLength = UTF8_ENCODER.encode(rawJson).length;
    if (byteLength > this.maxSnapshotBytes) {
      return fail(
        'SNAPSHOT_TOO_LARGE',
        `Snapshot payload (${byteLength} bytes) exceeds max limit (${this.maxSnapshotBytes} bytes)`
      );
    }

    let parsed: unknown;
    try {
      parsed = JSON.parse(rawJson);
    } catch {
      return fail('SNAPSHOT_INVALID_JSON', 'Snapshot payload is not valid JSON');
    }

    if (!isPlainObject(parsed)) {
      return fail('SNAPSHOT_INVALID_SCHEMA', 'Snapshot root must be a JSON object');
    }

    if (parsed.version !== MISSION_ENGINE_SNAPSHOT_VERSION) {
      return fail(
        'SNAPSHOT_INVALID_SCHEMA',
        `Unsupported snapshot version '${String(parsed.version)}'`
      );
    }

    if (!isSafeNonNegativeInt(parsed.missionSequence)) {
      return fail('SNAPSHOT_INVALID_SCHEMA', 'Snapshot missionSequence must be a safe integer');
    }

    if (!Array.isArray(parsed.missions)) {
      return fail('SNAPSHOT_INVALID_SCHEMA', 'Snapshot missions must be an array');
    }

    if (parsed.missions.length > this.maxMissions) {
      return fail(
        'MISSION_CAP_EXCEEDED',
        `Snapshot mission count (${parsed.missions.length}) exceeds cap (${this.maxMissions})`
      );
    }

    if (
      !isPlainObject(parsed.tasksByMission) ||
      !isPlainObject(parsed.checkpointsByMission) ||
      !isPlainObject(parsed.eventsByMission)
    ) {
      return fail(
        'SNAPSHOT_INVALID_SCHEMA',
        'Snapshot tasksByMission, checkpointsByMission, and eventsByMission must be objects'
      );
    }

    const nextMissions = new Map<string, MissionRecord>();
    const nextTasks = new Map<string, MissionTaskRecord[]>();
    const nextCheckpoints = new Map<string, MissionCheckpointSnapshot[]>();
    const nextEvents = new Map<string, MissionEventRecord[]>();

    let totalTasks = 0;
    let totalCheckpoints = 0;
    let totalEvents = 0;

    for (const rawMission of parsed.missions) {
      const mCheck = validateMissionShape(rawMission);
      if (!mCheck.ok) return mCheck;
      const mission = mCheck.value;
      if (nextMissions.has(mission.id)) {
        return fail('MISSION_ALREADY_EXISTS', `Duplicate mission ID '${mission.id}' in snapshot`);
      }

      // Tasks validation
      const rawTasks = parsed.tasksByMission[mission.id];
      if (!Array.isArray(rawTasks) || !rawTasks.every(validateTaskShape)) {
        return fail(
          'SNAPSHOT_INVALID_SCHEMA',
          `Invalid tasks array for mission '${mission.id}'`
        );
      }
      const dagCheck = validateMissionDag(rawTasks);
      if (!dagCheck.ok) {
        return fail(dagCheck.code, dagCheck.reason, dagCheck.details);
      }

      // Checkpoints validation
      const rawCheckpoints = parsed.checkpointsByMission[mission.id];
      if (!Array.isArray(rawCheckpoints)) {
        return fail(
          'SNAPSHOT_INVALID_SCHEMA',
          `Invalid checkpoints array for mission '${mission.id}'`
        );
      }
      if (rawCheckpoints.length > this.maxCheckpointsPerMission) {
        return fail(
          'CHECKPOINT_CAP_EXCEEDED',
          `Snapshot checkpoints for '${mission.id}' exceed cap (${this.maxCheckpointsPerMission})`
        );
      }
      const validatedCheckpoints: MissionCheckpointSnapshot[] = [];
      for (const rawCp of rawCheckpoints) {
        if (!isPlainObject(rawCp)) {
          return fail('SNAPSHOT_INVALID_SCHEMA', `Checkpoint for '${mission.id}' must be an object`);
        }
        if (rawCp.mission_id !== mission.id) {
          return fail(
            'CHECKPOINT_MISMATCH',
            `Checkpoint mission_id '${String(rawCp.mission_id)}' does not match '${mission.id}'`
          );
        }
        if (typeof rawCp.state !== 'string' || !isMissionState(rawCp.state)) {
          return fail('INVALID_STATE', `Checkpoint has invalid state '${String(rawCp.state)}'`);
        }
        if (typeof rawCp.note !== 'string') {
          return fail('EMPTY_NOTE', `Checkpoint note for '${mission.id}' must be a string`);
        }
        const noteCheck = validateCheckpointNote(rawCp.note);
        if (!noteCheck.ok) {
          return fail(noteCheck.code, noteCheck.reason);
        }
        if (!isSafeNonNegativeInt(rawCp.created_at_unix)) {
          return fail('SNAPSHOT_INVALID_SCHEMA', 'Checkpoint created_at_unix must be a safe integer');
        }
        const cpMissionCheck = validateMissionShape(rawCp.mission);
        if (!cpMissionCheck.ok) return cpMissionCheck;
        if (cpMissionCheck.value.id !== mission.id) {
          return fail(
            'CHECKPOINT_MISMATCH',
            `Checkpoint embedded mission ID '${cpMissionCheck.value.id}' does not match '${mission.id}'`
          );
        }
        if (!Array.isArray(rawCp.tasks) || !rawCp.tasks.every(validateTaskShape)) {
          return fail('SNAPSHOT_INVALID_SCHEMA', `Checkpoint tasks invalid for '${mission.id}'`);
        }
        const cpDagCheck = validateMissionDag(rawCp.tasks);
        if (!cpDagCheck.ok) {
          return fail(cpDagCheck.code, cpDagCheck.reason, cpDagCheck.details);
        }
        validatedCheckpoints.push({
          mission_id: mission.id,
          state: rawCp.state,
          note: noteCheck.note,
          created_at_unix: rawCp.created_at_unix,
          mission: cpMissionCheck.value,
          tasks: cpDagCheck.orderedTasks.map(cloneTask)
        });
      }

      // Events validation
      const rawEvents = parsed.eventsByMission[mission.id];
      if (!Array.isArray(rawEvents)) {
        return fail(
          'SNAPSHOT_INVALID_SCHEMA',
          `Invalid events array for mission '${mission.id}'`
        );
      }
      const validatedEvents: MissionEventRecord[] = [];
      for (const rawEv of rawEvents) {
        const evCheck = validateEventShape(rawEv, mission.id);
        if (!evCheck.ok) return evCheck;
        validatedEvents.push(evCheck.value);
      }

      const trimmedEvents = this.trimEvents(validatedEvents);

      nextMissions.set(mission.id, mission);
      nextTasks.set(mission.id, dagCheck.orderedTasks.map(cloneTask));
      nextCheckpoints.set(mission.id, validatedCheckpoints);
      nextEvents.set(mission.id, trimmedEvents);

      totalTasks += dagCheck.orderedTasks.length;
      totalCheckpoints += validatedCheckpoints.length;
      totalEvents += trimmedEvents.length;
    }

    const activeMissionId = parsed.activeMissionId;
    if (activeMissionId !== null) {
      if (typeof activeMissionId !== 'string' || !nextMissions.has(activeMissionId)) {
        return fail(
          'MISSION_NOT_FOUND',
          `Snapshot activeMissionId '${String(activeMissionId)}' does not exist in snapshot`
        );
      }
    }

    // Atomic state replacement (only reached after all validation succeeds).
    this.missions = nextMissions;
    this.tasksByMission = nextTasks;
    this.checkpointsByMission = nextCheckpoints;
    this.eventsByMission = nextEvents;
    this.activeMissionId = activeMissionId;
    this.missionSequence = parsed.missionSequence;

    return {
      ok: true,
      value: {
        missionCount: nextMissions.size,
        taskCount: totalTasks,
        checkpointCount: totalCheckpoints,
        eventCount: totalEvents,
        activeMissionId
      }
    };
  }
}
