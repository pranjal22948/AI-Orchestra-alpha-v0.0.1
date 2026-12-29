// SPDX-License-Identifier: Apache-2.0
import { describe, expect, it } from 'vitest';
import {
  createUnavailableObservatoryLive,
  normalizeObservatoryLive
} from '../src/lib/utils/observatory-controller';

describe('observatory live runtime normalization (get_observatory_live)', () => {
  it('normalizes valid Tauri IPC payload without fabricating unavailable metrics', () => {
    const snap = normalizeObservatoryLive({
      sandbox: { available: true, version: 'bubblewrap 0.13.1' },
      adapters: {
        basalt_adapter: { available: false, backend: 'basalt' },
        basalt_profiles: { hardware_verified: false },
        heterogeneous: {
          cpu: { detected: true },
          vulkan: { detected: true },
          npu: { detected: false },
          cuda: { detected: false }
        }
      }
    });
    expect(snap.available).toBe(true);
    expect(snap.sandboxAvailable).toBe(true);
    expect(snap.sandboxVersion).toBe('bubblewrap 0.13.1');
    expect(snap.basaltHardwareVerified).toBe(false);
    expect(snap.vulkanDetected).toBe(true);
    expect(snap.npuDetected).toBe(false);
    expect(snap.unavailableMetrics).toContain('basalt_kv_cache_consumption');
    expect(snap.unavailableMetrics).toContain('gpu_wattage_watts');
  });

  it('degrades honestly on malformed or unavailable payloads', () => {
    const fallback = createUnavailableObservatoryLive('browser preview');
    expect(fallback.available).toBe(false);
    expect(fallback.sandboxAvailable).toBeNull();
    const malformed = normalizeObservatoryLive(null);
    expect(malformed.available).toBe(false);
    expect(malformed.note).toContain('malformed');
  });
});
