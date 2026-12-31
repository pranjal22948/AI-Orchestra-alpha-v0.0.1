// SPDX-License-Identifier: Apache-2.0
// Standalone Mission Control runtime controller backed by MissionEngine & MissionRunner.
// Pure TypeScript with zero Svelte rune imports so it can be unit-tested directly in Node Vitest.

import type {
  MissionEventRecord,
  MissionRecord,
  MissionState,
  MissionTaskRecord,
  MissionTransitionContext
} from '../types/mission';
import type { MissionCheckpointSnapshot, MissionDagPlan } from './mission-dag';
import {
  MAX_SNAPSHOT_BYTES,
  MissionEngine,
  type CreateMissionInput,
  type MissionEngineError,
  type MissionEngineErrorCode,
  type MissionEngineOptions,
  type MissionEngineResult,
  type SetMissionPlanOptions,
  type SlashDispatchResult,
  type SnapshotImportSummary
} from './mission-engine';
import {
  MissionRunner,
  type MissionRunnerErrorCode,
  type MissionRunnerOptions,
  type MissionRunnerResult,
  type RunnerTaskRecord,
  type TaskExecutor
} from './mission-runner';
import {
  SINGULARITY_SLASH_COMMANDS,
  type SlashExecutionContext
} from './slash-commands';

export const MISSION_STORAGE_KEY = 'orchestra.mission.snapshot.v1';

const UTF8_ENCODER = new TextEncoder();

export interface MissionStorageAdapter {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem?(key: string): void;
}

export interface MissionControllerError {
  code: MissionRunnerErrorCode | 'CONCURRENT_RUN' | 'STORAGE_ERROR' | 'APPROVAL_REQUIRED';
  reason: string;
  details?: string[];
}

export type MissionControllerResult<T> =
  | { ok: true; value: T }
  | { ok: false; code: MissionControllerError['code']; reason: string; details?: string[] };

export interface MissionControllerState {
  missions: MissionRecord[];
  activeMissionId: string | null;
  activeMission: MissionRecord | null;
  tasks: MissionTaskRecord[];
  checkpoints: MissionCheckpointSnapshot[];
  events: MissionEventRecord[];
  lastRun: MissionRunnerResult | null;
  lastSlash: SlashDispatchResult | null;
  lastError: MissionControllerError | null;
  running: boolean;
  storageWarning: string | null;
  snapshotBytes: number;
}

export interface MissionControllerOptions {
  storage?: MissionStorageAdapter | null;
  storageKey?: string;
  maxSnapshotBytes?: number;
  engineOptions?: MissionEngineOptions;
  onChange?: (state: MissionControllerState) => void;
}

export interface ControllerRollbackOptions {
  checkpointIndex?: number;
  checkpointNote?: string;
  approvalGranted?: boolean;
  approverId?: string | null;
  reason?: string;
  note?: string;
}

export interface ApproveAndResumeOptions extends Omit<MissionRunnerOptions, 'approvalGranted' | 'approverId'> {
  reason?: string;
}

function measureBytes(value: string): number {
  return UTF8_ENCODER.encode(value).length;
}

export function getSafeLocalStorage(): MissionStorageAdapter | null {
  try {
    if (typeof globalThis === 'undefined' || !('localStorage' in globalThis)) {
      return null;
    }
    const store = globalThis.localStorage;
    if (
      !store ||
      typeof store.getItem !== 'function' ||
      typeof store.setItem !== 'function'
    ) {
      return null;
    }
    return store;
  } catch {
    return null;
  }
}

function toControllerError(err: MissionEngineError): MissionControllerError {
  return {
    code: err.code,
    reason: err.reason,
    ...(err.details ? { details: err.details } : {})
  };
}

/**
 * Deterministic, side-effect-free local dry-run executor for the desktop UI.
 * Never performs shell execution, filesystem writes, or network requests.
 */
export function createSupervisedDryRunExecutor(): TaskExecutor {
  return ({ task, step, attempt }) => {
    return {
      status: 'ok',
      verified: true,
      outputPreview: `[dry-run] ${task.title} (step ${step}, attempt ${attempt})`,
      budgetDelta: { requests: 1, tokens: 120 }
    };
  };
}

export function createMissionController(options: MissionControllerOptions = {}) {
  const storage = options.storage === undefined ? getSafeLocalStorage() : options.storage;
  const storageKey = options.storageKey ?? MISSION_STORAGE_KEY;
  const maxSnapshotBytes = Math.max(
    1024,
    Math.min(options.maxSnapshotBytes ?? MAX_SNAPSHOT_BYTES, MAX_SNAPSHOT_BYTES)
  );

  let engine = new MissionEngine({
    ...options.engineOptions,
    maxSnapshotBytes
  });
  let runner = new MissionRunner(engine);

  let lastRun: MissionRunnerResult | null = null;
  let lastSlash: SlashDispatchResult | null = null;
  let lastError: MissionControllerError | null = null;
  let running = false;
  let storageWarning: string | null = null;
  let snapshotBytes = measureBytes(engine.exportSnapshot());

  const listeners = new Set<(state: MissionControllerState) => void>();
  if (options.onChange) {
    listeners.add(options.onChange);
  }

  function buildState(): MissionControllerState {
    const missions = engine.listMissions();
    const activeMissionId = engine.getActiveMissionId();
    const activeMission = activeMissionId ? engine.getMission(activeMissionId) : null;
    const tasks = activeMissionId ? engine.getTasks(activeMissionId) : [];
    const checkpoints = activeMissionId ? engine.getCheckpoints(activeMissionId) : [];
    const events = activeMissionId ? engine.getEvents(activeMissionId) : [];

    return {
      missions,
      activeMissionId,
      activeMission,
      tasks,
      checkpoints,
      events,
      lastRun,
      lastSlash,
      lastError,
      running,
      storageWarning,
      snapshotBytes
    };
  }

  function emit(): MissionControllerState {
    const state = buildState();
    for (const listener of listeners) {
      listener(state);
    }
    return state;
  }

  function persistSnapshot(): boolean {
    const snapshot = engine.exportSnapshot();
    const bytes = measureBytes(snapshot);
    snapshotBytes = bytes;

    if (bytes > maxSnapshotBytes) {
      storageWarning = `Snapshot (${bytes} bytes) exceeds MAX_SNAPSHOT_BYTES (${maxSnapshotBytes}); persistence skipped`;
      return false;
    }

    if (!storage) {
      return true;
    }

    try {
      storage.setItem(storageKey, snapshot);
      storageWarning = null;
      return true;
    } catch {
      storageWarning = 'Failed to persist mission snapshot to local storage';
      return false;
    }
  }

  function loadInitialSnapshot(): void {
    if (!storage) {
      storageWarning = null;
      return;
    }

    let raw: string | null;
    try {
      raw = storage.getItem(storageKey);
    } catch {
      storageWarning = 'Unable to read mission snapshot from local storage; using fresh engine';
      return;
    }

    if (raw === null || raw.trim().length === 0) {
      return;
    }

    const bytes = measureBytes(raw);
    if (bytes > maxSnapshotBytes) {
      storageWarning = `Stored snapshot (${bytes} bytes) exceeds MAX_SNAPSHOT_BYTES (${maxSnapshotBytes}); ignored`;
      return;
    }

    const imported = engine.importSnapshot(raw);
    if (!imported.ok) {
      storageWarning = `Stored snapshot was invalid (${imported.code}); using fresh engine`;
      engine = new MissionEngine({
        ...options.engineOptions,
        maxSnapshotBytes
      });
      runner = new MissionRunner(engine);
      snapshotBytes = measureBytes(engine.exportSnapshot());
      return;
    }

    snapshotBytes = bytes;
    storageWarning = null;
  }

  loadInitialSnapshot();

  function setError(err: MissionControllerError): void {
    lastError = err;
    emit();
  }

  function wrapEngineResult<T>(
    res: MissionEngineResult<T>,
    opts: { persist?: boolean } = {}
  ): MissionControllerResult<T> {
    if (!res.ok) {
      const err = toControllerError(res);
      setError(err);
      return { ok: false, ...err };
    }
    lastError = null;
    if (opts.persist !== false) {
      persistSnapshot();
    }
    emit();
    return { ok: true, value: res.value };
  }

  return {
    get maxSnapshotBytes() {
      return maxSnapshotBytes;
    },
    get storageKey() {
      return storageKey;
    },
    get slashCommands() {
      return SINGULARITY_SLASH_COMMANDS;
    },
    getEngine(): MissionEngine {
      return engine;
    },
    getState(): MissionControllerState {
      return buildState();
    },
    subscribe(listener: (state: MissionControllerState) => void): () => void {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    createMission(input: CreateMissionInput): MissionControllerResult<MissionRecord> {
      return wrapEngineResult(engine.createMission(input));
    },
    setActiveMission(missionId: string): MissionControllerResult<MissionRecord> {
      return wrapEngineResult(engine.setActiveMission(missionId));
    },
    loadPlan(
      missionId: string,
      tasks: readonly RunnerTaskRecord[],
      planOptions?: SetMissionPlanOptions
    ): MissionControllerResult<{ mission: MissionRecord; plan: MissionDagPlan }> {
      return wrapEngineResult(engine.setMissionPlan(missionId, tasks, planOptions));
    },
    advanceMission(
      missionId: string,
      targetState: MissionState,
      context: MissionTransitionContext = {}
    ): MissionControllerResult<{
      mission: MissionRecord;
      event: MissionEventRecord;
      requiresApproval: boolean;
    }> {
      return wrapEngineResult(engine.advanceMission(missionId, targetState, context));
    },
    requestApproval(
      missionId: string,
      reason: string
    ): MissionControllerResult<{ mission: MissionRecord; event: MissionEventRecord }> {
      return wrapEngineResult(engine.requestApproval(missionId, reason));
    },
    approveAndTransition(
      missionId: string,
      targetState: 'running' | 'ready',
      approverId: string,
      reason?: string
    ): MissionControllerResult<{ mission: MissionRecord; event: MissionEventRecord }> {
      const trimmedApprover = approverId.trim();
      if (!trimmedApprover) {
        const err: MissionControllerError = {
          code: 'APPROVAL_REQUIRED',
          reason: 'A non-empty approverId is required to grant Shield approval'
        };
        setError(err);
        return { ok: false, ...err };
      }
      return wrapEngineResult(
        engine.approveTransition(missionId, targetState, trimmedApprover, reason)
      );
    },
    createCheckpoint(
      missionId: string,
      note: string
    ): MissionControllerResult<{
      checkpoint: MissionCheckpointSnapshot;
      mission: MissionRecord;
      event: MissionEventRecord;
    }> {
      return wrapEngineResult(engine.createCheckpoint(missionId, note));
    },
    rollback(
      missionId: string,
      rollbackOptions: ControllerRollbackOptions = {}
    ): MissionControllerResult<{
      mission: MissionRecord;
      tasks: MissionTaskRecord[];
      event: MissionEventRecord;
      checkpoint: MissionCheckpointSnapshot;
    }> {
      const approverId = (rollbackOptions.approverId ?? '').trim();
      if (rollbackOptions.approvalGranted !== true || approverId.length === 0) {
        const err: MissionControllerError = {
          code: 'APPROVAL_REQUIRED',
          reason:
            'Explicit Shield approval (approvalGranted + non-empty approverId) is required for rollback'
        };
        setError(err);
        return { ok: false, ...err };
      }
      return wrapEngineResult(
        engine.rollback(missionId, {
          ...rollbackOptions,
          approvalGranted: true,
          approverId
        })
      );
    },
    async runMission(
      missionId: string,
      runnerOptions: MissionRunnerOptions
    ): Promise<MissionControllerResult<MissionRunnerResult>> {
      if (running) {
        const err: MissionControllerError = {
          code: 'CONCURRENT_RUN',
          reason: 'A mission run is already in progress'
        };
        setError(err);
        return { ok: false, ...err };
      }

      const approverId = (runnerOptions.approverId ?? '').trim();
      if (runnerOptions.approvalGranted === true && approverId.length === 0) {
        const err: MissionControllerError = {
          code: 'APPROVAL_REQUIRED',
          reason: 'A non-empty approverId is required when approvalGranted is true'
        };
        setError(err);
        return { ok: false, ...err };
      }

      const found = engine.getMission(missionId);
      if (!found) {
        const err: MissionControllerError = {
          code: 'MISSION_NOT_FOUND',
          reason: `Mission '${missionId}' not found`
        };
        setError(err);
        return { ok: false, ...err };
      }

      running = true;
      lastError = null;
      emit();

      try {
        const result = await runner.run(missionId, {
          ...runnerOptions,
          approverId: approverId || null
        });
        lastRun = result;
        if (result.errorCode && result.status !== 'completed') {
          lastError = {
            code: result.errorCode,
            reason: result.errorReason ?? `Mission ended with status '${result.status}'`
          };
        } else {
          lastError = null;
        }
        persistSnapshot();
        return { ok: true, value: result };
      } catch (caught) {
        const reason = caught instanceof Error ? caught.message : String(caught);
        const err: MissionControllerError = {
          code: 'EXECUTOR_ERROR',
          reason
        };
        lastError = err;
        persistSnapshot();
        return { ok: false, ...err };
      } finally {
        running = false;
        emit();
      }
    },
    async approveAndResume(
      missionId: string,
      approverId: string,
      resumeOptions: ApproveAndResumeOptions
    ): Promise<MissionControllerResult<MissionRunnerResult>> {
      const trimmedApprover = approverId.trim();
      if (!trimmedApprover) {
        const err: MissionControllerError = {
          code: 'APPROVAL_REQUIRED',
          reason: 'A non-empty approverId is required to approve and resume'
        };
        setError(err);
        return { ok: false, ...err };
      }
      return this.runMission(missionId, {
        ...resumeOptions,
        approvalGranted: true,
        approverId: trimmedApprover
      });
    },
    executeSlash(
      input: string,
      context: SlashExecutionContext = {}
    ): MissionControllerResult<SlashDispatchResult> {
      const res = engine.executeSlashCommand(input, context);
      if (!res.ok) {
        const err = toControllerError(res);
        setError(err);
        return { ok: false, ...err };
      }
      lastSlash = res.value;
      lastError = null;
      persistSnapshot();
      emit();
      return { ok: true, value: res.value };
    },
    exportSnapshot(): string {
      const raw = engine.exportSnapshot();
      snapshotBytes = measureBytes(raw);
      return raw;
    },
    importSnapshot(rawJson: string): MissionControllerResult<SnapshotImportSummary> {
      const res = engine.importSnapshot(rawJson);
      if (!res.ok) {
        const err = toControllerError(res);
        setError(err);
        return { ok: false, ...err };
      }
      lastError = null;
      lastRun = null;
      lastSlash = null;
      persistSnapshot();
      emit();
      return { ok: true, value: res.value };
    },
    reset(clearStorage = true): void {
      engine = new MissionEngine({
        ...options.engineOptions,
        maxSnapshotBytes
      });
      runner = new MissionRunner(engine);
      lastRun = null;
      lastSlash = null;
      lastError = null;
      running = false;
      storageWarning = null;
      snapshotBytes = measureBytes(engine.exportSnapshot());
      if (clearStorage && storage) {
        try {
          if (typeof storage.removeItem === 'function') {
            storage.removeItem(storageKey);
          } else {
            storage.setItem(storageKey, '');
          }
        } catch {
          storageWarning = 'Failed to clear persisted mission snapshot';
        }
      }
      emit();
    }
  };
}

export type MissionController = ReturnType<typeof createMissionController>;
