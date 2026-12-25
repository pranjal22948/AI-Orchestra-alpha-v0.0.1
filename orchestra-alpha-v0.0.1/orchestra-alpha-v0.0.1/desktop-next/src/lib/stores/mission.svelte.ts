// SPDX-License-Identifier: Apache-2.0
// Svelte 5 reactive store wrapper over MissionController (mission-controller.ts).

import type {
  MissionEventRecord,
  MissionRecord,
  MissionState,
  MissionTaskRecord,
  MissionTransitionContext
} from '../types/mission';
import type { MissionCheckpointSnapshot } from '../utils/mission-dag';
import {
  createMissionController,
  type ApproveAndResumeOptions,
  type ControllerRollbackOptions,
  type MissionControllerError,
  type MissionControllerOptions
} from '../utils/mission-controller';
import type {
  CreateMissionInput,
  SetMissionPlanOptions,
  SlashDispatchResult
} from '../utils/mission-engine';
import type {
  MissionRunnerOptions,
  MissionRunnerResult,
  RunnerTaskRecord
} from '../utils/mission-runner';
import type { SlashExecutionContext } from '../utils/slash-commands';

export function createMissionStore(options: MissionControllerOptions = {}) {
  const controller = createMissionController(options);
  const initial = controller.getState();

  let missions = $state<MissionRecord[]>(initial.missions);
  let activeMissionId = $state<string | null>(initial.activeMissionId);
  let activeMission = $state<MissionRecord | null>(initial.activeMission);
  let tasks = $state<MissionTaskRecord[]>(initial.tasks);
  let checkpoints = $state<MissionCheckpointSnapshot[]>(initial.checkpoints);
  let events = $state<MissionEventRecord[]>(initial.events);
  let lastRun = $state<MissionRunnerResult | null>(initial.lastRun);
  let lastSlash = $state<SlashDispatchResult | null>(initial.lastSlash);
  let lastError = $state<MissionControllerError | null>(initial.lastError);
  let running = $state<boolean>(initial.running);
  let storageWarning = $state<string | null>(initial.storageWarning);
  let snapshotBytes = $state<number>(initial.snapshotBytes);

  controller.subscribe((next) => {
    missions = next.missions;
    activeMissionId = next.activeMissionId;
    activeMission = next.activeMission;
    tasks = next.tasks;
    checkpoints = next.checkpoints;
    events = next.events;
    lastRun = next.lastRun;
    lastSlash = next.lastSlash;
    lastError = next.lastError;
    running = next.running;
    storageWarning = next.storageWarning;
    snapshotBytes = next.snapshotBytes;
  });

  return {
    get maxSnapshotBytes() {
      return controller.maxSnapshotBytes;
    },
    get slashCommands() {
      return controller.slashCommands;
    },
    get missions() {
      return missions;
    },
    get activeMissionId() {
      return activeMissionId;
    },
    get activeMission() {
      return activeMission;
    },
    get tasks() {
      return tasks;
    },
    get checkpoints() {
      return checkpoints;
    },
    get events() {
      return events;
    },
    get lastRun() {
      return lastRun;
    },
    get lastSlash() {
      return lastSlash;
    },
    get lastError() {
      return lastError;
    },
    get running() {
      return running;
    },
    get storageWarning() {
      return storageWarning;
    },
    get snapshotBytes() {
      return snapshotBytes;
    },
    createMission(input: CreateMissionInput) {
      return controller.createMission(input);
    },
    setActiveMission(missionId: string) {
      return controller.setActiveMission(missionId);
    },
    loadPlan(
      missionId: string,
      planTasks: readonly RunnerTaskRecord[],
      planOptions?: SetMissionPlanOptions
    ) {
      return controller.loadPlan(missionId, planTasks, planOptions);
    },
    advanceMission(
      missionId: string,
      targetState: MissionState,
      context?: MissionTransitionContext
    ) {
      return controller.advanceMission(missionId, targetState, context);
    },
    requestApproval(missionId: string, reason: string) {
      return controller.requestApproval(missionId, reason);
    },
    approveAndTransition(
      missionId: string,
      targetState: 'running' | 'ready',
      approverId: string,
      reason?: string
    ) {
      return controller.approveAndTransition(missionId, targetState, approverId, reason);
    },
    createCheckpoint(missionId: string, note: string) {
      return controller.createCheckpoint(missionId, note);
    },
    rollback(missionId: string, rollbackOptions?: ControllerRollbackOptions) {
      return controller.rollback(missionId, rollbackOptions);
    },
    runMission(missionId: string, runnerOptions: MissionRunnerOptions) {
      return controller.runMission(missionId, runnerOptions);
    },
    approveAndResume(
      missionId: string,
      approverId: string,
      resumeOptions: ApproveAndResumeOptions
    ) {
      return controller.approveAndResume(missionId, approverId, resumeOptions);
    },
    executeSlash(input: string, context?: SlashExecutionContext) {
      return controller.executeSlash(input, context);
    },
    exportSnapshot() {
      return controller.exportSnapshot();
    },
    importSnapshot(rawJson: string) {
      return controller.importSnapshot(rawJson);
    },
    reset(clearStorage = true) {
      controller.reset(clearStorage);
    }
  };
}

export const missionStore = createMissionStore();
