// SPDX-License-Identifier: Apache-2.0
// Svelte 5 reactive store wrapper over ObservatoryController (observatory-controller.ts).

import type { HardwareSummary, ProcessChildTelemetry } from '../types/orchestra';
import type { WorkloadFrameReport } from '../utils/frame-probe';
import {
  createObservatoryController,
  findProcessMetric as findProcessMetricInTelemetry,
  OBSERVATORY_MAX_EXPORT_BYTES,
  sliceTelemetryWindow,
  type ObservatoryControllerOptions,
  type ObservatoryHealthReport,
  type ObservatoryRange,
  type ObservatoryWorkloadMode,
  type ProbeMemorySnapshot,
  type ProcessTelemetryView,
  type TelemetryPoint
} from '../utils/observatory-controller';

export function createObservatoryStore(options: ObservatoryControllerOptions = {}) {
  const controller = createObservatoryController(options);
  const initial = controller.getState();

  let paused = $state<boolean>(initial.paused);
  let tabHidden = $state<boolean>(initial.tabHidden);
  let range = $state<ObservatoryRange>(initial.range);
  let workloadMode = $state<ObservatoryWorkloadMode>(initial.workloadMode);
  let points = $state<TelemetryPoint[]>(initial.points);
  let ringLength = $state<number>(initial.ringLength);
  let processTelemetry = $state<ProcessTelemetryView>(initial.processTelemetry);
  let probing = $state<boolean>(initial.probing);
  let probeTick = $state<number>(initial.probeTick);
  let frameReport = $state<WorkloadFrameReport | null>(initial.frameReport);
  let probeMemorySnapshot = $state<ProbeMemorySnapshot | null>(initial.probeMemorySnapshot);
  let health = $state<ObservatoryHealthReport>(initial.health);

  const visiblePoints = $derived(sliceTelemetryWindow(points, range));

  controller.subscribe((next) => {
    paused = next.paused;
    tabHidden = next.tabHidden;
    range = next.range;
    workloadMode = next.workloadMode;
    points = next.points;
    ringLength = next.ringLength;
    processTelemetry = next.processTelemetry;
    probing = next.probing;
    probeTick = next.probeTick;
    frameReport = next.frameReport;
    probeMemorySnapshot = next.probeMemorySnapshot;
    health = next.health;
  });

  return {
    get ringCapacity() {
      return controller.ringCapacity;
    },
    get ringLength() {
      return ringLength;
    },
    get paused() {
      return paused;
    },
    get tabHidden() {
      return tabHidden;
    },
    get canPoll() {
      return !paused && !tabHidden;
    },
    get range() {
      return range;
    },
    set range(next: ObservatoryRange) {
      controller.setRange(next);
    },
    get workloadMode() {
      return workloadMode;
    },
    set workloadMode(next: ObservatoryWorkloadMode) {
      controller.setWorkloadMode(next);
    },
    get points() {
      return points;
    },
    get visiblePoints() {
      return visiblePoints;
    },
    get processTelemetry() {
      return processTelemetry;
    },
    get probing() {
      return probing;
    },
    get probeTick() {
      return probeTick;
    },
    get frameReport() {
      return frameReport;
    },
    get probeMemorySnapshot() {
      return probeMemorySnapshot;
    },
    get health() {
      return health;
    },
    findProcessMetric(keyword: string): ProcessChildTelemetry | null {
      return findProcessMetricInTelemetry(processTelemetry, keyword);
    },
    setPaused(next: boolean) {
      controller.setPaused(next);
    },
    togglePause() {
      return controller.togglePause();
    },
    setTabHidden(next: boolean) {
      controller.setTabHidden(next);
    },
    setRange(next: ObservatoryRange) {
      controller.setRange(next);
    },
    setWorkloadMode(next: ObservatoryWorkloadMode) {
      controller.setWorkloadMode(next);
    },
    recordSample(hw: HardwareSummary, proc?: ProcessTelemetryView, label?: string) {
      return controller.recordSample(hw, proc, label);
    },
    setProcessTelemetry(proc: ProcessTelemetryView) {
      controller.setProcessTelemetry(proc);
    },
    startProbe() {
      controller.startProbe();
    },
    setProbeTick(tick: number) {
      controller.setProbeTick(tick);
    },
    completeProbe(report: WorkloadFrameReport, proc?: ProcessTelemetryView) {
      controller.completeProbe(report, proc);
    },
    finishProbe() {
      controller.finishProbe();
    },
    exportPayload(measured: boolean, exportedAt?: string) {
      return controller.exportPayload(measured, exportedAt);
    },
    serializeExport(
      measured: boolean,
      maxBytes = OBSERVATORY_MAX_EXPORT_BYTES,
      exportedAt?: string
    ) {
      return controller.serializeExport(measured, maxBytes, exportedAt);
    },
    reset() {
      controller.reset();
    }
  };
}

export const observatoryStore = createObservatoryStore({
  initialTabHidden: typeof document !== 'undefined' ? document.hidden : false
});
