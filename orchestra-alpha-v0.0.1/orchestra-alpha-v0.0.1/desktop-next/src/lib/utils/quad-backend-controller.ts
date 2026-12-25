// SPDX-License-Identifier: Apache-2.0
// Pure TypeScript controller for Project Omega Quad-Backend & Intel NPU Intelligence Lab.
// Zero Svelte rune imports so it can be unit-tested directly in Node Vitest.

import {
  QUAD_SYSTEM_PROFILES,
  checkOpenVinoDeviceCompatibility,
  createDefaultQuadLabConfig,
  scheduleConcurrentBatch,
  scheduleQuadBackendWorkload,
  validateQuadBackendConfig,
  type ConcurrentBatchResult,
  type OpenVinoCompatibilityResult,
  type OpenVinoDeviceDiscoveryResult,
  type OpenVinoDeviceName,
  type PowerPerformanceProfile,
  type QuadBackendId,
  type QuadBackendLabConfig,
  type QuadSystemProfile,
  type QuadWorkloadKind,
  type SchedulingMode,
  type WorkloadScheduleDecision
} from '../types/quadBackend';

export const QUAD_BACKEND_STORAGE_KEY = 'orchestra.quad-backend.v1';
export const MAX_QUAD_CONFIG_BYTES = 16 * 1024; // 16 KiB bounded config snapshot
export const QUAD_CONFIG_SCHEMA_VERSION = 1;

const UTF8_ENCODER = new TextEncoder();

export const QUAD_BACKEND_IDS: readonly QuadBackendId[] = [
  'intel-cpu',
  'intel-npu',
  'intel-igpu',
  'nvidia-dgpu'
];

export interface QuadStorageAdapter {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem?(key: string): void;
}

export type QuadControllerErrorCode =
  | 'VALIDATION_ERROR'
  | 'PROFILE_NOT_FOUND'
  | 'IMPORT_ERROR'
  | 'OVERSIZED_SNAPSHOT'
  | 'STORAGE_ERROR';

export interface QuadControllerError {
  code: QuadControllerErrorCode;
  reason: string;
  details?: string[];
}

export type QuadControllerResult<T> =
  | { ok: true; value: T }
  | { ok: false; code: QuadControllerErrorCode; reason: string; details?: string[] };

export interface QuadBatchRequestItem {
  requestId: string;
  workload: QuadWorkloadKind;
}

export interface PersistedQuadConfigSnapshot {
  version: number;
  selectedProfileId: string;
  config: QuadBackendLabConfig;
}

export interface QuadBackendControllerState {
  selectedProfileId: string;
  selectedProfile: QuadSystemProfile;
  profiles: readonly QuadSystemProfile[];
  config: QuadBackendLabConfig;
  validationErrors: string[];
  lastDecision: WorkloadScheduleDecision | null;
  lastBatch: ConcurrentBatchResult | null;
  lastCompatibility: OpenVinoCompatibilityResult | null;
  lastError: QuadControllerError | null;
  storageWarning: string | null;
  snapshotBytes: number;
}

export interface QuadBackendControllerOptions {
  storage?: QuadStorageAdapter | null;
  storageKey?: string;
  maxSnapshotBytes?: number;
  defaultProfileId?: string;
  defaultCpuThreads?: number;
  onChange?: (state: QuadBackendControllerState) => void;
}

function measureBytes(value: string): number {
  return UTF8_ENCODER.encode(value).length;
}

function cloneConfig(config: QuadBackendLabConfig): QuadBackendLabConfig {
  return {
    ...config,
    npuWorkloads: [...config.npuWorkloads],
    fallbackOrder: [...config.fallbackOrder],
    maxConcurrentPerBackend: {
      'intel-cpu': config.maxConcurrentPerBackend['intel-cpu'],
      'intel-npu': config.maxConcurrentPerBackend['intel-npu'],
      'intel-igpu': config.maxConcurrentPerBackend['intel-igpu'],
      'nvidia-dgpu': config.maxConcurrentPerBackend['nvidia-dgpu']
    }
  };
}

function findProfile(profileId: string): QuadSystemProfile | null {
  return QUAD_SYSTEM_PROFILES.find((p) => p.id === profileId) ?? null;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isQuadBackendId(value: unknown): value is QuadBackendId {
  return typeof value === 'string' && (QUAD_BACKEND_IDS as readonly string[]).includes(value);
}

function isSchedulingMode(value: unknown): value is SchedulingMode {
  return value === 'auto' || value === 'manual';
}

function isPowerProfile(value: unknown): value is PowerPerformanceProfile {
  return value === 'energy-efficient' || value === 'balanced' || value === 'max-performance';
}

export function getSafeQuadLocalStorage(): QuadStorageAdapter | null {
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

export function buildDiscoveryFromProfile(
  profile: QuadSystemProfile,
  overrides: Partial<OpenVinoDeviceDiscoveryResult> = {}
): OpenVinoDeviceDiscoveryResult {
  const devices: OpenVinoDeviceName[] = [];
  if (profile.backends['intel-cpu'].available) devices.push('CPU');
  if (profile.backends['intel-igpu'].available) devices.push('GPU');
  if (profile.backends['intel-npu'].available) devices.push('NPU');

  const npuAvailable = profile.backends['intel-npu'].available;
  const runtimeAvailable = overrides.runtimeAvailable ?? false;

  return {
    runtimeAvailable,
    openvinoVersion: runtimeAvailable ? (overrides.openvinoVersion ?? 'unknown') : null,
    devices: overrides.devices ?? (runtimeAvailable ? devices : []),
    deviceProperties: overrides.deviceProperties ?? {},
    npuDeviceNodePresent: overrides.npuDeviceNodePresent ?? npuAvailable,
    npuRenderGroupAccessible: overrides.npuRenderGroupAccessible ?? npuAvailable,
    warnings: overrides.warnings ?? (
      runtimeAvailable
        ? []
        : ['OpenVINO runtime probe not executed on this host; using honest offline profile data.']
    ),
    provenance: overrides.provenance ?? profile.provenance
  };
}

function parsePersistedSnapshot(
  rawJson: string,
  maxBytes: number
): QuadControllerResult<PersistedQuadConfigSnapshot> {
  if (typeof rawJson !== 'string' || rawJson.trim().length === 0) {
    return {
      ok: false,
      code: 'IMPORT_ERROR',
      reason: 'Config JSON is empty.'
    };
  }
  const bytes = measureBytes(rawJson);
  if (bytes > maxBytes) {
    return {
      ok: false,
      code: 'OVERSIZED_SNAPSHOT',
      reason: `Config JSON (${bytes} bytes) exceeds max limit of ${maxBytes} bytes.`
    };
  }

  let parsed: unknown;
  try {
    parsed = JSON.parse(rawJson);
  } catch {
    return {
      ok: false,
      code: 'IMPORT_ERROR',
      reason: 'Config JSON could not be parsed (corrupt JSON).'
    };
  }

  if (!isRecord(parsed)) {
    return {
      ok: false,
      code: 'IMPORT_ERROR',
      reason: 'Config JSON root must be an object.'
    };
  }

  if (parsed.version !== undefined && parsed.version !== QUAD_CONFIG_SCHEMA_VERSION) {
    return {
      ok: false,
      code: 'IMPORT_ERROR',
      reason: `Unsupported config schema version: ${String(parsed.version)}.`
    };
  }

  const profileId = parsed.selectedProfileId;
  if (typeof profileId !== 'string' || !findProfile(profileId)) {
    return {
      ok: false,
      code: 'PROFILE_NOT_FOUND',
      reason: `Unknown system profile id: ${String(profileId)}.`
    };
  }

  const rawCfg = parsed.config;
  if (!isRecord(rawCfg)) {
    return {
      ok: false,
      code: 'IMPORT_ERROR',
      reason: 'Config JSON must include a config object.'
    };
  }

  const defaults = createDefaultQuadLabConfig(6);

  if (rawCfg.schedulingMode !== undefined && !isSchedulingMode(rawCfg.schedulingMode)) {
    return {
      ok: false,
      code: 'VALIDATION_ERROR',
      reason: `Invalid schedulingMode: ${String(rawCfg.schedulingMode)}.`
    };
  }
  if (rawCfg.profile !== undefined && !isPowerProfile(rawCfg.profile)) {
    return {
      ok: false,
      code: 'VALIDATION_ERROR',
      reason: `Invalid power profile: ${String(rawCfg.profile)}.`
    };
  }
  if (
    rawCfg.manualPreferredBackend !== undefined &&
    rawCfg.manualPreferredBackend !== null &&
    !isQuadBackendId(rawCfg.manualPreferredBackend)
  ) {
    return {
      ok: false,
      code: 'VALIDATION_ERROR',
      reason: `Invalid manualPreferredBackend: ${String(rawCfg.manualPreferredBackend)}.`
    };
  }

  if (rawCfg.fallbackOrder !== undefined) {
    if (
      !Array.isArray(rawCfg.fallbackOrder) ||
      !rawCfg.fallbackOrder.every(isQuadBackendId)
    ) {
      return {
        ok: false,
        code: 'VALIDATION_ERROR',
        reason: 'fallbackOrder must be an array of valid QuadBackendId values.'
      };
    }
  }

  if (rawCfg.npuWorkloads !== undefined) {
    if (
      !Array.isArray(rawCfg.npuWorkloads) ||
      !rawCfg.npuWorkloads.every((w) => typeof w === 'string' && w.trim().length > 0)
    ) {
      return {
        ok: false,
        code: 'VALIDATION_ERROR',
        reason: 'npuWorkloads must be an array of non-empty workload identifiers.'
      };
    }
  }

  const maxConcurrent = { ...defaults.maxConcurrentPerBackend };
  if (rawCfg.maxConcurrentPerBackend !== undefined) {
    if (!isRecord(rawCfg.maxConcurrentPerBackend)) {
      return {
        ok: false,
        code: 'VALIDATION_ERROR',
        reason: 'maxConcurrentPerBackend must be an object mapping backend ids to integers.'
      };
    }
    for (const id of QUAD_BACKEND_IDS) {
      if (rawCfg.maxConcurrentPerBackend[id] !== undefined) {
        maxConcurrent[id] = Number(rawCfg.maxConcurrentPerBackend[id]);
      }
    }
  }

  // Construct strictly whitelisted config so injected telemetry or unknown keys are discarded.
  const config: QuadBackendLabConfig = {
    schedulingMode: (rawCfg.schedulingMode as SchedulingMode) ?? defaults.schedulingMode,
    profile: (rawCfg.profile as PowerPerformanceProfile) ?? defaults.profile,
    manualPreferredBackend:
      rawCfg.manualPreferredBackend === null
        ? null
        : ((rawCfg.manualPreferredBackend as QuadBackendId) ?? defaults.manualPreferredBackend),
    npuEnabled: typeof rawCfg.npuEnabled === 'boolean' ? rawCfg.npuEnabled : defaults.npuEnabled,
    npuModelId:
      rawCfg.npuModelId === null || typeof rawCfg.npuModelId === 'string'
        ? rawCfg.npuModelId
        : defaults.npuModelId,
    npuWorkloads: Array.isArray(rawCfg.npuWorkloads)
      ? (rawCfg.npuWorkloads as QuadWorkloadKind[])
      : defaults.npuWorkloads,
    igpuEnabled:
      typeof rawCfg.igpuEnabled === 'boolean' ? rawCfg.igpuEnabled : defaults.igpuEnabled,
    igpuModelId:
      rawCfg.igpuModelId === null || typeof rawCfg.igpuModelId === 'string'
        ? rawCfg.igpuModelId
        : defaults.igpuModelId,
    nvidiaEnabled:
      typeof rawCfg.nvidiaEnabled === 'boolean' ? rawCfg.nvidiaEnabled : defaults.nvidiaEnabled,
    nvidiaModelId:
      rawCfg.nvidiaModelId === null || typeof rawCfg.nvidiaModelId === 'string'
        ? rawCfg.nvidiaModelId
        : defaults.nvidiaModelId,
    cpuThreads:
      rawCfg.cpuThreads !== undefined ? Number(rawCfg.cpuThreads) : defaults.cpuThreads,
    maxConcurrentPerBackend: maxConcurrent,
    fallbackOrder: Array.isArray(rawCfg.fallbackOrder)
      ? (rawCfg.fallbackOrder as QuadBackendId[])
      : defaults.fallbackOrder,
    ovCacheDir:
      rawCfg.ovCacheDir !== undefined ? String(rawCfg.ovCacheDir) : defaults.ovCacheDir,
    thermalCeilingC:
      rawCfg.thermalCeilingC !== undefined
        ? Number(rawCfg.thermalCeilingC)
        : defaults.thermalCeilingC
  };

  const validationErrors = validateQuadBackendConfig(config);
  if (validationErrors.length > 0) {
    return {
      ok: false,
      code: 'VALIDATION_ERROR',
      reason: validationErrors[0],
      details: validationErrors
    };
  }

  return {
    ok: true,
    value: {
      version: QUAD_CONFIG_SCHEMA_VERSION,
      selectedProfileId: profileId,
      config
    }
  };
}

export class QuadBackendController {
  readonly storageKey: string;
  readonly maxSnapshotBytes: number;
  private readonly storage: QuadStorageAdapter | null;
  private readonly listeners = new Set<(state: QuadBackendControllerState) => void>();

  private selectedProfileId: string;
  private config: QuadBackendLabConfig;
  private validationErrors: string[] = [];
  private lastDecision: WorkloadScheduleDecision | null = null;
  private lastBatch: ConcurrentBatchResult | null = null;
  private lastCompatibility: OpenVinoCompatibilityResult | null = null;
  private lastError: QuadControllerError | null = null;
  private storageWarning: string | null = null;
  private snapshotBytes = 0;

  constructor(options: QuadBackendControllerOptions = {}) {
    this.storage = options.storage === undefined ? getSafeQuadLocalStorage() : options.storage;
    this.storageKey = options.storageKey ?? QUAD_BACKEND_STORAGE_KEY;
    this.maxSnapshotBytes = options.maxSnapshotBytes ?? MAX_QUAD_CONFIG_BYTES;

    const requestedProfile = options.defaultProfileId ?? 'dev-iris-xe-16g';
    const validProfile = findProfile(requestedProfile) ?? QUAD_SYSTEM_PROFILES[0];
    this.selectedProfileId = validProfile.id;
    this.config = createDefaultQuadLabConfig(options.defaultCpuThreads ?? 6);

    if (options.onChange) {
      this.listeners.add(options.onChange);
    }

    this.hydrateFromStorage();
  }

  private getSelectedProfile(): QuadSystemProfile {
    return findProfile(this.selectedProfileId) ?? QUAD_SYSTEM_PROFILES[0];
  }

  private serialize(): string {
    const payload: PersistedQuadConfigSnapshot = {
      version: QUAD_CONFIG_SCHEMA_VERSION,
      selectedProfileId: this.selectedProfileId,
      config: cloneConfig(this.config)
    };
    return JSON.stringify(payload);
  }

  private hydrateFromStorage(): void {
    if (!this.storage) return;
    let raw: string | null = null;
    try {
      raw = this.storage.getItem(this.storageKey);
    } catch {
      this.storageWarning = 'Failed to read quad-backend config from storage; using defaults.';
      return;
    }
    if (raw === null) {
      this.snapshotBytes = measureBytes(this.serialize());
      return;
    }

    const parsed = parsePersistedSnapshot(raw, this.maxSnapshotBytes);
    if (!parsed.ok) {
      this.storageWarning = `Recovered from invalid persisted quad-backend config: ${parsed.reason}`;
      this.lastError = {
        code: parsed.code,
        reason: parsed.reason,
        details: parsed.details
      };
      this.snapshotBytes = measureBytes(this.serialize());
      return;
    }

    this.selectedProfileId = parsed.value.selectedProfileId;
    this.config = cloneConfig(parsed.value.config);
    this.storageWarning = null;
    this.snapshotBytes = measureBytes(raw);
  }

  private persist(): void {
    const serialized = this.serialize();
    const bytes = measureBytes(serialized);
    this.snapshotBytes = bytes;

    if (!this.storage) return;
    if (bytes > this.maxSnapshotBytes) {
      this.storageWarning = `Config snapshot (${bytes} bytes) exceeds limit (${this.maxSnapshotBytes} bytes); not persisted.`;
      this.lastError = {
        code: 'OVERSIZED_SNAPSHOT',
        reason: this.storageWarning
      };
      return;
    }

    try {
      this.storage.setItem(this.storageKey, serialized);
      this.storageWarning = null;
    } catch {
      this.storageWarning = 'Failed to persist quad-backend config to local storage.';
    }
  }

  private emit(): void {
    const snapshot = this.getState();
    for (const listener of this.listeners) {
      listener(snapshot);
    }
  }

  getState(): QuadBackendControllerState {
    return {
      selectedProfileId: this.selectedProfileId,
      selectedProfile: this.getSelectedProfile(),
      profiles: QUAD_SYSTEM_PROFILES,
      config: cloneConfig(this.config),
      validationErrors: [...this.validationErrors],
      lastDecision: this.lastDecision ? { ...this.lastDecision } : null,
      lastBatch: this.lastBatch
        ? {
            assignments: this.lastBatch.assignments.map((a) => ({ ...a })),
            activePerBackend: { ...this.lastBatch.activePerBackend },
            parallelBackendsUsed: this.lastBatch.parallelBackendsUsed
          }
        : null,
      lastCompatibility: this.lastCompatibility ? { ...this.lastCompatibility } : null,
      lastError: this.lastError
        ? { ...this.lastError, details: this.lastError.details ? [...this.lastError.details] : undefined }
        : null,
      storageWarning: this.storageWarning,
      snapshotBytes: this.snapshotBytes
    };
  }

  subscribe(listener: (state: QuadBackendControllerState) => void): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  selectProfile(profileId: string): QuadControllerResult<QuadSystemProfile> {
    const found = findProfile(profileId);
    if (!found) {
      const err: QuadControllerError = {
        code: 'PROFILE_NOT_FOUND',
        reason: `Unknown system profile: ${profileId}`
      };
      this.lastError = err;
      this.emit();
      return { ok: false, ...err };
    }
    this.selectedProfileId = found.id;
    this.lastError = null;
    this.persist();
    this.emit();
    return { ok: true, value: found };
  }

  updateConfig(patch: Partial<QuadBackendLabConfig>): QuadControllerResult<QuadBackendLabConfig> {
    const next: QuadBackendLabConfig = cloneConfig({
      ...this.config,
      ...patch,
      maxConcurrentPerBackend: patch.maxConcurrentPerBackend
        ? { ...this.config.maxConcurrentPerBackend, ...patch.maxConcurrentPerBackend }
        : { ...this.config.maxConcurrentPerBackend },
      fallbackOrder: patch.fallbackOrder ? [...patch.fallbackOrder] : [...this.config.fallbackOrder],
      npuWorkloads: patch.npuWorkloads ? [...patch.npuWorkloads] : [...this.config.npuWorkloads]
    });

    const errors = validateQuadBackendConfig(next);
    if (errors.length > 0) {
      this.validationErrors = errors;
      const err: QuadControllerError = {
        code: 'VALIDATION_ERROR',
        reason: errors[0],
        details: errors
      };
      this.lastError = err;
      this.emit();
      return { ok: false, ...err };
    }

    this.config = next;
    this.validationErrors = [];
    this.lastError = null;
    this.persist();
    this.emit();
    return { ok: true, value: cloneConfig(this.config) };
  }

  setBackendEnabled(
    backendId: QuadBackendId,
    enabled: boolean
  ): QuadControllerResult<QuadBackendLabConfig> {
    if (backendId === 'intel-cpu') {
      if (!enabled) {
        const err: QuadControllerError = {
          code: 'VALIDATION_ERROR',
          reason: 'intel-cpu cannot be disabled because it is the safe terminal fallback.'
        };
        this.validationErrors = [err.reason];
        this.lastError = err;
        this.emit();
        return { ok: false, ...err };
      }
      return { ok: true, value: cloneConfig(this.config) };
    }
    if (backendId === 'intel-npu') return this.updateConfig({ npuEnabled: enabled });
    if (backendId === 'intel-igpu') return this.updateConfig({ igpuEnabled: enabled });
    return this.updateConfig({ nvidiaEnabled: enabled });
  }

  setBackendMaxConcurrent(
    backendId: QuadBackendId,
    limit: number
  ): QuadControllerResult<QuadBackendLabConfig> {
    return this.updateConfig({
      maxConcurrentPerBackend: {
        ...this.config.maxConcurrentPerBackend,
        [backendId]: limit
      }
    });
  }

  setSchedulingMode(mode: SchedulingMode): QuadControllerResult<QuadBackendLabConfig> {
    return this.updateConfig({ schedulingMode: mode });
  }

  setPowerProfile(profile: PowerPerformanceProfile): QuadControllerResult<QuadBackendLabConfig> {
    return this.updateConfig({ profile });
  }

  setManualPreferredBackend(
    backendId: QuadBackendId | null
  ): QuadControllerResult<QuadBackendLabConfig> {
    return this.updateConfig({ manualPreferredBackend: backendId });
  }

  setThermalCeilingC(tempC: number): QuadControllerResult<QuadBackendLabConfig> {
    return this.updateConfig({ thermalCeilingC: tempC });
  }

  setOvCacheDir(dir: string): QuadControllerResult<QuadBackendLabConfig> {
    return this.updateConfig({ ovCacheDir: dir });
  }

  setCpuThreads(threads: number): QuadControllerResult<QuadBackendLabConfig> {
    return this.updateConfig({ cpuThreads: threads });
  }

  scheduleWorkload(workload: QuadWorkloadKind): WorkloadScheduleDecision {
    const decision = scheduleQuadBackendWorkload(
      workload,
      this.getSelectedProfile(),
      this.config
    );
    this.lastDecision = decision;
    this.emit();
    return { ...decision };
  }

  runConcurrentBatch(items: ReadonlyArray<QuadBatchRequestItem>): ConcurrentBatchResult {
    const result = scheduleConcurrentBatch(items, this.getSelectedProfile(), this.config);
    this.lastBatch = result;
    this.emit();
    return {
      assignments: result.assignments.map((a) => ({ ...a })),
      activePerBackend: { ...result.activePerBackend },
      parallelBackendsUsed: result.parallelBackendsUsed
    };
  }

  checkOpenVinoCompatibility(
    device: OpenVinoDeviceName,
    workload: QuadWorkloadKind,
    precision: string,
    discoveryOverride?: OpenVinoDeviceDiscoveryResult
  ): OpenVinoCompatibilityResult {
    const discovery = discoveryOverride ?? buildDiscoveryFromProfile(this.getSelectedProfile());
    const result = checkOpenVinoDeviceCompatibility(device, workload, precision, discovery);
    this.lastCompatibility = result;
    this.emit();
    return { ...result };
  }

  exportConfig(): string {
    return this.serialize();
  }

  importConfig(rawJson: string): QuadControllerResult<PersistedQuadConfigSnapshot> {
    const parsed = parsePersistedSnapshot(rawJson, this.maxSnapshotBytes);
    if (!parsed.ok) {
      this.validationErrors = parsed.details ?? [parsed.reason];
      this.lastError = {
        code: parsed.code,
        reason: parsed.reason,
        details: parsed.details
      };
      this.emit();
      return parsed;
    }

    this.selectedProfileId = parsed.value.selectedProfileId;
    this.config = cloneConfig(parsed.value.config);
    this.validationErrors = [];
    this.lastError = null;
    this.persist();
    this.emit();
    return parsed;
  }

  reset(clearStorage = true): void {
    this.selectedProfileId = 'dev-iris-xe-16g';
    this.config = createDefaultQuadLabConfig(6);
    this.validationErrors = [];
    this.lastDecision = null;
    this.lastBatch = null;
    this.lastCompatibility = null;
    this.lastError = null;
    this.storageWarning = null;
    if (clearStorage && this.storage) {
      try {
        if (typeof this.storage.removeItem === 'function') {
          this.storage.removeItem(this.storageKey);
        } else {
          this.storage.setItem(this.storageKey, this.serialize());
        }
      } catch {
        this.storageWarning = 'Failed to clear persisted quad-backend config.';
      }
    }
    this.snapshotBytes = measureBytes(this.serialize());
    this.emit();
  }
}

export function createQuadBackendController(
  options: QuadBackendControllerOptions = {}
): QuadBackendController {
  return new QuadBackendController(options);
}
