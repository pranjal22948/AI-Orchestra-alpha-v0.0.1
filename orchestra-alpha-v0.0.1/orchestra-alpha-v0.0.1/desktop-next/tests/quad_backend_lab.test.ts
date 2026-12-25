import { describe, expect, it, vi } from 'vitest';
import {
  MAX_QUAD_CONFIG_BYTES,
  QUAD_BACKEND_STORAGE_KEY,
  buildDiscoveryFromProfile,
  createQuadBackendController,
  type QuadStorageAdapter
} from '../src/lib/utils/quad-backend-controller';

function createMemoryStorage(initial: Record<string, string> = {}): QuadStorageAdapter & {
  data: Map<string, string>;
} {
  const data = new Map<string, string>(Object.entries(initial));
  return {
    data,
    getItem(key: string) {
      return data.has(key) ? data.get(key)! : null;
    },
    setItem(key: string, value: string) {
      data.set(key, value);
    },
    removeItem(key: string) {
      data.delete(key);
    }
  };
}

describe('OMG-22 Quad-Backend Controller & Lab Store Suite', () => {
  it('initializes honestly on dev-iris-xe-16g with null live telemetry', () => {
    const storage = createMemoryStorage();
    const ctrl = createQuadBackendController({ storage });
    const state = ctrl.getState();

    expect(state.selectedProfileId).toBe('dev-iris-xe-16g');
    expect(state.selectedProfile.provenance).toBe('measured');
    expect(state.selectedProfile.backends['intel-cpu'].available).toBe(true);
    expect(state.selectedProfile.backends['intel-igpu'].available).toBe(true);
    expect(state.selectedProfile.backends['intel-npu'].available).toBe(false);
    expect(state.selectedProfile.backends['intel-npu'].provenance).toBe('unavailable');
    expect(state.selectedProfile.backends['intel-npu'].utilizationPct).toBeNull();
    expect(state.selectedProfile.backends['intel-npu'].powerWatts).toBeNull();
    expect(state.selectedProfile.backends['intel-npu'].temperatureC).toBeNull();
    expect(state.selectedProfile.backends['nvidia-dgpu'].available).toBe(false);
    expect(state.selectedProfile.backends['nvidia-dgpu'].provenance).toBe('unavailable');
    expect(state.selectedProfile.backends['nvidia-dgpu'].utilizationPct).toBeNull();
    expect(state.validationErrors).toEqual([]);
    expect(state.lastError).toBeNull();
  });

  it('switches to hypothetical Core Ultra 9 + RTX profiles while preserving null telemetry', () => {
    const storage = createMemoryStorage();
    const ctrl = createQuadBackendController({ storage });

    const r1 = ctrl.selectProfile('ultra9-290hx-rtx5080-64g');
    expect(r1.ok).toBe(true);
    expect(ctrl.getState().selectedProfile.provenance).toBe('hypothetical');
    expect(ctrl.getState().selectedProfile.backends['intel-npu'].utilizationPct).toBeNull();
    expect(ctrl.getState().selectedProfile.backends['nvidia-dgpu'].utilizationPct).toBeNull();

    const r2 = ctrl.selectProfile('nonexistent-profile');
    expect(r2.ok).toBe(false);
    if (!r2.ok) expect(r2.code).toBe('PROFILE_NOT_FOUND');
    expect(ctrl.getState().selectedProfileId).toBe('ultra9-290hx-rtx5080-64g');
  });

  it('rejects invalid config mutations fail-closed without corrupting valid state', () => {
    const storage = createMemoryStorage();
    const ctrl = createQuadBackendController({ storage });

    const badThreads = ctrl.setCpuThreads(0);
    expect(badThreads.ok).toBe(false);
    expect(ctrl.getState().config.cpuThreads).toBe(6);

    const badThermal = ctrl.setThermalCeilingC(120);
    expect(badThermal.ok).toBe(false);
    expect(ctrl.getState().config.thermalCeilingC).toBe(90);

    const badCache = ctrl.setOvCacheDir('   ');
    expect(badCache.ok).toBe(false);
    expect(ctrl.getState().config.ovCacheDir).toBe('~/.cache/ai-orchestra/openvino');

    const badFallback = ctrl.updateConfig({ fallbackOrder: ['nvidia-dgpu', 'intel-npu'] });
    expect(badFallback.ok).toBe(false);
    expect(ctrl.getState().config.fallbackOrder).toContain('intel-cpu');

    const badMaxConcLow = ctrl.setBackendMaxConcurrent('intel-npu', 0);
    expect(badMaxConcLow.ok).toBe(false);
    const badMaxConcHigh = ctrl.setBackendMaxConcurrent('nvidia-dgpu', 9);
    expect(badMaxConcHigh.ok).toBe(false);
    expect(ctrl.getState().config.maxConcurrentPerBackend['intel-npu']).toBe(1);
    expect(ctrl.getState().config.maxConcurrentPerBackend['nvidia-dgpu']).toBe(1);

    const disableCpu = ctrl.setBackendEnabled('intel-cpu', false);
    expect(disableCpu.ok).toBe(false);
    expect(ctrl.getState().lastError?.reason).toContain('intel-cpu');

    // Valid update clears previous error state
    const valid = ctrl.setCpuThreads(8);
    expect(valid.ok).toBe(true);
    expect(ctrl.getState().validationErrors).toEqual([]);
    expect(ctrl.getState().lastError).toBeNull();
  });

  it('routes workloads in auto/manual modes with honest fallback and partitioningAllowed: false', () => {
    const storage = createMemoryStorage();
    const ctrl = createQuadBackendController({ storage });

    // Current dev host lacks NPU and RTX
    const devEmbed = ctrl.scheduleWorkload('embeddings');
    expect(devEmbed.assignedBackend).toBe('intel-igpu');
    expect(devEmbed.usedFallback).toBe(true);
    expect(devEmbed.partitioningAllowed).toBe(false);

    // Switch to RTX 5080 hypothetical profile
    ctrl.selectProfile('ultra9-290hx-rtx5080-64g');
    const npuEmbed = ctrl.scheduleWorkload('embeddings');
    expect(npuEmbed.assignedBackend).toBe('intel-npu');
    expect(npuEmbed.usedFallback).toBe(false);
    expect(npuEmbed.provenance).toBe('hypothetical');

    // Disable NPU toggle -> 'asr' (not in DEFAULT_IGPU_WORKLOADS) falls back to intel-cpu,
    // while 'embeddings' (in DEFAULT_IGPU_WORKLOADS) falls back to intel-igpu
    ctrl.setBackendEnabled('intel-npu', false);
    const disabledNpuAsr = ctrl.scheduleWorkload('asr');
    expect(disabledNpuAsr.assignedBackend).toBe('intel-cpu');
    expect(disabledNpuAsr.usedFallback).toBe(true);
    const disabledNpuEmbed = ctrl.scheduleWorkload('embeddings');
    expect(disabledNpuEmbed.assignedBackend).toBe('intel-igpu');
    expect(disabledNpuEmbed.usedFallback).toBe(true);

    // Re-enable NPU and test manual routing
    ctrl.setBackendEnabled('intel-npu', true);
    ctrl.setSchedulingMode('manual');
    ctrl.setManualPreferredBackend('nvidia-dgpu');
    const manual = ctrl.scheduleWorkload('lightweight-llm');
    expect(manual.assignedBackend).toBe('nvidia-dgpu');
    expect(manual.partitioningAllowed).toBe(false);

    // Energy-efficient auto mode
    ctrl.setSchedulingMode('auto');
    ctrl.setPowerProfile('energy-efficient');
    const eco = ctrl.scheduleWorkload('lightweight-llm');
    expect(eco.assignedBackend).toBe('intel-npu');
  });

  it('queues concurrent multi-backend batches when backend concurrency caps are reached', () => {
    const storage = createMemoryStorage();
    const ctrl = createQuadBackendController({ storage });
    ctrl.selectProfile('ultra9-290hx-rtx5080-64g');

    const mixed = ctrl.runConcurrentBatch([
      { requestId: 'r1', workload: 'reflex' },
      { requestId: 'r2', workload: 'embeddings' },
      { requestId: 'r3', workload: 'vision' },
      { requestId: 'r4', workload: 'primary-coding-llm' }
    ]);
    expect(mixed.parallelBackendsUsed).toBe(4);
    expect(mixed.assignments.every((a) => !a.queued)).toBe(true);

    ctrl.setBackendMaxConcurrent('intel-npu', 1);
    const saturated = ctrl.runConcurrentBatch([
      { requestId: 'n1', workload: 'asr' },
      { requestId: 'n2', workload: 'ocr' }
    ]);
    expect(saturated.assignments[0].queued).toBe(false);
    expect(saturated.assignments[1].queued).toBe(true);
    expect(saturated.activePerBackend['intel-npu']).toBe(1);
  });

  it('checks OpenVINO NPU/iGPU/CPU compatibility honestly with offline and simulated discovery', () => {
    const storage = createMemoryStorage();
    const ctrl = createQuadBackendController({ storage });

    // Honest default discovery on dev-iris-xe-16g reports runtime unavailable
    const offline = ctrl.checkOpenVinoCompatibility('NPU', 'embeddings', 'int8');
    expect(offline.compatible).toBe(false);
    expect(offline.fallbackDevice).toBe('intel-cpu');

    // Explicit simulated discovery checks node permissions, precision, and workload envelope
    ctrl.selectProfile('ultra9-290hx-rtx5080-64g');
    const ready = buildDiscoveryFromProfile(ctrl.getState().selectedProfile, {
      runtimeAvailable: true,
      openvinoVersion: '2025.1',
      devices: ['CPU', 'GPU', 'NPU'],
      npuDeviceNodePresent: true,
      npuRenderGroupAccessible: true
    });
    expect(ctrl.checkOpenVinoCompatibility('NPU', 'embeddings', 'int8', ready).compatible).toBe(true);
    expect(ctrl.checkOpenVinoCompatibility('NPU', 'large-llm', 'int4', ready).compatible).toBe(false);
    expect(ctrl.checkOpenVinoCompatibility('NPU', 'asr', 'fp32', ready).compatible).toBe(false);

    const noPerm = { ...ready, npuRenderGroupAccessible: false };
    expect(ctrl.checkOpenVinoCompatibility('NPU', 'asr', 'fp16', noPerm).reason).toContain('render');
    expect(ctrl.checkOpenVinoCompatibility('GPU', 'vision', 'fp16', ready).compatible).toBe(true);
    expect(ctrl.checkOpenVinoCompatibility('CPU', 'embeddings', 'fp16', ready).compatible).toBe(true);
  });

  it('exports/imports bounded JSON safely and ignores injected fake telemetry', () => {
    const storage = createMemoryStorage();
    const ctrl = createQuadBackendController({ storage });
    ctrl.selectProfile('ultra9-290hx-rtx5090-64g');
    ctrl.setPowerProfile('max-performance');
    ctrl.setCpuThreads(12);

    const exported = ctrl.exportConfig();
    expect(exported.length).toBeLessThanOrEqual(MAX_QUAD_CONFIG_BYTES);

    // Attempt to inject fake live telemetry via import payload
    const parsed = JSON.parse(exported);
    parsed.config.fakeUtilizationPct = 99;
    parsed.selectedProfile = {
      backends: { 'intel-npu': { utilizationPct: 88, provenance: 'measured' } }
    };

    const ctrl2 = createQuadBackendController({ storage: createMemoryStorage() });
    const imp = ctrl2.importConfig(JSON.stringify(parsed));
    expect(imp.ok).toBe(true);
    expect(ctrl2.getState().selectedProfileId).toBe('ultra9-290hx-rtx5090-64g');
    expect(ctrl2.getState().config.profile).toBe('max-performance');
    expect(ctrl2.getState().config.cpuThreads).toBe(12);
    expect(ctrl2.getState().selectedProfile.provenance).toBe('hypothetical');
    expect(ctrl2.getState().selectedProfile.backends['intel-npu'].utilizationPct).toBeNull();
    expect('fakeUtilizationPct' in ctrl2.getState().config).toBe(false);

    // Reject oversized import
    const oversized = JSON.stringify({
      version: 1,
      selectedProfileId: 'dev-iris-xe-16g',
      config: { ovCacheDir: 'a'.repeat(MAX_QUAD_CONFIG_BYTES + 100) }
    });
    const badSize = ctrl2.importConfig(oversized);
    expect(badSize.ok).toBe(false);
    if (!badSize.ok) expect(badSize.code).toBe('OVERSIZED_SNAPSHOT');
  });

  it('recovers fail-closed from corrupt or oversized persisted localStorage snapshots', () => {
    const corruptStorage = createMemoryStorage({
      [QUAD_BACKEND_STORAGE_KEY]: '{not valid json'
    });
    const c1 = createQuadBackendController({ storage: corruptStorage });
    expect(c1.getState().selectedProfileId).toBe('dev-iris-xe-16g');
    expect(c1.getState().storageWarning).toContain('corrupt JSON');

    const hugeStorage = createMemoryStorage({
      [QUAD_BACKEND_STORAGE_KEY]: 'x'.repeat(MAX_QUAD_CONFIG_BYTES + 50)
    });
    const c2 = createQuadBackendController({ storage: hugeStorage });
    expect(c2.getState().selectedProfileId).toBe('dev-iris-xe-16g');
    expect(c2.getState().storageWarning).toContain('exceeds max limit');
  });

  it('notifies subscribers on state changes and supports reset', () => {
    const storage = createMemoryStorage();
    const ctrl = createQuadBackendController({ storage });
    const listener = vi.fn();
    const unsub = ctrl.subscribe(listener);

    ctrl.setPowerProfile('energy-efficient');
    expect(listener).toHaveBeenCalledTimes(1);

    ctrl.reset(true);
    expect(listener).toHaveBeenCalledTimes(2);
    expect(ctrl.getState().config.profile).toBe('balanced');
    expect(storage.data.has(QUAD_BACKEND_STORAGE_KEY)).toBe(false);

    unsub();
    ctrl.setCpuThreads(4);
    expect(listener).toHaveBeenCalledTimes(2);
  });
});
