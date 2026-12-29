// SPDX-License-Identifier: Apache-2.0
// Pure TypeScript telemetry normalization, bounded sampling, health evaluation,
// and export serialization for the Desktop Observatory workspace.

import type { HardwareSummary, ProcessChildTelemetry } from '../types/orchestra';
import {
  BoundedRingBuffer,
  type WorkloadFrameReport
} from './frame-probe';

export { BoundedRingBuffer };

export type ObservatoryRange = '30s' | '1m' | '5m';
export type ObservatoryWorkloadMode = 'idle' | 'interactive';
export type HealthSeverity = 'ok' | 'warning' | 'critical' | 'unknown';

export const OBSERVATORY_RING_CAPACITY = 150;
export const OBSERVATORY_MAX_EXPORT_BYTES = 256 * 1024;
export const OBSERVATORY_RAM_FLOOR_MIB = 4096;
export const OBSERVATORY_RAM_WARNING_MIB = 5120;
export const OBSERVATORY_SWAP_WARNING_GIB = 6;
export const OBSERVATORY_SWAP_CRITICAL_GIB = 10;
export const OBSERVATORY_THERMAL_WARNING_C = 80;
export const OBSERVATORY_THERMAL_CRITICAL_C = 90;
export const OBSERVATORY_MISSED_FRAMES_WARNING = 3;
export const OBSERVATORY_MISSED_FRAMES_CRITICAL = 12;

export const OBSERVATORY_RANGE_POINTS: Record<ObservatoryRange, number> = {
  '30s': 15,
  '1m': 30,
  '5m': 150
};

export interface ProcessTelemetryView {
  available: boolean;
  rootPid: number | null;
  processCount: number | null;
  rssMib: number | null;
  pssMib: number | null;
  children: ProcessChildTelemetry[];
  note: string;
}

export interface ObservatoryLiveSnapshot {
  available: boolean;
  loading: boolean;
  sandboxAvailable: boolean | null;
  sandboxVersion: string | null;
  basaltAvailable: boolean | null;
  basaltHardwareVerified: boolean | null;
  cpuDetected: boolean | null;
  vulkanDetected: boolean | null;
  npuDetected: boolean | null;
  cudaDetected: boolean | null;
  unavailableMetrics: string[];
  note: string;
}

export function createUnavailableObservatoryLive(
  note = 'Unavailable (requires native Tauri IPC get_observatory_live)'
): ObservatoryLiveSnapshot {
  return {
    available: false,
    loading: false,
    sandboxAvailable: null,
    sandboxVersion: null,
    basaltAvailable: null,
    basaltHardwareVerified: null,
    cpuDetected: null,
    vulkanDetected: null,
    npuDetected: null,
    cudaDetected: null,
    unavailableMetrics: [
      'dflash2_acceptance_rate',
      'gpu_wattage_watts',
      'cpu_package_power_watts',
      'npu_utilization_pct'
    ],
    note
  };
}

export function normalizeObservatoryLive(
  raw: Record<string, unknown> | null | undefined
): ObservatoryLiveSnapshot {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) {
    return createUnavailableObservatoryLive('Unavailable (malformed get_observatory_live payload)');
  }
  const adapters = (raw.adapters && typeof raw.adapters === 'object' ? raw.adapters : {}) as Record<string, unknown>;
  const sandbox = (raw.sandbox && typeof raw.sandbox === 'object' ? raw.sandbox : {}) as Record<string, unknown>;
  const basalt = (adapters.basalt_adapter && typeof adapters.basalt_adapter === 'object' ? adapters.basalt_adapter : {}) as Record<string, unknown>;
  const basaltProfiles = (adapters.basalt_profiles && typeof adapters.basalt_profiles === 'object' ? adapters.basalt_profiles : {}) as Record<string, unknown>;
  const hetero = (adapters.heterogeneous && typeof adapters.heterogeneous === 'object' ? adapters.heterogeneous : {}) as Record<string, unknown>;
  const flag = (obj: unknown, key: string): boolean | null => {
    if (!obj || typeof obj !== 'object') return null;
    const v = (obj as Record<string, unknown>)[key];
    return typeof v === 'boolean' ? v : null;
  };
  const unavailableMetrics = [
    'dflash2_acceptance_rate',
    'gpu_wattage_watts',
    'cpu_package_power_watts',
    'npu_utilization_pct'
  ];
  if (flag(basaltProfiles, 'hardware_verified') !== true) {
    unavailableMetrics.push('basalt_kv_cache_consumption', 'basalt_prefill_decode_tps');
  }
  return {
    available: true,
    loading: false,
    sandboxAvailable: typeof sandbox.available === 'boolean' ? sandbox.available : null,
    sandboxVersion: typeof sandbox.version === 'string' ? sandbox.version : null,
    basaltAvailable: typeof basalt.available === 'boolean' ? basalt.available : null,
    basaltHardwareVerified: flag(basaltProfiles, 'hardware_verified'),
    cpuDetected: flag(hetero.cpu, 'detected'),
    vulkanDetected: flag(hetero.vulkan, 'detected'),
    npuDetected: flag(hetero.npu, 'detected'),
    cudaDetected: flag(hetero.cuda, 'detected'),
    unavailableMetrics,
    note: 'Live via Tauri IPC get_observatory_live'
  };
}

export interface TelemetryPoint {
  label: string;
  cpu: number | null;
  ram: number | null;
  swap: number | null;
}

export interface ProbeMemorySnapshot {
  rssMib: number | null;
  pssMib: number | null;
}

export interface ObservatoryHealthSignal {
  id: 'ram_floor' | 'swap' | 'thermal' | 'missed_frames';
  status: HealthSeverity;
  value: number | null;
  unit: string;
  threshold: string;
  message: string;
}

export interface ObservatoryHealthReport {
  overall: HealthSeverity;
  ramFloorViolated: boolean;
  ramFloorMib: number;
  alerts: string[];
  signals: {
    ramFloor: ObservatoryHealthSignal;
    swap: ObservatoryHealthSignal;
    thermal: ObservatoryHealthSignal;
    missedFrames: ObservatoryHealthSignal;
  };
}

export interface ObservatoryExportPayload {
  schema: 'orchestra-observatory/1.0';
  exportedAt: string;
  measured: boolean;
  range: ObservatoryRange;
  ringCapacity: number;
  sampleCount: number;
  truncated: boolean;
  labels: string[];
  cpuUsedPct: Array<number | null>;
  ramUsedPct: Array<number | null>;
  swapUsedGib: Array<number | null>;
  processTelemetry: ProcessTelemetryView;
  frameProbe: WorkloadFrameReport | null;
  health: ObservatoryHealthReport;
}

export interface ObservatoryState {
  paused: boolean;
  tabHidden: boolean;
  range: ObservatoryRange;
  workloadMode: ObservatoryWorkloadMode;
  points: TelemetryPoint[];
  ringLength: number;
  ringCapacity: number;
  processTelemetry: ProcessTelemetryView;
  probing: boolean;
  probeTick: number;
  frameReport: WorkloadFrameReport | null;
  probeMemorySnapshot: ProbeMemorySnapshot | null;
  health: ObservatoryHealthReport;
}

export interface ObservatoryControllerOptions {
  ringCapacity?: number;
  initialRange?: ObservatoryRange;
  initialWorkloadMode?: ObservatoryWorkloadMode;
  initialTabHidden?: boolean;
  initialProcessNote?: string;
}

function toNullableFiniteNumber(value: unknown): number | null {
  return typeof value === 'number' && Number.isFinite(value) ? value : null;
}

function toNullableNonNegativeInt(value: unknown): number | null {
  if (typeof value !== 'number' || !Number.isFinite(value) || value < 0) return null;
  return Math.trunc(value);
}

export function createUnavailableProcessTelemetry(
  note = 'Checking process-tree telemetry...'
): ProcessTelemetryView {
  return {
    available: false,
    rootPid: null,
    processCount: null,
    rssMib: null,
    pssMib: null,
    children: [],
    note
  };
}

/**
 * Normalize raw IPC process telemetry accepting camelCase or snake_case fields.
 * Strictly preserves `null` for missing or non-finite values without fabrication.
 */
export function normalizeProcessTelemetry(
  raw: Record<string, unknown> | null | undefined,
  note = 'Measured via /proc/<pid>/smaps_rollup & statm'
): ProcessTelemetryView {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) {
    return createUnavailableProcessTelemetry('Unavailable (malformed telemetry payload)');
  }

  const rawChildren = Array.isArray(raw.children) ? raw.children : [];
  const children: ProcessChildTelemetry[] = rawChildren
    .filter((entry): entry is Record<string, unknown> =>
      Boolean(entry && typeof entry === 'object' && !Array.isArray(entry))
    )
    .map((child) => {
      const pidNum = toNullableNonNegativeInt(child.pid);
      const nameStr =
        typeof child.name === 'string' && child.name.trim().length > 0
          ? child.name.trim()
          : 'unknown';
      return {
        pid: pidNum ?? 0,
        name: nameStr,
        rssMib: toNullableFiniteNumber(child.rssMib ?? child.rss_mib),
        pssMib: toNullableFiniteNumber(child.pssMib ?? child.pss_mib)
      };
    });

  return {
    available: true,
    rootPid: toNullableNonNegativeInt(raw.rootPid ?? raw.root_pid),
    processCount: toNullableNonNegativeInt(raw.processCount ?? raw.process_count),
    rssMib: toNullableFiniteNumber(raw.rssMib ?? raw.rss_mib),
    pssMib: toNullableFiniteNumber(raw.pssMib ?? raw.pss_mib),
    children,
    note
  };
}

/**
 * Case-insensitive substring lookup for a child process metric.
 */
export function findProcessMetric(
  telemetry: Pick<ProcessTelemetryView, 'children'> | readonly ProcessChildTelemetry[],
  keyword: string
): ProcessChildTelemetry | null {
  if (!keyword || !keyword.trim()) return null;
  const lower = keyword.trim().toLowerCase();
  const list: readonly ProcessChildTelemetry[] =
    'children' in telemetry ? telemetry.children : telemetry;
  return list.find((c) => c.name.toLowerCase().includes(lower)) ?? null;
}

export function getWindowMaxPoints(range: ObservatoryRange): number {
  return OBSERVATORY_RANGE_POINTS[range] ?? OBSERVATORY_RANGE_POINTS['1m'];
}

export function sliceTelemetryWindow<T>(points: readonly T[], range: ObservatoryRange): T[] {
  const limit = getWindowMaxPoints(range);
  if (limit <= 0) return [];
  return points.slice(-limit);
}

/**
 * Convert a HardwareSummary into a single TelemetryPoint without fabricating metrics.
 * When `measured` is false, RAM/Swap/CPU values remain `null` if unavailable.
 */
export function buildTelemetryPoint(
  hw: HardwareSummary,
  label: string
): TelemetryPoint {
  const cpu = toNullableFiniteNumber(hw.cpuUsagePct);
  if (!hw.measured) {
    return {
      label,
      cpu,
      ram: null,
      swap: null
    };
  }
  const totalRam = toNullableFiniteNumber(hw.totalRamMib);
  const availRam = toNullableFiniteNumber(hw.availableRamMib);
  const swapMib = toNullableFiniteNumber(hw.swapUsedMib);

  const ram =
    totalRam !== null && totalRam > 0 && availRam !== null
      ? Number((((totalRam - availRam) / totalRam) * 100).toFixed(1))
      : null;
  const swap = swapMib !== null ? Number((swapMib / 1024).toFixed(2)) : null;

  return { label, cpu, ram, swap };
}

function worstSeverity(severities: readonly HealthSeverity[]): HealthSeverity {
  if (severities.includes('critical')) return 'critical';
  if (severities.includes('warning')) return 'warning';
  if (severities.includes('ok')) return 'ok';
  return 'unknown';
}

/**
 * Evaluate host health against the 4 GiB available RAM floor, swap usage,
 * thermal reading, and frame-probe missed frames. Missing or unmeasured
 * telemetry produces `unknown` instead of fabricated alerts.
 */
export function evaluateObservatoryHealth(
  hw: HardwareSummary | null | undefined,
  frameReport: WorkloadFrameReport | null | undefined,
  ramFloorMib = OBSERVATORY_RAM_FLOOR_MIB
): ObservatoryHealthReport {
  const alerts: string[] = [];

  // 1. RAM floor signal (4 GiB default)
  let ramFloor: ObservatoryHealthSignal;
  const availRam = hw && hw.measured ? toNullableFiniteNumber(hw.availableRamMib) : null;
  if (availRam === null) {
    ramFloor = {
      id: 'ram_floor',
      status: 'unknown',
      value: null,
      unit: 'MiB',
      threshold: `>= ${ramFloorMib} MiB`,
      message: 'Available RAM unavailable (unmeasured)'
    };
  } else if (availRam < ramFloorMib) {
    const msg = `Available RAM ${availRam.toFixed(0)} MiB is below the ${(ramFloorMib / 1024).toFixed(1)} GiB safety floor`;
    alerts.push(msg);
    ramFloor = {
      id: 'ram_floor',
      status: 'critical',
      value: availRam,
      unit: 'MiB',
      threshold: `>= ${ramFloorMib} MiB`,
      message: msg
    };
  } else if (availRam < OBSERVATORY_RAM_WARNING_MIB) {
    const msg = `Available RAM ${availRam.toFixed(0)} MiB is approaching the ${(ramFloorMib / 1024).toFixed(1)} GiB floor`;
    alerts.push(msg);
    ramFloor = {
      id: 'ram_floor',
      status: 'warning',
      value: availRam,
      unit: 'MiB',
      threshold: `>= ${OBSERVATORY_RAM_WARNING_MIB} MiB`,
      message: msg
    };
  } else {
    ramFloor = {
      id: 'ram_floor',
      status: 'ok',
      value: availRam,
      unit: 'MiB',
      threshold: `>= ${ramFloorMib} MiB`,
      message: `Available RAM ${availRam.toFixed(0)} MiB meets floor`
    };
  }

  // 2. Swap signal
  let swap: ObservatoryHealthSignal;
  const swapMib = hw && hw.measured ? toNullableFiniteNumber(hw.swapUsedMib) : null;
  if (swapMib === null) {
    swap = {
      id: 'swap',
      status: 'unknown',
      value: null,
      unit: 'GiB',
      threshold: `< ${OBSERVATORY_SWAP_WARNING_GIB} GiB`,
      message: 'Swap usage unavailable (unmeasured)'
    };
  } else {
    const swapGib = Number((swapMib / 1024).toFixed(2));
    if (swapGib >= OBSERVATORY_SWAP_CRITICAL_GIB) {
      const msg = `Swap usage critical (${swapGib.toFixed(2)} GiB)`;
      alerts.push(msg);
      swap = {
        id: 'swap',
        status: 'critical',
        value: swapGib,
        unit: 'GiB',
        threshold: `< ${OBSERVATORY_SWAP_CRITICAL_GIB} GiB`,
        message: msg
      };
    } else if (swapGib >= OBSERVATORY_SWAP_WARNING_GIB) {
      const msg = `Swap usage elevated (${swapGib.toFixed(2)} GiB)`;
      alerts.push(msg);
      swap = {
        id: 'swap',
        status: 'warning',
        value: swapGib,
        unit: 'GiB',
        threshold: `< ${OBSERVATORY_SWAP_WARNING_GIB} GiB`,
        message: msg
      };
    } else {
      swap = {
        id: 'swap',
        status: 'ok',
        value: swapGib,
        unit: 'GiB',
        threshold: `< ${OBSERVATORY_SWAP_WARNING_GIB} GiB`,
        message: `Swap usage nominal (${swapGib.toFixed(2)} GiB)`
      };
    }
  }

  // 3. Thermal signal
  let thermal: ObservatoryHealthSignal;
  const tempC = hw ? toNullableFiniteNumber(hw.tempC) : null;
  if (tempC === null) {
    thermal = {
      id: 'thermal',
      status: 'unknown',
      value: null,
      unit: '°C',
      threshold: `< ${OBSERVATORY_THERMAL_WARNING_C}°C`,
      message: 'Thermal sensor unavailable'
    };
  } else if (tempC >= OBSERVATORY_THERMAL_CRITICAL_C) {
    const msg = `Thermal critical (${tempC.toFixed(1)}°C)`;
    alerts.push(msg);
    thermal = {
      id: 'thermal',
      status: 'critical',
      value: tempC,
      unit: '°C',
      threshold: `< ${OBSERVATORY_THERMAL_CRITICAL_C}°C`,
      message: msg
    };
  } else if (tempC >= OBSERVATORY_THERMAL_WARNING_C) {
    const msg = `Thermal elevated (${tempC.toFixed(1)}°C)`;
    alerts.push(msg);
    thermal = {
      id: 'thermal',
      status: 'warning',
      value: tempC,
      unit: '°C',
      threshold: `< ${OBSERVATORY_THERMAL_WARNING_C}°C`,
      message: msg
    };
  } else {
    thermal = {
      id: 'thermal',
      status: 'ok',
      value: tempC,
      unit: '°C',
      threshold: `< ${OBSERVATORY_THERMAL_WARNING_C}°C`,
      message: `Temperature nominal (${tempC.toFixed(1)}°C)`
    };
  }

  // 4. Frame probe missed frames signal
  let missedFrames: ObservatoryHealthSignal;
  const missed = frameReport ? toNullableNonNegativeInt(frameReport.estimatedMissed) : null;
  if (missed === null) {
    missedFrames = {
      id: 'missed_frames',
      status: 'unknown',
      value: null,
      unit: 'frames',
      threshold: `< ${OBSERVATORY_MISSED_FRAMES_WARNING} frames`,
      message: 'No frame probe run yet'
    };
  } else if (missed >= OBSERVATORY_MISSED_FRAMES_CRITICAL) {
    const msg = `Frame probe detected ${missed} estimated missed frames`;
    alerts.push(msg);
    missedFrames = {
      id: 'missed_frames',
      status: 'critical',
      value: missed,
      unit: 'frames',
      threshold: `< ${OBSERVATORY_MISSED_FRAMES_CRITICAL} frames`,
      message: msg
    };
  } else if (missed >= OBSERVATORY_MISSED_FRAMES_WARNING) {
    const msg = `Frame probe detected ${missed} estimated missed frames`;
    alerts.push(msg);
    missedFrames = {
      id: 'missed_frames',
      status: 'warning',
      value: missed,
      unit: 'frames',
      threshold: `< ${OBSERVATORY_MISSED_FRAMES_WARNING} frames`,
      message: msg
    };
  } else {
    missedFrames = {
      id: 'missed_frames',
      status: 'ok',
      value: missed,
      unit: 'frames',
      threshold: `< ${OBSERVATORY_MISSED_FRAMES_WARNING} frames`,
      message: `Frame probe clean (${missed} est. missed)`
    };
  }

  return {
    overall: worstSeverity([ramFloor.status, swap.status, thermal.status, missedFrames.status]),
    ramFloorViolated: ramFloor.status === 'critical',
    ramFloorMib,
    alerts,
    signals: {
      ramFloor,
      swap,
      thermal,
      missedFrames
    }
  };
}

export interface BuildExportInput {
  exportedAt?: string;
  measured: boolean;
  range: ObservatoryRange;
  ringCapacity: number;
  points: readonly TelemetryPoint[];
  processTelemetry: ProcessTelemetryView;
  frameProbe: WorkloadFrameReport | null;
  health: ObservatoryHealthReport;
  truncated?: boolean;
}

export function buildTelemetryExportPayload(input: BuildExportInput): ObservatoryExportPayload {
  const windowed = sliceTelemetryWindow(input.points, input.range);
  return {
    schema: 'orchestra-observatory/1.0',
    exportedAt: input.exportedAt ?? new Date().toISOString(),
    measured: Boolean(input.measured),
    range: input.range,
    ringCapacity: input.ringCapacity,
    sampleCount: windowed.length,
    truncated: Boolean(input.truncated),
    labels: windowed.map((p) => p.label),
    cpuUsedPct: windowed.map((p) => p.cpu),
    ramUsedPct: windowed.map((p) => p.ram),
    swapUsedGib: windowed.map((p) => p.swap),
    processTelemetry: input.processTelemetry,
    frameProbe: input.frameProbe,
    health: input.health
  };
}

function utf8ByteLength(text: string): number {
  if (typeof TextEncoder !== 'undefined') {
    return new TextEncoder().encode(text).length;
  }
  return text.length;
}

/**
 * Serialize telemetry export payload to bounded JSON.
 * If the serialized output exceeds `maxBytes`, oldest telemetry samples are
 * dropped iteratively and `truncated` is set to true.
 */
export function serializeTelemetryExport(
  input: BuildExportInput,
  maxBytes = OBSERVATORY_MAX_EXPORT_BYTES
): string {
  const safeMax = Number.isFinite(maxBytes) && maxBytes > 0 ? maxBytes : OBSERVATORY_MAX_EXPORT_BYTES;
  let candidatePoints = sliceTelemetryWindow(input.points, input.range);
  let truncated = Boolean(input.truncated);

  let payload = buildTelemetryExportPayload({
    ...input,
    points: candidatePoints,
    truncated
  });
  let serialized = JSON.stringify(payload, null, 2);

  while (utf8ByteLength(serialized) > safeMax && candidatePoints.length > 0) {
    truncated = true;
    const dropCount = Math.max(1, Math.ceil(candidatePoints.length * 0.25));
    candidatePoints = candidatePoints.slice(dropCount);
    payload = buildTelemetryExportPayload({
      ...input,
      points: candidatePoints,
      truncated
    });
    serialized = JSON.stringify(payload, null, 2);
  }

  return serialized;
}

export function createObservatoryController(options: ObservatoryControllerOptions = {}) {
  const ringCapacity =
    options.ringCapacity && Number.isInteger(options.ringCapacity) && options.ringCapacity > 0
      ? options.ringCapacity
      : OBSERVATORY_RING_CAPACITY;

  const ring = new BoundedRingBuffer<TelemetryPoint>(ringCapacity);
  const listeners = new Set<(state: ObservatoryState) => void>();

  let paused = false;
  let tabHidden = Boolean(options.initialTabHidden);
  let range: ObservatoryRange = options.initialRange ?? '1m';
  let workloadMode: ObservatoryWorkloadMode = options.initialWorkloadMode ?? 'interactive';
  let processTelemetry: ProcessTelemetryView = createUnavailableProcessTelemetry(
    options.initialProcessNote
  );
  let probing = false;
  let probeTick = 0;
  let frameReport: WorkloadFrameReport | null = null;
  let probeMemorySnapshot: ProbeMemorySnapshot | null = null;
  let lastHardware: HardwareSummary | null = null;

  function buildState(): ObservatoryState {
    return {
      paused,
      tabHidden,
      range,
      workloadMode,
      points: ring.items(),
      ringLength: ring.length,
      ringCapacity,
      processTelemetry,
      probing,
      probeTick,
      frameReport,
      probeMemorySnapshot,
      health: evaluateObservatoryHealth(lastHardware, frameReport)
    };
  }

  function emit() {
    const snapshot = buildState();
    for (const listener of listeners) {
      listener(snapshot);
    }
  }

  return {
    get ringCapacity() {
      return ringCapacity;
    },
    getState: buildState,
    subscribe(listener: (state: ObservatoryState) => void): () => void {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    canPoll(): boolean {
      return !paused && !tabHidden;
    },
    setPaused(next: boolean): void {
      if (paused === next) return;
      paused = next;
      emit();
    },
    togglePause(): boolean {
      paused = !paused;
      emit();
      return paused;
    },
    setTabHidden(next: boolean): void {
      if (tabHidden === next) return;
      tabHidden = next;
      emit();
    },
    setRange(next: ObservatoryRange): void {
      if (range === next) return;
      range = next;
      emit();
    },
    setWorkloadMode(next: ObservatoryWorkloadMode): void {
      if (workloadMode === next) return;
      workloadMode = next;
      emit();
    },
    recordSample(hw: HardwareSummary, proc?: ProcessTelemetryView, label?: string): TelemetryPoint {
      lastHardware = hw;
      if (proc) {
        processTelemetry = proc;
      }
      const point = buildTelemetryPoint(hw, label ?? new Date().toLocaleTimeString());
      ring.push(point);
      emit();
      return point;
    },
    setProcessTelemetry(proc: ProcessTelemetryView): void {
      processTelemetry = proc;
      emit();
    },
    findProcessMetric(keyword: string): ProcessChildTelemetry | null {
      return findProcessMetric(processTelemetry, keyword);
    },
    startProbe(): void {
      probing = true;
      probeTick = 0;
      emit();
    },
    setProbeTick(tick: number): void {
      probeTick = tick;
      emit();
    },
    completeProbe(report: WorkloadFrameReport, proc?: ProcessTelemetryView): void {
      frameReport = report;
      if (proc) {
        processTelemetry = proc;
        probeMemorySnapshot = {
          rssMib: proc.rssMib,
          pssMib: proc.pssMib
        };
      }
      probing = false;
      emit();
    },
    finishProbe(): void {
      probing = false;
      emit();
    },
    exportPayload(measured: boolean, exportedAt?: string): ObservatoryExportPayload {
      return buildTelemetryExportPayload({
        exportedAt,
        measured,
        range,
        ringCapacity,
        points: ring.items(),
        processTelemetry,
        frameProbe: frameReport,
        health: evaluateObservatoryHealth(lastHardware, frameReport)
      });
    },
    serializeExport(
      measured: boolean,
      maxBytes = OBSERVATORY_MAX_EXPORT_BYTES,
      exportedAt?: string
    ): string {
      return serializeTelemetryExport(
        {
          exportedAt,
          measured,
          range,
          ringCapacity,
          points: ring.items(),
          processTelemetry,
          frameProbe: frameReport,
          health: evaluateObservatoryHealth(lastHardware, frameReport)
        },
        maxBytes
      );
    },
    reset(): void {
      paused = false;
      range = options.initialRange ?? '1m';
      workloadMode = options.initialWorkloadMode ?? 'interactive';
      ring.clear();
      processTelemetry = createUnavailableProcessTelemetry(options.initialProcessNote);
      probing = false;
      probeTick = 0;
      frameReport = null;
      probeMemorySnapshot = null;
      lastHardware = null;
      emit();
    }
  };
}
