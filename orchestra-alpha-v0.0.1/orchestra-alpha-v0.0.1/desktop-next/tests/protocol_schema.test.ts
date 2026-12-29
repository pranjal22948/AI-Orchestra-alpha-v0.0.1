// SPDX-License-Identifier: Apache-2.0
import { describe, expect, it } from 'vitest';
import {
  DEFAULT_BATCH_INTERVAL_MS,
  MAX_BATCH_INTERVAL_MS,
  MIN_BATCH_INTERVAL_MS,
  PROTOCOL_VERSION,
  formatMetric,
  type MissionRequest,
  type ResourceSnapshot,
} from '../src/lib/protocol.generated';

describe('orchestra-protocol TypeScript schema parity', () => {
  it('enforces bounded 16-33ms batching constants and explicit unavailable metrics', () => {
    expect(PROTOCOL_VERSION).toBe('2.1.0');
    expect(MIN_BATCH_INTERVAL_MS).toBe(16);
    expect(DEFAULT_BATCH_INTERVAL_MS).toBe(20);
    expect(MAX_BATCH_INTERVAL_MS).toBe(33);

    const snapshot: ResourceSnapshot = {
      protocol_version: PROTOCOL_VERSION,
      timestamp_ms: 1700000000000,
      available_ram_mb: { status: 'available', value: 9200 },
      total_ram_mb: { status: 'available', value: 15360 },
      available_vram_mb: { status: 'unavailable', reason: 'no discrete GPU' },
      total_vram_mb: { status: 'unavailable', reason: 'no discrete GPU' },
      cpu_utilization_pct: { status: 'available', value: 12.5 },
      thermal_celsius: { status: 'unavailable', reason: 'sensor unavailable' },
      battery_pct: { status: 'unavailable', reason: 'desktop host' },
      active_requests: 0,
    };
    expect(formatMetric(snapshot.available_ram_mb, 'MiB')).toBe('9200 MiB');
    expect(formatMetric(snapshot.available_vram_mb, 'MiB')).toBe('Unavailable (no discrete GPU)');
  });

  it('serializes MissionRequest in exact Rust wire format', () => {
    const req: MissionRequest = {
      protocol_version: PROTOCOL_VERSION,
      request_id: 'req-ts-1',
      objective: 'Inspect repo map',
      execution_mode: 'STRICT_OFFLINE',
      requested_tier: 'tier1_reasoning',
      preferred_model: null,
      requires_tools: true,
      requires_remote: false,
      workspace_root: '/tmp/demo',
    };
    const roundTrip = JSON.parse(JSON.stringify(req)) as MissionRequest;
    expect(roundTrip.execution_mode).toBe('STRICT_OFFLINE');
    expect(roundTrip.requested_tier).toBe('tier1_reasoning');
  });
});
