import { describe, expect, it } from 'vitest';
import {
  QUAD_SYSTEM_PROFILES,
  checkOpenVinoDeviceCompatibility,
  createDefaultQuadLabConfig,
  scheduleConcurrentBatch,
  scheduleQuadBackendWorkload,
  validateQuadBackendConfig,
  type OpenVinoDeviceDiscoveryResult,
  type QuadSystemProfile
} from '../src/lib/types/quadBackend';

const devHost = QUAD_SYSTEM_PROFILES.find((p) => p.id === 'dev-iris-xe-16g')!;
const rtx5080Host = QUAD_SYSTEM_PROFILES.find((p) => p.id === 'ultra9-290hx-rtx5080-64g')!;
const rtx5090Host = QUAD_SYSTEM_PROFILES.find((p) => p.id === 'ultra9-290hx-rtx5090-64g')!;

describe('Quad-Backend Intelligence & Intel NPU', () => {
  it('enforces honesty invariants: no fabricated NPU or RTX telemetry on current dev host', () => {
    expect(devHost.provenance).toBe('measured');
    expect(devHost.backends['intel-npu'].available).toBe(false);
    expect(devHost.backends['intel-npu'].provenance).toBe('unavailable');
    expect(devHost.backends['intel-npu'].utilizationPct).toBeNull();
    expect(devHost.backends['nvidia-dgpu'].available).toBe(false);
    expect(devHost.backends['nvidia-dgpu'].provenance).toBe('unavailable');
    expect(devHost.backends['nvidia-dgpu'].powerWatts).toBeNull();

    // Future profiles must be explicitly labeled hypothetical with null live telemetry
    for (const target of [rtx5080Host, rtx5090Host]) {
      expect(target.provenance).toBe('hypothetical');
      expect(target.backends['intel-npu'].utilizationPct).toBeNull();
      expect(target.backends['nvidia-dgpu'].utilizationPct).toBeNull();
    }
  });

  it('routes independent workloads simultaneously across all four units on target hardware', () => {
    const config = createDefaultQuadLabConfig(8);
    const batch = scheduleConcurrentBatch(
      [
        { requestId: 'r1', workload: 'reflex' },
        { requestId: 'r2', workload: 'embeddings' },
        { requestId: 'r3', workload: 'vision' },
        { requestId: 'r4', workload: 'primary-coding-llm' }
      ],
      rtx5080Host,
      config
    );

    expect(batch.parallelBackendsUsed).toBe(4);
    expect(batch.assignments.find((a) => a.requestId === 'r1')?.backend).toBe('intel-cpu');
    expect(batch.assignments.find((a) => a.requestId === 'r2')?.backend).toBe('intel-npu');
    expect(batch.assignments.find((a) => a.requestId === 'r3')?.backend).toBe('intel-igpu');
    expect(batch.assignments.find((a) => a.requestId === 'r4')?.backend).toBe('nvidia-dgpu');
    expect(batch.assignments.every((a) => !a.queued)).toBe(true);
  });

  it('queues additional requests when a backend reaches its concurrency limit', () => {
    const config = createDefaultQuadLabConfig(8);
    config.maxConcurrentPerBackend['intel-npu'] = 1;
    const batch = scheduleConcurrentBatch(
      [
        { requestId: 'n1', workload: 'asr' },
        { requestId: 'n2', workload: 'ocr' }
      ],
      rtx5080Host,
      config
    );
    expect(batch.assignments[0].queued).toBe(false);
    expect(batch.assignments[1].queued).toBe(true);
    expect(batch.activePerBackend['intel-npu']).toBe(1);
  });

  it('falls back cleanly on current dev host without NPU or RTX', () => {
    const config = createDefaultQuadLabConfig(6);
    const embed = scheduleQuadBackendWorkload('embeddings', devHost, config);
    expect(embed.assignedBackend).toBe('intel-igpu');
    expect(embed.usedFallback).toBe(true);
    expect(embed.partitioningAllowed).toBe(false);

    const coding = scheduleQuadBackendWorkload('primary-coding-llm', devHost, config);
    expect(coding.assignedBackend).toBe('intel-cpu');
    expect(coding.usedFallback).toBe(true);
  });

  it('respects NPU disable toggle and thermal ceiling throttling', () => {
    const config = createDefaultQuadLabConfig(8);
    config.npuEnabled = false;
    const disabledDecision = scheduleQuadBackendWorkload('vad', rtx5080Host, config);
    expect(disabledDecision.assignedBackend).not.toBe('intel-npu');
    expect(disabledDecision.usedFallback).toBe(true);

    const hotProfile: QuadSystemProfile = {
      ...rtx5080Host,
      backends: {
        ...rtx5080Host.backends,
        'nvidia-dgpu': { ...rtx5080Host.backends['nvidia-dgpu'], temperatureC: 95 }
      }
    };
    const hotConfig = createDefaultQuadLabConfig(8);
    hotConfig.thermalCeilingC = 90;
    const hotDecision = scheduleQuadBackendWorkload('large-llm', hotProfile, hotConfig);
    expect(hotDecision.assignedBackend).not.toBe('nvidia-dgpu');
    expect(hotDecision.usedFallback).toBe(true);
  });

  it('supports energy-efficient and manual backend profiles', () => {
    const eco = createDefaultQuadLabConfig(8);
    eco.profile = 'energy-efficient';
    // vision prefers intel-igpu over nvidia-dgpu in eco mode (not unsupported intel-npu)
    expect(scheduleQuadBackendWorkload('vision', rtx5080Host, eco).assignedBackend).toBe(
      'intel-igpu'
    );
    // lightweight-llm is supported on intel-npu and stays off RTX in eco mode
    expect(scheduleQuadBackendWorkload('lightweight-llm', rtx5080Host, eco).assignedBackend).toBe(
      'intel-npu'
    );

    const manual = createDefaultQuadLabConfig(8);
    manual.schedulingMode = 'manual';
    manual.manualPreferredBackend = 'nvidia-dgpu';
    expect(scheduleQuadBackendWorkload('lightweight-llm', rtx5090Host, manual).assignedBackend).toBe(
      'nvidia-dgpu'
    );
  });

  it('validates Compute Laboratory configuration bounds', () => {
    const bad = createDefaultQuadLabConfig(6);
    bad.cpuThreads = 0;
    bad.thermalCeilingC = 120;
    bad.fallbackOrder = ['nvidia-dgpu'];
    bad.ovCacheDir = '   ';
    const errors = validateQuadBackendConfig(bad);
    expect(errors.length).toBeGreaterThanOrEqual(4);
    expect(validateQuadBackendConfig(createDefaultQuadLabConfig(6))).toEqual([]);
  });

  it('checks OpenVINO NPU device discovery, permissions, precision, and workload envelope', () => {
    const ready: OpenVinoDeviceDiscoveryResult = {
      runtimeAvailable: true,
      openvinoVersion: '2025.1',
      devices: ['CPU', 'GPU', 'NPU'],
      deviceProperties: { NPU: { FULL_DEVICE_NAME: 'Intel AI Boost' } },
      npuDeviceNodePresent: true,
      npuRenderGroupAccessible: true,
      warnings: [],
      provenance: 'hypothetical'
    };
    expect(checkOpenVinoDeviceCompatibility('NPU', 'embeddings', 'int8', ready).compatible).toBe(
      true
    );
    expect(checkOpenVinoDeviceCompatibility('NPU', 'large-llm', 'int4', ready).compatible).toBe(
      false
    );
    expect(checkOpenVinoDeviceCompatibility('NPU', 'asr', 'fp32', ready).compatible).toBe(false);

    const noPerm: OpenVinoDeviceDiscoveryResult = { ...ready, npuRenderGroupAccessible: false };
    expect(checkOpenVinoDeviceCompatibility('NPU', 'asr', 'fp16', noPerm).reason).toContain(
      'render'
    );

    const noRuntime: OpenVinoDeviceDiscoveryResult = {
      ...ready,
      runtimeAvailable: false,
      devices: []
    };
    expect(
      checkOpenVinoDeviceCompatibility('CPU', 'embeddings', 'fp16', noRuntime).fallbackDevice
    ).toBe('intel-cpu');
  });
});
