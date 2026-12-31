import { describe, expect, it } from 'vitest';
import { JARVIS_PRESETS, JARVIS_PRESET_LIST } from '../src/lib/utils/jarvis-presets';
import { CoordinatedMotionScheduler } from '../src/lib/utils/motion';

describe('V17.4 Cinematic JARVIS 10-Preset Visual System & Coordinated Motion', () => {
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
});
