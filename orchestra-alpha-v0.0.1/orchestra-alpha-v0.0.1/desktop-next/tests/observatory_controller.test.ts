// SPDX-License-Identifier: Apache-2.0
/// <reference types="vite/client" />
import { compileModule } from 'svelte/compiler';
import { transformWithEsbuild } from 'vite';
import { describe, expect, it } from 'vitest';
import type { HardwareSummary } from '../src/lib/types/orchestra';
import type { WorkloadFrameReport } from '../src/lib/utils/frame-probe';
import observatoryStoreSource from '../src/lib/stores/observatory.svelte.ts?raw';
import {
  BoundedRingBuffer,
  buildTelemetryExportPayload,
  buildTelemetryPoint,
  createObservatoryController,
  createUnavailableProcessTelemetry,
  evaluateObservatoryHealth,
  findProcessMetric,
  getWindowMaxPoints,
  normalizeProcessTelemetry,
  OBSERVATORY_RAM_FLOOR_MIB,
  OBSERVATORY_RING_CAPACITY,
  serializeTelemetryExport,
  sliceTelemetryWindow
} from '../src/lib/utils/observatory-controller';

function makeHw(overrides: Partial<HardwareSummary> = {}): HardwareSummary {
  return {
    totalRamMib: 16384,
    availableRamMib: 8192,
    swapUsedMib: 1024,
    cpuUsagePct: 22.5,
    gpuName: 'Test GPU',
    vramFreeMib: 2048,
    tempC: 55,
    measured: true,
    ...overrides
  };
}

function makeFrameReport(estimatedMissed: number): WorkloadFrameReport {
  return {
    workload: 'interactive',
    startedAt: '2026-12-26T00:00:00.000Z',
    refreshHz: 60,
    samples: [16.6, 16.7, 16.5],
    median: 16.6,
    p95: 16.7,
    p99: 16.7,
    estimatedMissed,
    environment: {
      mode: 'software_proxy',
      renderer: 'llvmpipe',
      note: 'Software GL proxy'
    }
  };
}

describe('BoundedRingBuffer', () => {
  it('enforces capacity bounds and evicts oldest entries FIFO', () => {
    const ring = new BoundedRingBuffer<number>(3);
    ring.push(1);
    ring.push(2);
    ring.push(3);
    ring.push(4);
    ring.push(5);

    expect(ring.capacity).toBe(3);
    expect(ring.length).toBe(3);
    expect(ring.items()).toEqual([3, 4, 5]);
    expect(ring.tail(2)).toEqual([4, 5]);
    expect(ring.tail(0)).toEqual([]);

    ring.clear();
    expect(ring.length).toBe(0);
    expect(ring.items()).toEqual([]);
  });

  it('rejects non-positive or non-integer capacities', () => {
    expect(() => new BoundedRingBuffer(0)).toThrow();
    expect(() => new BoundedRingBuffer(-5)).toThrow();
    expect(() => new BoundedRingBuffer(2.5)).toThrow();
  });
});

describe('Range window slicing (30s / 1m / 5m)', () => {
  it('slices to 15, 30, and 150 trailing samples respectively', () => {
    const samples = Array.from({ length: 200 }, (_, i) => i + 1);

    expect(getWindowMaxPoints('30s')).toBe(15);
    expect(getWindowMaxPoints('1m')).toBe(30);
    expect(getWindowMaxPoints('5m')).toBe(150);

    expect(sliceTelemetryWindow(samples, '30s')).toEqual(samples.slice(-15));
    expect(sliceTelemetryWindow(samples, '1m')).toEqual(samples.slice(-30));
    expect(sliceTelemetryWindow(samples, '5m')).toEqual(samples.slice(-150));
  });
});

describe('normalizeProcessTelemetry & findProcessMetric', () => {
  it('normalizes camelCase fields and preserves valid zero metrics', () => {
    const view = normalizeProcessTelemetry({
      rootPid: 100,
      processCount: 3,
      rssMib: 0,
      pssMib: 120.5,
      children: [
        { pid: 101, name: 'ai-orchestra-tauri', rssMib: 64.2, pssMib: 40.1 },
        { pid: 102, name: 'WebKitWebProcess', rssMib: 0, pssMib: null }
      ]
    });

    expect(view.available).toBe(true);
    expect(view.rootPid).toBe(100);
    expect(view.processCount).toBe(3);
    expect(view.rssMib).toBe(0);
    expect(view.pssMib).toBe(120.5);
    expect(view.children).toHaveLength(2);
    expect(view.children[1]).toEqual({
      pid: 102,
      name: 'WebKitWebProcess',
      rssMib: 0,
      pssMib: null
    });
  });

  it('normalizes snake_case fields and preserves null for missing or non-finite values', () => {
    const view = normalizeProcessTelemetry({
      root_pid: 42,
      process_count: Number.NaN,
      rss_mib: Number.POSITIVE_INFINITY,
      pss_mib: '99.9',
      children: [
        null,
        'invalid',
        [],
        { pid: -7, name: '   ', rss_mib: 12.3, pss_mib: Number.NEGATIVE_INFINITY },
        { pid: 200, name: 'orchestra-core', rss_mib: undefined, pss_mib: null }
      ]
    });

    expect(view.available).toBe(true);
    expect(view.rootPid).toBe(42);
    expect(view.processCount).toBeNull();
    expect(view.rssMib).toBeNull();
    expect(view.pssMib).toBeNull();
    expect(view.children).toHaveLength(2);
    expect(view.children[0]).toEqual({
      pid: 0,
      name: 'unknown',
      rssMib: 12.3,
      pssMib: null
    });
    expect(view.children[1]).toEqual({
      pid: 200,
      name: 'orchestra-core',
      rssMib: null,
      pssMib: null
    });
  });

  it('returns unavailable view for malformed root payloads', () => {
    expect(normalizeProcessTelemetry(null).available).toBe(false);
    expect(normalizeProcessTelemetry(undefined).available).toBe(false);
    expect(normalizeProcessTelemetry([] as unknown as Record<string, unknown>).available).toBe(false);
  });

  it('finds child metrics case-insensitively and returns null when absent', () => {
    const view = normalizeProcessTelemetry({
      children: [
        { pid: 1, name: 'ai-orchestra-tauri', rssMib: 100, pssMib: 80 },
        { pid: 2, name: 'WebKitWebProcess', rssMib: 250, pssMib: 200 }
      ]
    });

    expect(findProcessMetric(view, 'webkitwebprocess')?.pid).toBe(2);
    expect(findProcessMetric(view, 'TAURI')?.pid).toBe(1);
    expect(findProcessMetric(view, 'orchestra-core')).toBeNull();
    expect(findProcessMetric(view, '   ')).toBeNull();
  });
});

describe('buildTelemetryPoint', () => {
  it('computes RAM % and Swap GiB for measured host samples', () => {
    const pt = buildTelemetryPoint(makeHw({ totalRamMib: 16384, availableRamMib: 8192, swapUsedMib: 2048, cpuUsagePct: 18.4 }), '12:00:00');
    expect(pt).toEqual({
      label: '12:00:00',
      cpu: 18.4,
      ram: 50,
      swap: 2
    });
  });

  it('does not fabricate RAM/Swap values when measured is false', () => {
    const pt = buildTelemetryPoint(
      makeHw({ measured: false, cpuUsagePct: undefined, availableRamMib: 7372, swapUsedMib: 4800 }),
      '12:00:02'
    );
    expect(pt).toEqual({
      label: '12:00:02',
      cpu: null,
      ram: null,
      swap: null
    });
  });
});

describe('evaluateObservatoryHealth (4 GiB RAM floor & alerts)', () => {
  it('reports unknown signals when hardware is unmeasured and no frame probe ran', () => {
    const report = evaluateObservatoryHealth(
      makeHw({ measured: false, tempC: null }),
      null
    );
    expect(report.overall).toBe('unknown');
    expect(report.ramFloorViolated).toBe(false);
    expect(report.ramFloorMib).toBe(OBSERVATORY_RAM_FLOOR_MIB);
    expect(report.alerts).toEqual([]);
    expect(report.signals.ramFloor.status).toBe('unknown');
    expect(report.signals.swap.status).toBe('unknown');
    expect(report.signals.thermal.status).toBe('unknown');
    expect(report.signals.missedFrames.status).toBe('unknown');
  });

  it('flags critical RAM floor violation below 4 GiB (4096 MiB)', () => {
    const report = evaluateObservatoryHealth(
      makeHw({ availableRamMib: 3900 }),
      makeFrameReport(0)
    );
    expect(report.overall).toBe('critical');
    expect(report.ramFloorViolated).toBe(true);
    expect(report.signals.ramFloor.status).toBe('critical');
    expect(report.alerts.some((a) => a.includes('4.0 GiB safety floor'))).toBe(true);
  });

  it('flags warning when approaching floor, elevated swap, thermal, or missed frames', () => {
    const report = evaluateObservatoryHealth(
      makeHw({ availableRamMib: 4600, swapUsedMib: 7 * 1024, tempC: 83 }),
      makeFrameReport(5)
    );
    expect(report.overall).toBe('warning');
    expect(report.ramFloorViolated).toBe(false);
    expect(report.signals.ramFloor.status).toBe('warning');
    expect(report.signals.swap.status).toBe('warning');
    expect(report.signals.thermal.status).toBe('warning');
    expect(report.signals.missedFrames.status).toBe('warning');
    expect(report.alerts).toHaveLength(4);
  });

  it('reports ok when all signals are within nominal thresholds', () => {
    const report = evaluateObservatoryHealth(
      makeHw({ availableRamMib: 9000, swapUsedMib: 512, tempC: 52 }),
      makeFrameReport(1)
    );
    expect(report.overall).toBe('ok');
    expect(report.ramFloorViolated).toBe(false);
    expect(report.alerts).toEqual([]);
  });
});

describe('Bounded JSON telemetry export serialization', () => {
  it('produces valid orchestra-observatory/1.0 export schema', () => {
    const points = Array.from({ length: 40 }, (_, i) => ({
      label: `t${i}`,
      cpu: i,
      ram: 50,
      swap: 1.5
    }));
    const hw = makeHw();
    const health = evaluateObservatoryHealth(hw, makeFrameReport(0));
    const payload = buildTelemetryExportPayload({
      exportedAt: '2026-12-26T00:00:00.000Z',
      measured: true,
      range: '30s',
      ringCapacity: OBSERVATORY_RING_CAPACITY,
      points,
      processTelemetry: createUnavailableProcessTelemetry('test'),
      frameProbe: makeFrameReport(0),
      health
    });

    expect(payload.schema).toBe('orchestra-observatory/1.0');
    expect(payload.exportedAt).toBe('2026-12-26T00:00:00.000Z');
    expect(payload.measured).toBe(true);
    expect(payload.range).toBe('30s');
    expect(payload.sampleCount).toBe(15);
    expect(payload.truncated).toBe(false);
    expect(payload.labels).toHaveLength(15);
    expect(payload.cpuUsedPct).toHaveLength(15);
    expect(payload.ramUsedPct).toHaveLength(15);
    expect(payload.swapUsedGib).toHaveLength(15);
    expect(payload.health.overall).toBe('ok');
  });

  it('truncates oldest samples when serialized JSON exceeds maxBytes', () => {
    const points = Array.from({ length: 150 }, (_, i) => ({
      label: `sample-${i}-xxxxxxxxxxxxxxxxxxxx`,
      cpu: i % 100,
      ram: 45.2,
      swap: 1.25
    }));
    const json = serializeTelemetryExport(
      {
        exportedAt: '2026-12-26T00:00:00.000Z',
        measured: true,
        range: '5m',
        ringCapacity: OBSERVATORY_RING_CAPACITY,
        points,
        processTelemetry: createUnavailableProcessTelemetry('test'),
        frameProbe: null,
        health: evaluateObservatoryHealth(makeHw(), null)
      },
      2048
    );

    const parsed = JSON.parse(json);
    expect(parsed.schema).toBe('orchestra-observatory/1.0');
    expect(parsed.truncated).toBe(true);
    expect(parsed.sampleCount).toBeLessThan(150);
  });
});

describe('createObservatoryController & Svelte 5 store reactivity', () => {
  it('handles pause/resume, tabHidden gating, bounded ring growth, and frame probe state', () => {
    const ctrl = createObservatoryController({ ringCapacity: 3 });
    const seen: number[] = [];
    const unsubscribe = ctrl.subscribe((s) => seen.push(s.ringLength));

    expect(ctrl.canPoll()).toBe(true);
    ctrl.setPaused(true);
    expect(ctrl.canPoll()).toBe(false);
    ctrl.togglePause();
    expect(ctrl.canPoll()).toBe(true);
    ctrl.setTabHidden(true);
    expect(ctrl.canPoll()).toBe(false);
    ctrl.setTabHidden(false);
    expect(ctrl.canPoll()).toBe(true);

    ctrl.recordSample(makeHw({ cpuUsagePct: 10 }), undefined, 't1');
    ctrl.recordSample(makeHw({ cpuUsagePct: 20 }), undefined, 't2');
    ctrl.recordSample(makeHw({ cpuUsagePct: 30 }), undefined, 't3');
    ctrl.recordSample(makeHw({ cpuUsagePct: 40 }), undefined, 't4');

    const state = ctrl.getState();
    expect(state.ringLength).toBe(3);
    expect(state.points.map((p) => p.label)).toEqual(['t2', 't3', 't4']);

    ctrl.startProbe();
    expect(ctrl.getState().probing).toBe(true);
    ctrl.setProbeTick(4);
    expect(ctrl.getState().probeTick).toBe(4);
    ctrl.completeProbe(
      makeFrameReport(2),
      normalizeProcessTelemetry({ rssMib: 300, pssMib: 210, children: [] })
    );
    expect(ctrl.getState().probing).toBe(false);
    expect(ctrl.getState().probeMemorySnapshot).toEqual({ rssMib: 300, pssMib: 210 });

    unsubscribe();
    ctrl.reset();
    expect(ctrl.getState().ringLength).toBe(0);
    expect(ctrl.getState().frameReport).toBeNull();
    expect(seen.length).toBeGreaterThan(0);
  });

  it('compiles observatory.svelte.ts with reactive $state signals for visiblePoints and findProcessMetric', async () => {
    const transformed = await transformWithEsbuild(observatoryStoreSource, 'observatory.svelte.ts', {
      loader: 'ts'
    });
    const compiled = compileModule(transformed.code, {
      filename: 'observatory.svelte.js',
      generate: 'client'
    });
    const js = compiled.js.code;

    expect(js).toMatch(/\$\.get\(\s*points\s*\)/);
    expect(js).toMatch(/\$\.get\(\s*range\s*\)/);
    expect(js).toMatch(/\$\.get\(\s*processTelemetry\s*\)/);
    expect(js).toMatch(/\$\.get\(\s*paused\s*\)/);
    expect(js).toMatch(/\$\.get\(\s*tabHidden\s*\)/);
  });
});
