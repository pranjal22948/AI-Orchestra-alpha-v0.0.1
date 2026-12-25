import { describe, expect, it } from 'vitest';
import { measureFrames, summarizeFrameSamples } from '../src/lib/utils/frame-probe';

describe('frame-probe', () => {
  it('computes median, p95, p99, and estimated missed frames at 60Hz', () => {
    const report = summarizeFrameSamples([16.5, 16.6, 16.7, 16.8, 33.4, 16.6, 16.5, 50.1], 60);
    expect(report.median).toBe(16.6);
    expect(report.p95).toBe(50.1);
    expect(report.p99).toBe(50.1);
    // 33.4ms ~= 2 frames (1 missed), 50.1ms ~= 3 frames (2 missed)
    expect(report.estimatedMissed).toBe(3);
  });

  it('handles empty samples cleanly', () => {
    const report = summarizeFrameSamples([], 60);
    expect(report.median).toBeNull();
    expect(report.p95).toBeNull();
    expect(report.p99).toBeNull();
    expect(report.estimatedMissed).toBe(0);
  });

  it('rejects out-of-bounds duration or refresh rate', () => {
    expect(() => measureFrames(0, 60)).toThrow();
    expect(() => measureFrames(60000, 60)).toThrow();
    expect(() => measureFrames(1000, 0)).toThrow();
    expect(() => summarizeFrameSamples([16.6], -1)).toThrow();
  });
});
