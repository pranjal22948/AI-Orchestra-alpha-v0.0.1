import { describe, expect, it } from 'vitest';
import { JARVIS_PRESETS, JARVIS_PRESET_LIST } from '../src/lib/utils/jarvis-presets';
import { CoordinatedMotionScheduler, computeVirtualWindow } from '../src/lib/utils/motion';
import { detectGraphicsCapabilities, hexToVec3 } from '../src/lib/utils/graphics-engine';

describe('V17.5 Cinematic JARVIS, Coordinated Motion, Virtualization & GPU Engine', () => {
  it('provides all 10 distinct JARVIS visual personalities with valid colors', () => {
    expect(JARVIS_PRESET_LIST.length).toBe(10);
    expect(JARVIS_PRESETS['cinematic-jarvis'].ringCount).toBeGreaterThanOrEqual(3);
    expect(JARVIS_PRESETS['neural-sphere'].connectNodes).toBe(true);
    expect(JARVIS_PRESETS['minimal-voice'].nodeCount).toBe(0);
    for (const p of JARVIS_PRESET_LIST) {
      expect(p.primary).toMatch(/^#[0-9a-fA-F]{6}$/);
      expect(p.secondary).toMatch(/^#[0-9a-fA-F]{6}$/);
    }
  });

  it('tracks coordinated animation subscribers cleanly and unsubscribes to zero', () => {
    const sched = new CoordinatedMotionScheduler();
    expect(sched.activeCount).toBe(0);
    const unsubA = sched.subscribe(() => {});
    const unsubB = sched.subscribe(() => {});
    expect(sched.activeCount).toBe(2);
    unsubA();
    expect(sched.activeCount).toBe(1);
    unsubB();
    expect(sched.activeCount).toBe(0);
  });

  it('virtualizes 2,000 and 10,000-message conversations into bounded DOM windows', () => {
    const small = computeVirtualWindow(40, 0, 720);
    expect(small.virtualized).toBe(false);
    expect(small.end - small.start).toBe(40);

    const mid2k = computeVirtualWindow(2000, 108000, 720, 108, 10);
    expect(mid2k.virtualized).toBe(true);
    expect(mid2k.end - mid2k.start).toBeLessThanOrEqual(35);
    expect(mid2k.topPadPx).toBeGreaterThan(0);
    expect(mid2k.bottomPadPx).toBeGreaterThan(0);

    const tail10k = computeVirtualWindow(10000, 10000 * 108, 720, 108, 10);
    expect(tail10k.virtualized).toBe(true);
    expect(tail10k.end).toBe(10000);
    expect(tail10k.end - tail10k.start).toBeLessThanOrEqual(35);
  });

  it('probes graphics capabilities safely and converts hex colors to normalized RGB vec3', () => {
    const caps = detectGraphicsCapabilities();
    expect(typeof caps.hardwareAccelerated).toBe('boolean');
    expect(typeof caps.renderer).toBe('string');
    const [r, g, b] = hexToVec3('#38bdf8');
    expect(r).toBeCloseTo(56 / 255, 3);
    expect(g).toBeCloseTo(189 / 255, 3);
    expect(b).toBeCloseTo(248 / 255, 3);
  });
});
