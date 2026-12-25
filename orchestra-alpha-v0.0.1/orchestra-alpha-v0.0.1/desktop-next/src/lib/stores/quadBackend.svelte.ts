// SPDX-License-Identifier: Apache-2.0
// Svelte 5 reactive store wrapper over QuadBackendController (quad-backend-controller.ts).

import type {
  ConcurrentBatchResult,
  OpenVinoCompatibilityResult,
  OpenVinoDeviceDiscoveryResult,
  OpenVinoDeviceName,
  PowerPerformanceProfile,
  QuadBackendId,
  QuadBackendLabConfig,
  QuadSystemProfile,
  QuadWorkloadKind,
  SchedulingMode,
  WorkloadScheduleDecision
} from '../types/quadBackend';
import {
  createQuadBackendController,
  type QuadBackendControllerOptions,
  type QuadBatchRequestItem,
  type QuadControllerError
} from '../utils/quad-backend-controller';

export function createQuadBackendStore(options: QuadBackendControllerOptions = {}) {
  const controller = createQuadBackendController(options);
  const initial = controller.getState();

  let selectedProfileId = $state<string>(initial.selectedProfileId);
  let selectedProfile = $state<QuadSystemProfile>(initial.selectedProfile);
  let config = $state<QuadBackendLabConfig>(initial.config);
  let validationErrors = $state<string[]>(initial.validationErrors);
  let lastDecision = $state<WorkloadScheduleDecision | null>(initial.lastDecision);
  let lastBatch = $state<ConcurrentBatchResult | null>(initial.lastBatch);
  let lastCompatibility = $state<OpenVinoCompatibilityResult | null>(initial.lastCompatibility);
  let lastError = $state<QuadControllerError | null>(initial.lastError);
  let storageWarning = $state<string | null>(initial.storageWarning);
  let snapshotBytes = $state<number>(initial.snapshotBytes);

  controller.subscribe((next) => {
    selectedProfileId = next.selectedProfileId;
    selectedProfile = next.selectedProfile;
    config = next.config;
    validationErrors = next.validationErrors;
    lastDecision = next.lastDecision;
    lastBatch = next.lastBatch;
    lastCompatibility = next.lastCompatibility;
    lastError = next.lastError;
    storageWarning = next.storageWarning;
    snapshotBytes = next.snapshotBytes;
  });

  return {
    get profiles() {
      return initial.profiles;
    },
    get maxSnapshotBytes() {
      return controller.maxSnapshotBytes;
    },
    get selectedProfileId() {
      return selectedProfileId;
    },
    get selectedProfile() {
      return selectedProfile;
    },
    get config() {
      return config;
    },
    get validationErrors() {
      return validationErrors;
    },
    get lastDecision() {
      return lastDecision;
    },
    get lastBatch() {
      return lastBatch;
    },
    get lastCompatibility() {
      return lastCompatibility;
    },
    get lastError() {
      return lastError;
    },
    get storageWarning() {
      return storageWarning;
    },
    get snapshotBytes() {
      return snapshotBytes;
    },
    selectProfile(profileId: string) {
      return controller.selectProfile(profileId);
    },
    updateConfig(patch: Partial<QuadBackendLabConfig>) {
      return controller.updateConfig(patch);
    },
    setBackendEnabled(backendId: QuadBackendId, enabled: boolean) {
      return controller.setBackendEnabled(backendId, enabled);
    },
    setBackendMaxConcurrent(backendId: QuadBackendId, limit: number) {
      return controller.setBackendMaxConcurrent(backendId, limit);
    },
    setSchedulingMode(mode: SchedulingMode) {
      return controller.setSchedulingMode(mode);
    },
    setPowerProfile(profile: PowerPerformanceProfile) {
      return controller.setPowerProfile(profile);
    },
    setManualPreferredBackend(backendId: QuadBackendId | null) {
      return controller.setManualPreferredBackend(backendId);
    },
    setThermalCeilingC(tempC: number) {
      return controller.setThermalCeilingC(tempC);
    },
    setOvCacheDir(dir: string) {
      return controller.setOvCacheDir(dir);
    },
    setCpuThreads(threads: number) {
      return controller.setCpuThreads(threads);
    },
    scheduleWorkload(workload: QuadWorkloadKind) {
      return controller.scheduleWorkload(workload);
    },
    runConcurrentBatch(items: ReadonlyArray<QuadBatchRequestItem>) {
      return controller.runConcurrentBatch(items);
    },
    checkOpenVinoCompatibility(
      device: OpenVinoDeviceName,
      workload: QuadWorkloadKind,
      precision: string,
      discoveryOverride?: OpenVinoDeviceDiscoveryResult
    ) {
      return controller.checkOpenVinoCompatibility(device, workload, precision, discoveryOverride);
    },
    exportConfig() {
      return controller.exportConfig();
    },
    importConfig(rawJson: string) {
      return controller.importConfig(rawJson);
    },
    reset(clearStorage = true) {
      controller.reset(clearStorage);
    }
  };
}

export const quadBackendStore = createQuadBackendStore();
