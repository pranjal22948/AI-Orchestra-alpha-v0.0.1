import { describe, expect, it } from 'vitest';
import {
  AdaptiveQualityGovernor,
  SPRING_PRESETS,
  computeFrameTimeStats,
  staggerDelayMs,
  stepSpring
} from '../src/lib/utils/motion';

describe('V17.1 Unified Physics Motion Engine & Hysteresis Quality Governor', () => {
  it('converges interruptible spring smoothly to target and reverses cleanly', () => {
    let s = { value: 0, velocity: 0, settled: false };
    for (let i = 0; i < 120 && !s.settled; i++) {
      s = stepSpring(s, 1.0, SPRING_PRESETS.snappy, 1 / 60);
    }
    expect(s.settled).toBe(true);
    expect(s.value).toBe(1.0);

    // Interrupt mid-flight and reverse to 0
    let rev = { value: 0.4, velocity: 3.0, settled: false };
    for (let i = 0; i < 180 && !rev.settled; i++) {
      rev = stepSpring(rev, 0.0, SPRING_PRESETS.fluid, 1 / 60);
    }
    expect(rev.settled).toBe(true);
    expect(rev.value).toBe(0.0);
  });

  it('computes accurate p50/p95/p99 and applies 25% refresh-rate tolerance so 16.7ms is NOT dropped', () => {
    const steady60 = [16.5, 16.6, 16.7, 16.8, 16.7, 16.9, 16.6, 16.7];
    const steadyStats = computeFrameTimeStats(steady60);
    expect(steadyStats.droppedAt60Hz).toBe(0);
    expect(steadyStats.longFramesOver50Ms).toBe(0);

    const mixed = [6.2, 7.1, 8.0, 9.4, 10.1, 11.5, 16.7, 17.5, 25.0, 52.0];
    const stats = computeFrameTimeStats(mixed);
    expect(stats.samples).toBe(10);
    expect(stats.droppedAt60Hz).toBe(2); // 25.0ms and 52.0ms only
    expect(stats.droppedAt120Hz).toBe(5); // >10.42ms
    expect(stats.longFramesOver50Ms).toBe(1);
    expect(stats.p95Ms).toBeGreaterThanOrEqual(25.0);
  });

  it('prevents quality flapping via hysteresis and respects manual overrides & reduced motion', () => {
    const gov = new AdaptiveQualityGovernor('ultra');
    // Single stressed frame must NOT downgrade immediately
    expect(gov.evaluate({ frameP95Ms: 28, availableRamMib: 8192, onBattery: false, reducedMotion: false })).toBe('ultra');
    expect(gov.evaluate({ frameP95Ms: 28, availableRamMib: 8192, onBattery: false, reducedMotion: false })).toBe('ultra');
    // 3rd consecutive stressed window downgrades ultra -> balanced
    expect(gov.evaluate({ frameP95Ms: 28, availableRamMib: 8192, onBattery: false, reducedMotion: false })).toBe('balanced');

    // Reduced motion immediately forces eco
    expect(gov.evaluate({ frameP95Ms: 6, availableRamMib: 8192, onBattery: false, reducedMotion: true })).toBe('eco');

    // Manual override wins unconditionally
    expect(gov.evaluate({ frameP95Ms: 30, availableRamMib: 2048, onBattery: true, reducedMotion: true, manualOverride: 'ultra' })).toBe('ultra');
    expect(staggerDelayMs(3, 'eco', false)).toBe(0);
    expect(staggerDelayMs(3, 'balanced', false)).toBe(66);
  });
});
