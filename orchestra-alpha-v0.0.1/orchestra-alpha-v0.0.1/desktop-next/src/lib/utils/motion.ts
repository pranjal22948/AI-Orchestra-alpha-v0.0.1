// SPDX-License-Identifier: Apache-2.0
// AI Orchestra Omega Infinity — V17.1 Unified Physics Motion Engine & Adaptive Quality Governor
// Damped harmonic spring solver adapted from MIT-licensed spring physics conventions (react-spring / motion).

import type { GraphicsQuality } from './appearance';

export interface SpringConfig {
  stiffness: number;
  damping: number;
  mass: number;
  precision: number;
}

export interface SpringState {
  value: number;
  velocity: number;
  settled: boolean;
}

export const SPRING_PRESETS = {
  snappy: { stiffness: 420, damping: 32, mass: 1, precision: 0.005 },
  fluid: { stiffness: 260, damping: 26, mass: 1, precision: 0.005 },
  gentle: { stiffness: 170, damping: 24, mass: 1, precision: 0.005 },
  elastic: { stiffness: 320, damping: 18, mass: 1, precision: 0.005 },
  tabIndicator: { stiffness: 500, damping: 36, mass: 1, precision: 0.005 },
  drawer: { stiffness: 300, damping: 30, mass: 1, precision: 0.005 }
} as const satisfies Record<string, SpringConfig>;

/**
 * Advance an interruptible, reversible spring one timestep `dtSec` (clamped to <= 50ms for stability).
 */
export function stepSpring(
  state: SpringState,
  target: number,
  cfg: SpringConfig = SPRING_PRESETS.fluid,
  dtSec = 1 / 60
): SpringState {
  const dt = Math.min(Math.max(dtSec, 0.001), 0.05);
  const displacement = state.value - target;
  const springForce = -cfg.stiffness * displacement;
  const dampingForce = -cfg.damping * state.velocity;
  const accel = (springForce + dampingForce) / Math.max(cfg.mass, 0.01);

  const nextVel = state.velocity + accel * dt;
  const nextVal = state.value + nextVel * dt;
  const settled =
    Math.abs(nextVal - target) <= cfg.precision && Math.abs(nextVel) <= cfg.precision;

  return settled
    ? { value: target, velocity: 0, settled: true }
    : { value: nextVal, velocity: nextVel, settled: false };
}

export function staggerDelayMs(
  index: number,
  quality: GraphicsQuality,
  reducedMotion: boolean
): number {
  if (reducedMotion || quality === 'eco') return 0;
  const step = quality === 'ultra' ? 35 : 22;
  return Math.min(Math.max(0, index) * step, 280);
}

export interface FrameTimeStats {
  samples: number;
  p50Ms: number;
  p95Ms: number;
  p99Ms: number;
  droppedAt60Hz: number;
  droppedAt120Hz: number;
  longFramesOver50Ms: number;
}

export function computeFrameTimeStats(frameTimesMs: readonly number[]): FrameTimeStats {
  if (frameTimesMs.length === 0) {
    return {
      samples: 0,
      p50Ms: 0,
      p95Ms: 0,
      p99Ms: 0,
      droppedAt60Hz: 0,
      droppedAt120Hz: 0,
      longFramesOver50Ms: 0
    };
  }
  const sorted = [...frameTimesMs].sort((a, b) => a - b);
  const pct = (p: number) => sorted[Math.min(sorted.length - 1, Math.max(0, Math.floor(sorted.length * p) - 1))];
  return {
    samples: sorted.length,
    p50Ms: Number(pct(0.5).toFixed(2)),
    p95Ms: Number(pct(0.95).toFixed(2)),
    p99Ms: Number(pct(0.99).toFixed(2)),
    // Refresh-rate jitter tolerance (+25% above nominal 16.67ms / 8.33ms budget)
    // so ordinary 16.7ms-18ms intervals are never misclassified as dropped frames.
    droppedAt60Hz: sorted.filter((ms) => ms > 20.84).length,
    droppedAt120Hz: sorted.filter((ms) => ms > 10.42).length,
    longFramesOver50Ms: sorted.filter((ms) => ms > 50).length
  };
}

/**
 * Progressive shared-element / View Transitions wrapper.
 * Uses native `document.startViewTransition` where available (and not reduced-motion),
 * falling back cleanly and synchronously on WebKitGTK or reduced-motion environments.
 */
export function runViewTransition(updateDom: () => void, reducedMotion = false): void {
  if (
    !reducedMotion &&
    typeof document !== 'undefined' &&
    typeof (document as Document & { startViewTransition?: (cb: () => void) => unknown }).startViewTransition === 'function'
  ) {
    try {
      (document as Document & { startViewTransition: (cb: () => void) => unknown }).startViewTransition(updateDom);
      return;
    } catch {
      // fall back synchronously
    }
  }
  updateDom();
}

export interface QualitySignal {
  frameP95Ms: number;
  availableRamMib: number;
  onBattery: boolean;
  reducedMotion: boolean;
  manualOverride?: GraphicsQuality | null;
}

/**
 * Hysteresis-protected Adaptive Graphics Quality Governor.
 * Requires 3 consecutive stressed windows to downgrade, and 6 consecutive healthy windows to upgrade,
 * preventing rapid visual flapping while immediately honoring reduced-motion and manual overrides.
 */
export class AdaptiveQualityGovernor {
  private current: GraphicsQuality;
  private stressStreak = 0;
  private healthyStreak = 0;

  constructor(initial: GraphicsQuality = 'balanced') {
    this.current = initial;
  }

  get quality(): GraphicsQuality {
    return this.current;
  }

  evaluate(sig: QualitySignal): GraphicsQuality {
    if (sig.manualOverride) {
      this.current = sig.manualOverride;
      this.stressStreak = 0;
      this.healthyStreak = 0;
      return this.current;
    }
    if (sig.reducedMotion) {
      this.current = 'eco';
      this.stressStreak = 0;
      this.healthyStreak = 0;
      return this.current;
    }

    const stressed = sig.frameP95Ms > 22.0 || sig.availableRamMib < 4096 || (sig.onBattery && sig.frameP95Ms > 16.67);
    const healthy = sig.frameP95Ms <= 12.5 && sig.availableRamMib >= 6144 && !sig.onBattery;

    if (stressed) {
      this.stressStreak += 1;
      this.healthyStreak = 0;
      if (this.stressStreak >= 3) {
        if (this.current === 'ultra') this.current = 'balanced';
        else if (this.current === 'balanced') this.current = 'eco';
        this.stressStreak = 0;
      }
    } else if (healthy) {
      this.healthyStreak += 1;
      this.stressStreak = 0;
      if (this.healthyStreak >= 6) {
        if (this.current === 'eco') this.current = 'balanced';
        else if (this.current === 'balanced') this.current = 'ultra';
        this.healthyStreak = 0;
      }
    } else {
      this.stressStreak = 0;
      this.healthyStreak = 0;
    }
    return this.current;
  }
}

/**
 * V17.4 Coordinated Animation Scheduler:
 * Shares a single requestAnimationFrame loop across subscribers and automatically
 * stops completely when zero subscribers remain or the document is hidden.
 */
export class CoordinatedMotionScheduler {
  private subscribers = new Set<(now: number, dtSec: number) => void>();
  private rafId = 0;
  private lastTs = 0;

  subscribe(fn: (now: number, dtSec: number) => void): () => void {
    this.subscribers.add(fn);
    this.ensureRunning();
    return () => {
      this.subscribers.delete(fn);
      if (this.subscribers.size === 0 && this.rafId) {
        cancelAnimationFrame(this.rafId);
        this.rafId = 0;
      }
    };
  }

  get activeCount(): number {
    return this.subscribers.size;
  }

  private ensureRunning(): void {
    if (this.rafId || this.subscribers.size === 0 || typeof requestAnimationFrame !== 'function') {
      return;
    }
    this.lastTs = typeof performance !== 'undefined' ? performance.now() : Date.now();
    const tick = (now: number) => {
      this.rafId = 0;
      if (this.subscribers.size === 0) return;
      if (typeof document === 'undefined' || !document.hidden) {
        const dtSec = Math.min(0.05, Math.max(0.001, (now - this.lastTs) / 1000));
        this.lastTs = now;
        for (const fn of this.subscribers) {
          fn(now, dtSec);
        }
      }
      if (this.subscribers.size > 0) {
        this.rafId = requestAnimationFrame(tick);
      }
    };
    this.rafId = requestAnimationFrame(tick);
  }
}

export const sharedMotionScheduler = new CoordinatedMotionScheduler();

export interface VirtualWindow {
  start: number;
  end: number;
  topPadPx: number;
  bottomPadPx: number;
  virtualized: boolean;
}

/**
 * Genuine viewport-tracked scroll virtualizer for long conversations (2,000–10,000+ messages).
 * Keeps rendered DOM nodes bounded to the visible viewport + overscan while preserving exact
 * scroll range from message #1 to message #N.
 */
export function computeVirtualWindow(
  totalCount: number,
  scrollTop: number,
  viewportHeight: number,
  estimatedItemHeight = 108,
  overscan = 10
): VirtualWindow {
  if (totalCount <= 80) {
    return { start: 0, end: totalCount, topPadPx: 0, bottomPadPx: 0, virtualized: false };
  }
  const safeRow = Math.max(32, estimatedItemHeight);
  const safeView = Math.max(240, viewportHeight);
  const firstVisible = Math.floor(Math.max(0, scrollTop) / safeRow);
  const visibleCount = Math.ceil(safeView / safeRow);
  const start = Math.max(0, firstVisible - overscan);
  const end = Math.min(totalCount, firstVisible + visibleCount + overscan);
  return {
    start,
    end,
    topPadPx: start * safeRow,
    bottomPadPx: Math.max(0, (totalCount - end) * safeRow),
    virtualized: true
  };
}
