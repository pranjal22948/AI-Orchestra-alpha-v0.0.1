// SPDX-License-Identifier: Apache-2.0
// Deterministic, fail-closed Desktop Bounded Mission Runner & Verification Pipeline.
// Drives MissionEngine through:
//   plan -> DAG dispatch -> Shield approval gate -> task execution -> verification
//   -> bounded defect-fix retry -> completion/failure
// with hard step/retry/budget caps and snapshot restart/resume support.

import {
  isTerminalMissionState,
  type MissionEventRecord,
  type MissionRecord,
  type MissionState,
  type MissionTaskRecord
} from '../types/mission';
import type { MissionBudgetDelta } from './mission-dag';
import {
  MissionEngine,
  type MissionEngineErrorCode
} from './mission-engine';

export const DEFAULT_MAX_STEPS = 64;
export const DEFAULT_MAX_DEFECT_RETRIES = 2;

export type RunnerTaskRecord = MissionTaskRecord & {
  requires_approval?: boolean;
};

export type MissionRunnerErrorCode =
  | MissionEngineErrorCode
  | 'STEP_CAP_EXCEEDED'
  | 'DEFECT_RETRY_EXHAUSTED'
  | 'NO_RUNNABLE_TASKS'
  | 'VERIFICATION_FAILED'
  | 'EXECUTOR_ERROR';

export type MissionRunnerStatus =
  | 'completed'
  | 'waiting_approval'
  | 'failed'
  | 'blocked'
  | 'cancelled'
  | 'paused';

export type TaskExecutionOutcome =
  | {
      status: 'ok';
      outputPreview?: string;
      verified?: boolean;
      budgetDelta?: MissionBudgetDelta;
    }
  | {
      status: 'needs_approval';
      reason: string;
      budgetDelta?: MissionBudgetDelta;
    }
  | {
      status: 'fail';
      reason: string;
      outputPreview?: string;
      retryable?: boolean;
      budgetDelta?: MissionBudgetDelta;
    };

export type VerificationOutcome =
  | {
      passed: true;
      summary?: string;
      budgetDelta?: MissionBudgetDelta;
    }
  | {
      passed: false;
      reason: string;
      retryable?: boolean;
      defectTaskIds?: readonly string[];
      budgetDelta?: MissionBudgetDelta;
    };

export interface TaskExecutorContext {
  mission: MissionRecord;
  task: RunnerTaskRecord;
  step: number;
  attempt: number;
}

export interface MissionVerifierContext {
  mission: MissionRecord;
  tasks: MissionTaskRecord[];
  step: number;
  attempt: number;
}

export type TaskExecutor = (
  ctx: TaskExecutorContext
) => Promise<TaskExecutionOutcome> | TaskExecutionOutcome;

export type MissionVerifier = (
  ctx: MissionVerifierContext
) => Promise<VerificationOutcome> | VerificationOutcome;

export type MissionRunnerStepKind =
  | 'plan'
  | 'dispatch'
  | 'execute'
  | 'approval_pause'
  | 'approval_resume'
  | 'verify'
  | 'defect_retry'
  | 'checkpoint'
  | 'complete'
  | 'fail'
  | 'block';

export interface MissionRunnerStepEvent {
  kind: MissionRunnerStepKind;
  missionId: string;
  state: MissionState;
  step: number;
  taskId?: string;
  message: string;
}

export interface MissionRunnerOptions {
  /** Optional plan tasks to validate and load into the mission before execution. */
  plan?: readonly RunnerTaskRecord[];
  /** Hard cap on total execution + verification steps before failing closed. */
  maxSteps?: number;
  /** Hard cap on defect-fix retries (task retries + verification retries) before failing closed. */
  maxDefectRetries?: number;
  /** Optional max parallel tasks per DAG dispatch batch. */
  maxParallel?: number;
  /** Create deterministic MissionEngine checkpoints at key phase transitions (default true). */
  autoCheckpoint?: boolean;
  /** Explicit Shield approval flag. Defaults to false (fail-closed). */
  approvalGranted?: boolean;
  /** Required non-empty approver ID when approvalGranted is true. */
  approverId?: string | null;
  /** Specific task IDs that have explicit Shield approval for this run. */
  approvedTaskIds?: readonly string[];
  /** Additional task IDs that require Shield approval before execution. */
  requiresApprovalTaskIds?: readonly string[];
  /** Optional predicate to classify tasks requiring Shield approval. */
  taskRequiresApproval?: (task: RunnerTaskRecord) => boolean;
  /** Task step executor. */
  executor: TaskExecutor;
  /** Optional mission-level verifier executed after all DAG tasks complete. */
  verifier?: MissionVerifier;
  /** Optional callback for step-level observability. */
  onStep?: (event: MissionRunnerStepEvent) => void;
}

export interface MissionRunnerResult {
  status: MissionRunnerStatus;
  missionId: string;
  mission: MissionRecord;
  tasks: MissionTaskRecord[];
  stepsExecuted: number;
  defectRetriesUsed: number;
  pendingApprovalTaskIds: string[];
  verificationSummary: string | null;
  errorCode: MissionRunnerErrorCode | null;
  errorReason: string | null;
  checkpointsCreated: number;
  events: MissionEventRecord[];
  snapshot: string;
}

function clampNonNegativeInt(value: number | undefined, fallback: number): number {
  if (value === undefined || !Number.isFinite(value)) return fallback;
  const floored = Math.floor(value);
  return floored < 0 ? 0 : floored;
}

function clampPositiveInt(value: number | undefined, fallback: number): number {
  const clamped = clampNonNegativeInt(value, fallback);
  return clamped < 1 ? 1 : clamped;
}

function cloneRunnerTask(task: RunnerTaskRecord, overrides: Partial<RunnerTaskRecord> = {}): RunnerTaskRecord {
  return {
    ...task,
    depends_on: [...task.depends_on],
    ...overrides
  };
}

function isBudgetErrorCode(code: string): boolean {
  return (
    code === 'REQUEST_BUDGET_EXCEEDED' ||
    code === 'TOKEN_BUDGET_EXCEEDED' ||
    code === 'BUDGET_INVALID' ||
    code === 'INVALID_BUDGET_DELTA'
  );
}

function taskNeedsApproval(
  task: RunnerTaskRecord,
  requiredSet: ReadonlySet<string>,
  predicate?: (task: RunnerTaskRecord) => boolean
): boolean {
  if (task.requires_approval === true) return true;
  if (requiredSet.has(task.id)) return true;
  if (predicate && predicate(task)) return true;
  return false;
}

function isTaskApproved(
  taskId: string,
  approvalGranted: boolean,
  approverId: string,
  approvedSet: ReadonlySet<string>
): boolean {
  if (approvedSet.has(taskId) && approverId.length > 0) return true;
  return approvalGranted && approverId.length > 0;
}

function transitionFailClosed(
  engine: MissionEngine,
  missionId: string,
  preferred: 'failed' | 'blocked',
  reason: string
): MissionState {
  const current = engine.getMission(missionId);
  if (!current || isTerminalMissionState(current.state)) {
    return current?.state ?? preferred;
  }

  const primary = engine.advanceMission(missionId, preferred, { reason });
  if (primary.ok) {
    return primary.value.mission.state;
  }

  const fallback: 'failed' | 'blocked' = preferred === 'failed' ? 'blocked' : 'failed';
  const secondary = engine.advanceMission(missionId, fallback, { reason });
  if (secondary.ok) {
    return secondary.value.mission.state;
  }

  return engine.getMission(missionId)?.state ?? preferred;
}

function mapStateToStatus(state: MissionState): MissionRunnerStatus {
  switch (state) {
    case 'completed':
      return 'completed';
    case 'waiting_approval':
      return 'waiting_approval';
    case 'cancelled':
      return 'cancelled';
    case 'paused':
      return 'paused';
    case 'blocked':
      return 'blocked';
    default:
      return 'failed';
  }
}

export interface SnapshotResumeOptions extends MissionRunnerOptions {
  /** Snapshot JSON previously exported by MissionEngine.exportSnapshot(). */
  snapshot: string;
  /** Optional MissionEngine instance to import into; defaults to a fresh instance. */
  engine?: MissionEngine;
}

/**
 * Deterministic, bounded Mission Runner built directly on MissionEngine.
 */
export class MissionRunner {
  private readonly engine: MissionEngine;

  constructor(engine: MissionEngine) {
    this.engine = engine;
  }

  getEngine(): MissionEngine {
    return this.engine;
  }

  async run(missionId: string, options: MissionRunnerOptions): Promise<MissionRunnerResult> {
    return runMission(this.engine, missionId, options);
  }

  static async resumeFromSnapshot(
    missionId: string,
    options: SnapshotResumeOptions
  ): Promise<
    | { ok: true; result: MissionRunnerResult; engine: MissionEngine }
    | { ok: false; code: MissionEngineErrorCode; reason: string }
  > {
    const engine = options.engine ?? new MissionEngine();
    const imported = engine.importSnapshot(options.snapshot);
    if (!imported.ok) {
      return { ok: false, code: imported.code, reason: imported.reason };
    }
    const runner = new MissionRunner(engine);
    const result = await runner.run(missionId, options);
    return { ok: true, result, engine };
  }
}

/**
 * Drive a mission on `engine` through a bounded plan -> DAG dispatch -> approval gate
 * -> execute -> verify -> defect-fix retry -> complete/fail lifecycle.
 */
export async function runMission(
  engine: MissionEngine,
  missionId: string,
  options: MissionRunnerOptions
): Promise<MissionRunnerResult> {
  const maxSteps = clampPositiveInt(options.maxSteps, DEFAULT_MAX_STEPS);
  const maxDefectRetries = clampNonNegativeInt(options.maxDefectRetries, DEFAULT_MAX_DEFECT_RETRIES);
  const autoCheckpoint = options.autoCheckpoint ?? true;
  const approvalGranted = options.approvalGranted === true;
  const approverId = (options.approverId ?? '').trim();
  const approvedSet = new Set(options.approvedTaskIds ?? []);
  const requiredApprovalSet = new Set(options.requiresApprovalTaskIds ?? []);

  let stepsExecuted = 0;
  let defectRetriesUsed = 0;
  let checkpointsCreated = 0;
  let verificationSummary: string | null = null;
  const taskAttempts = new Map<string, number>();

  const emitStep = (
    kind: MissionRunnerStepKind,
    message: string,
    taskId?: string
  ): void => {
    if (!options.onStep) return;
    const m = engine.getMission(missionId);
    options.onStep({
      kind,
      missionId,
      state: m?.state ?? 'blocked',
      step: stepsExecuted,
      taskId,
      message
    });
  };

  const maybeCheckpoint = (note: string): void => {
    if (!autoCheckpoint) return;
    const cp = engine.createCheckpoint(missionId, note);
    if (cp.ok) {
      checkpointsCreated += 1;
      emitStep('checkpoint', note);
    }
  };

  const buildResult = (
    status: MissionRunnerStatus,
    errorCode: MissionRunnerErrorCode | null = null,
    errorReason: string | null = null,
    pendingApprovalTaskIds: string[] = []
  ): MissionRunnerResult => {
    const mission = engine.getMission(missionId);
    if (!mission) {
      throw new Error(`Mission '${missionId}' disappeared unexpectedly during run`);
    }
    return {
      status,
      missionId,
      mission,
      tasks: engine.getTasks(missionId),
      stepsExecuted,
      defectRetriesUsed,
      pendingApprovalTaskIds,
      verificationSummary,
      errorCode,
      errorReason,
      checkpointsCreated,
      events: engine.getEvents(missionId),
      snapshot: engine.exportSnapshot()
    };
  };

  const initialMission = engine.getMission(missionId);
  if (!initialMission) {
    throw new Error(`Mission '${missionId}' not found`);
  }

  // Handle terminal / paused states immediately without running tasks.
  if (initialMission.state === 'completed') {
    return buildResult('completed');
  }
  if (initialMission.state === 'cancelled') {
    return buildResult('cancelled');
  }
  if (initialMission.state === 'paused') {
    return buildResult('paused');
  }

  // Handle resuming from waiting_approval: fail closed unless explicitly approved.
  if (initialMission.state === 'waiting_approval') {
    if (!approvalGranted || approverId.length === 0) {
      return buildResult(
        'waiting_approval',
        'APPROVAL_REQUIRED',
        'Mission is waiting for explicit Shield approval before resuming',
        engine
          .getTasks(missionId)
          .filter((t) => t.state === 'pending' || t.state === 'ready')
          .map((t) => t.id)
      );
    }
    const resumed = engine.approveTransition(
      missionId,
      'running',
      approverId,
      `Shield approval granted by ${approverId}`
    );
    if (!resumed.ok) {
      const nextState = transitionFailClosed(engine, missionId, 'blocked', resumed.reason);
      return buildResult(mapStateToStatus(nextState), resumed.code, resumed.reason);
    }
    emitStep('approval_resume', `Shield approval granted by ${approverId}`);
  }

  // Phase 1: Plan & DAG validation -> ready
  if (options.plan !== undefined) {
    const mNow = engine.getMission(missionId)!;
    if (mNow.state === 'draft') {
      const toPlan = engine.advanceMission(missionId, 'planning', {
        reason: 'mission-runner entering planning phase'
      });
      if (!toPlan.ok) {
        const nextState = transitionFailClosed(engine, missionId, 'blocked', toPlan.reason);
        return buildResult(mapStateToStatus(nextState), toPlan.code, toPlan.reason);
      }
    }
    const planRes = engine.setMissionPlan(missionId, options.plan, {
      transitionToReady: engine.getMission(missionId)!.state !== 'running' &&
        engine.getMission(missionId)!.state !== 'verifying',
      reason: `mission-runner validated plan (${options.plan.length} tasks)`
    });
    if (!planRes.ok) {
      const nextState = transitionFailClosed(engine, missionId, 'blocked', planRes.reason);
      emitStep('block', planRes.reason);
      return buildResult(mapStateToStatus(nextState), planRes.code, planRes.reason);
    }
    emitStep('plan', `Validated plan with ${planRes.value.plan.orderedIds.length} tasks`);
    maybeCheckpoint('plan-validated');
  } else {
    const mNow = engine.getMission(missionId)!;
    if (mNow.state === 'draft') {
      const toPlan = engine.advanceMission(missionId, 'planning', {
        reason: 'mission-runner entering planning phase'
      });
      if (!toPlan.ok) {
        const nextState = transitionFailClosed(engine, missionId, 'blocked', toPlan.reason);
        return buildResult(mapStateToStatus(nextState), toPlan.code, toPlan.reason);
      }
      const toReady = engine.advanceMission(missionId, 'ready', {
        reason: 'mission-runner plan ready'
      });
      if (!toReady.ok) {
        const nextState = transitionFailClosed(engine, missionId, 'blocked', toReady.reason);
        return buildResult(mapStateToStatus(nextState), toReady.code, toReady.reason);
      }
    } else if (mNow.state === 'planning') {
      const toReady = engine.advanceMission(missionId, 'ready', {
        reason: 'mission-runner plan ready'
      });
      if (!toReady.ok) {
        const nextState = transitionFailClosed(engine, missionId, 'blocked', toReady.reason);
        return buildResult(mapStateToStatus(nextState), toReady.code, toReady.reason);
      }
    }
  }

  // Phase 2: Bounded execution & verification loop
  while (stepsExecuted < maxSteps) {
    const current = engine.getMission(missionId)!;

    if (current.state === 'completed') {
      return buildResult('completed');
    }
    if (current.state === 'cancelled') {
      return buildResult('cancelled');
    }
    if (current.state === 'paused') {
      return buildResult('paused');
    }
    if (current.state === 'blocked' || current.state === 'failed') {
      return buildResult(mapStateToStatus(current.state));
    }

    // If mission is already in 'verifying' (e.g., resumed from snapshot mid-verification),
    // go straight to verification.
    if (current.state !== 'verifying') {
      const selectable = engine.getRunnableTasks(missionId, {
        maxParallel: options.maxParallel
      });
      if (!selectable.ok) {
        const target = isBudgetErrorCode(selectable.code) ? 'blocked' : 'failed';
        const nextState = transitionFailClosed(engine, missionId, target, selectable.reason);
        emitStep(target === 'blocked' ? 'block' : 'fail', selectable.reason);
        return buildResult(mapStateToStatus(nextState), selectable.code, selectable.reason);
      }

      const { runnable, blockedTaskIds } = selectable.value;

      if (runnable.length === 0) {
        const allTasks = engine.getTasks(missionId);
        const allVerified =
          allTasks.length > 0 &&
          allTasks.every((t) => t.state === 'completed' && t.verified === true);

        if (allVerified || (allTasks.length === 0 && blockedTaskIds.length === 0)) {
          // Ensure we enter verifying through valid FSM transitions.
          if (current.state === 'ready') {
            const toRun = engine.advanceMission(missionId, 'running', {
              reason: 'advancing to running before verification'
            });
            if (!toRun.ok) {
              const target = isBudgetErrorCode(toRun.code) ? 'blocked' : 'failed';
              const nextState = transitionFailClosed(engine, missionId, target, toRun.reason);
              return buildResult(mapStateToStatus(nextState), toRun.code, toRun.reason);
            }
          }
          const toVerify = engine.advanceMission(missionId, 'verifying', {
            reason: 'all DAG tasks completed and verified; starting verification'
          });
          if (!toVerify.ok) {
            const nextState = transitionFailClosed(engine, missionId, 'failed', toVerify.reason);
            return buildResult(mapStateToStatus(nextState), toVerify.code, toVerify.reason);
          }
          maybeCheckpoint('before-verification');
        } else {
          const reason =
            blockedTaskIds.length > 0
              ? `No runnable tasks; blocked by dependencies: ${blockedTaskIds.join(', ')}`
              : 'No runnable tasks remaining, but mission has incomplete or unverified tasks';
          const nextState = transitionFailClosed(engine, missionId, 'blocked', reason);
          emitStep('block', reason);
          return buildResult(mapStateToStatus(nextState), 'NO_RUNNABLE_TASKS', reason);
        }
      } else {
        // Shield approval gate check BEFORE dispatch or execution.
        const gatedTaskIds = runnable
          .filter(
            (task) =>
              taskNeedsApproval(
                task as RunnerTaskRecord,
                requiredApprovalSet,
                options.taskRequiresApproval
              ) &&
              !isTaskApproved(task.id, approvalGranted, approverId, approvedSet)
          )
          .map((t) => t.id);

        if (gatedTaskIds.length > 0) {
          const reason = `Shield approval required for task(s): ${gatedTaskIds.join(', ')}`;
          maybeCheckpoint(`awaiting-approval:${gatedTaskIds.join(',')}`);
          const paused = engine.requestApproval(missionId, reason);
          if (!paused.ok) {
            const nextState = transitionFailClosed(engine, missionId, 'blocked', paused.reason);
            return buildResult(mapStateToStatus(nextState), paused.code, paused.reason);
          }
          emitStep('approval_pause', reason, gatedTaskIds[0]);
          return buildResult('waiting_approval', 'APPROVAL_REQUIRED', reason, gatedTaskIds);
        }

        // Dispatch the runnable frontier.
        const dispatchedRes = engine.dispatchNextTasks(missionId, {
          maxParallel: options.maxParallel
        });
        if (!dispatchedRes.ok) {
          const target = isBudgetErrorCode(dispatchedRes.code) ? 'blocked' : 'failed';
          const nextState = transitionFailClosed(engine, missionId, target, dispatchedRes.reason);
          emitStep(target === 'blocked' ? 'block' : 'fail', dispatchedRes.reason);
          return buildResult(mapStateToStatus(nextState), dispatchedRes.code, dispatchedRes.reason);
        }

        const dispatched = dispatchedRes.value.dispatched;
        emitStep('dispatch', `Dispatched ${dispatched.map((t) => t.id).join(', ')}`);

        // Execute dispatched tasks in deterministic order.
        for (const task of dispatched) {
          if (stepsExecuted >= maxSteps) {
            const reason = `Step cap exceeded (${stepsExecuted}/${maxSteps}) before executing '${task.id}'`;
            const nextState = transitionFailClosed(engine, missionId, 'failed', reason);
            emitStep('fail', reason, task.id);
            return buildResult(mapStateToStatus(nextState), 'STEP_CAP_EXCEEDED', reason);
          }

          stepsExecuted += 1;
          const attempt = (taskAttempts.get(task.id) ?? 0) + 1;
          taskAttempts.set(task.id, attempt);

          let outcome: TaskExecutionOutcome;
          try {
            outcome = await options.executor({
              mission: engine.getMission(missionId)!,
              task: task as RunnerTaskRecord,
              step: stepsExecuted,
              attempt
            });
          } catch (err) {
            const msg = err instanceof Error ? err.message : String(err);
            outcome = {
              status: 'fail',
              reason: `Executor threw error: ${msg}`,
              retryable: false
            };
          }

          emitStep('execute', `Executed '${task.id}' -> ${outcome.status}`, task.id);

          if (outcome.status === 'needs_approval') {
            if (outcome.budgetDelta) {
              const consumed = engine.consumeBudget(missionId, outcome.budgetDelta);
              if (!consumed.ok) {
                const nextState = transitionFailClosed(
                  engine,
                  missionId,
                  'blocked',
                  consumed.reason
                );
                emitStep('block', consumed.reason, task.id);
                return buildResult(mapStateToStatus(nextState), consumed.code, consumed.reason);
              }
            }

            // Reset the paused task and any unexecuted running siblings in this batch back to pending
            // so the mission can resume cleanly after approval.
            const resetTasks = engine.getTasks(missionId).map((t) =>
              t.id === task.id || t.state === 'running'
                ? cloneRunnerTask(t as RunnerTaskRecord, { state: 'pending', verified: false })
                : cloneRunnerTask(t as RunnerTaskRecord)
            );
            const resetRes = engine.setMissionPlan(missionId, resetTasks, {
              transitionToReady: false,
              reason: `task '${task.id}' paused pending Shield approval`
            });
            if (!resetRes.ok) {
              const target = isBudgetErrorCode(resetRes.code) ? 'blocked' : 'failed';
              const nextState = transitionFailClosed(engine, missionId, target, resetRes.reason);
              emitStep(target === 'blocked' ? 'block' : 'fail', resetRes.reason, task.id);
              return buildResult(mapStateToStatus(nextState), resetRes.code, resetRes.reason);
            }

            maybeCheckpoint(`awaiting-approval:${task.id}`);
            const paused = engine.requestApproval(missionId, outcome.reason);
            if (!paused.ok) {
              const nextState = transitionFailClosed(engine, missionId, 'blocked', paused.reason);
              return buildResult(mapStateToStatus(nextState), paused.code, paused.reason);
            }
            emitStep('approval_pause', outcome.reason, task.id);
            return buildResult('waiting_approval', 'APPROVAL_REQUIRED', outcome.reason, [task.id]);
          }

          if (outcome.status === 'ok') {
            const completed = engine.completeTask(missionId, task.id, {
              verified: outcome.verified ?? true,
              outputPreview: outcome.outputPreview,
              budgetDelta: outcome.budgetDelta
            });
            if (!completed.ok) {
              const target = isBudgetErrorCode(completed.code) ? 'blocked' : 'failed';
              const nextState = transitionFailClosed(engine, missionId, target, completed.reason);
              emitStep(target === 'blocked' ? 'block' : 'fail', completed.reason, task.id);
              return buildResult(mapStateToStatus(nextState), completed.code, completed.reason);
            }
            continue;
          }

          // outcome.status === 'fail'
          const failedRes = engine.failTask(missionId, task.id, {
            outputPreview: outcome.outputPreview ?? outcome.reason,
            budgetDelta: outcome.budgetDelta,
            failMission: false,
            reason: outcome.reason
          });
          if (!failedRes.ok) {
            const target = isBudgetErrorCode(failedRes.code) ? 'blocked' : 'failed';
            const nextState = transitionFailClosed(engine, missionId, target, failedRes.reason);
            emitStep(target === 'blocked' ? 'block' : 'fail', failedRes.reason, task.id);
            return buildResult(mapStateToStatus(nextState), failedRes.code, failedRes.reason);
          }

          const retryable = outcome.retryable ?? true;
          if (retryable && defectRetriesUsed < maxDefectRetries) {
            defectRetriesUsed += 1;
            const retryTasks = engine.getTasks(missionId).map((t) =>
              t.id === task.id
                ? cloneRunnerTask(t as RunnerTaskRecord, {
                    state: 'pending',
                    verified: false,
                    output_preview: `retry ${defectRetriesUsed}/${maxDefectRetries}: ${outcome.reason}`
                  })
                : cloneRunnerTask(t as RunnerTaskRecord)
            );
            const retryPlanRes = engine.setMissionPlan(missionId, retryTasks, {
              transitionToReady: false,
              reason: `defect-fix retry ${defectRetriesUsed}/${maxDefectRetries} for task '${task.id}'`
            });
            if (!retryPlanRes.ok) {
              const target = isBudgetErrorCode(retryPlanRes.code) ? 'blocked' : 'failed';
              const nextState = transitionFailClosed(
                engine,
                missionId,
                target,
                retryPlanRes.reason
              );
              emitStep(target === 'blocked' ? 'block' : 'fail', retryPlanRes.reason, task.id);
              return buildResult(
                mapStateToStatus(nextState),
                retryPlanRes.code,
                retryPlanRes.reason
              );
            }
            emitStep(
              'defect_retry',
              `Retrying task '${task.id}' (${defectRetriesUsed}/${maxDefectRetries})`,
              task.id
            );
            maybeCheckpoint(`defect-retry-${defectRetriesUsed}:${task.id}`);
          } else {
            const code: MissionRunnerErrorCode = retryable
              ? 'DEFECT_RETRY_EXHAUSTED'
              : 'EXECUTOR_ERROR';
            const reason = retryable
              ? `Defect-fix retries exhausted (${defectRetriesUsed}/${maxDefectRetries}) on task '${task.id}': ${outcome.reason}`
              : outcome.reason;
            const nextState = transitionFailClosed(engine, missionId, 'failed', reason);
            emitStep('fail', reason, task.id);
            return buildResult(mapStateToStatus(nextState), code, reason);
          }
        }

        // Continue loop to pick up newly unlocked DAG tasks or enter verification.
        continue;
      }
    }

    // Verification phase (mission state is now 'verifying').
    if (stepsExecuted >= maxSteps) {
      const reason = `Step cap exceeded (${stepsExecuted}/${maxSteps}) before verification`;
      const nextState = transitionFailClosed(engine, missionId, 'failed', reason);
      emitStep('fail', reason);
      return buildResult(mapStateToStatus(nextState), 'STEP_CAP_EXCEEDED', reason);
    }

    stepsExecuted += 1;

    if (!options.verifier) {
      const tasks = engine.getTasks(missionId);
      const allVerified = tasks.every((t) => t.state === 'completed' && t.verified === true);
      if (allVerified) {
        const done = engine.advanceMission(missionId, 'completed', {
          reason: 'all tasks completed and verified'
        });
        if (!done.ok) {
          const nextState = transitionFailClosed(engine, missionId, 'failed', done.reason);
          return buildResult(mapStateToStatus(nextState), done.code, done.reason);
        }
        verificationSummary = 'all tasks completed and verified';
        emitStep('complete', verificationSummary);
        return buildResult('completed');
      }
      const reason = 'Verification failed: unverified tasks remain';
      const nextState = transitionFailClosed(engine, missionId, 'failed', reason);
      emitStep('fail', reason);
      return buildResult(mapStateToStatus(nextState), 'VERIFICATION_FAILED', reason);
    }

    let vOutcome: VerificationOutcome;
    try {
      vOutcome = await options.verifier({
        mission: engine.getMission(missionId)!,
        tasks: engine.getTasks(missionId),
        step: stepsExecuted,
        attempt: defectRetriesUsed + 1
      });
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      vOutcome = { passed: false, reason: `Verifier threw error: ${msg}`, retryable: false };
    }

    if (vOutcome.budgetDelta) {
      const consumed = engine.consumeBudget(missionId, vOutcome.budgetDelta);
      if (!consumed.ok) {
        const nextState = transitionFailClosed(engine, missionId, 'blocked', consumed.reason);
        emitStep('block', consumed.reason);
        return buildResult(mapStateToStatus(nextState), consumed.code, consumed.reason);
      }
    }

    if (vOutcome.passed) {
      verificationSummary = vOutcome.summary ?? 'verification passed';
      const done = engine.advanceMission(missionId, 'completed', {
        reason: verificationSummary
      });
      if (!done.ok) {
        const nextState = transitionFailClosed(engine, missionId, 'failed', done.reason);
        return buildResult(mapStateToStatus(nextState), done.code, done.reason);
      }
      emitStep('complete', verificationSummary);
      return buildResult('completed');
    }

    const retryable = vOutcome.retryable ?? true;
    emitStep('verify', `Verification failed: ${vOutcome.reason}`);

    if (retryable && defectRetriesUsed < maxDefectRetries) {
      defectRetriesUsed += 1;
      const tasks = engine.getTasks(missionId);
      const defectIds =
        vOutcome.defectTaskIds && vOutcome.defectTaskIds.length > 0
          ? new Set(vOutcome.defectTaskIds)
          : tasks.length > 0
            ? new Set([tasks[tasks.length - 1]!.id])
            : new Set<string>();

      const reopenedTasks = tasks.map((t) =>
        defectIds.has(t.id)
          ? cloneRunnerTask(t as RunnerTaskRecord, { state: 'pending', verified: false })
          : cloneRunnerTask(t as RunnerTaskRecord)
      );

      const reopenedRes = engine.setMissionPlan(missionId, reopenedTasks, {
        transitionToReady: false,
        reason: `reopened task(s) [${[...defectIds].join(', ')}] for defect-fix retry ${defectRetriesUsed}/${maxDefectRetries}`
      });
      if (!reopenedRes.ok) {
        const target = isBudgetErrorCode(reopenedRes.code) ? 'blocked' : 'failed';
        const nextState = transitionFailClosed(engine, missionId, target, reopenedRes.reason);
        emitStep(target === 'blocked' ? 'block' : 'fail', reopenedRes.reason);
        return buildResult(mapStateToStatus(nextState), reopenedRes.code, reopenedRes.reason);
      }

      const backToRun = engine.advanceMission(missionId, 'running', {
        reason: `defect-fix retry ${defectRetriesUsed}/${maxDefectRetries}: ${vOutcome.reason}`
      });
      if (!backToRun.ok) {
        const nextState = transitionFailClosed(engine, missionId, 'failed', backToRun.reason);
        return buildResult(mapStateToStatus(nextState), backToRun.code, backToRun.reason);
      }
      emitStep(
        'defect_retry',
        `Verification defect retry ${defectRetriesUsed}/${maxDefectRetries}: ${vOutcome.reason}`
      );
      maybeCheckpoint(`verify-retry-${defectRetriesUsed}`);
      continue;
    }

    const code: MissionRunnerErrorCode = retryable
      ? 'DEFECT_RETRY_EXHAUSTED'
      : 'VERIFICATION_FAILED';
    const reason = retryable
      ? `Verification failed after ${defectRetriesUsed}/${maxDefectRetries} retries: ${vOutcome.reason}`
      : vOutcome.reason;
    const nextState = transitionFailClosed(engine, missionId, 'failed', reason);
    emitStep('fail', reason);
    return buildResult(mapStateToStatus(nextState), code, reason);
  }

  // Reached maxSteps cap outside an inner check.
  const reason = `Step cap exceeded (${stepsExecuted}/${maxSteps})`;
  const nextState = transitionFailClosed(engine, missionId, 'failed', reason);
  emitStep('fail', reason);
  return buildResult(mapStateToStatus(nextState), 'STEP_CAP_EXCEEDED', reason);
}
