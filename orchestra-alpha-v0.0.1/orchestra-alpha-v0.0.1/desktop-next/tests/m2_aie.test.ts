import { describe, expect, it } from 'vitest';
import {
  AIE_HARDWARE_PROFILES,
  AIE_MODEL_PRESETS,
  computeAiePlanPreview,
  computeAiePlanWithFallback,
  mapGgufFileTypeToQuant
} from '../src/lib/types/aie';

describe('AIE M2 planner & provenance', () => {
  it('supports all 6 hardware profiles without equating RAM/SSD to VRAM', () => {
    expect(AIE_HARDWARE_PROFILES).toHaveLength(6);
    for (const profile of AIE_HARDWARE_PROFILES) {
      const plan = computeAiePlanPreview({
        target: profile.id,
        paramsB: 0.5,
        quant: 'q4_k_m',
        contextTokens: 2048,
        layers: 24,
        kvHeads: 2,
        headDim: 64,
        speculativeDraftB: 0.1
      });
      expect(plan.feasible).toBe(true);
      expect(plan.measured).toBe(false);
      expect(plan.simulated).toBe(true);
      expect(plan.layer_plan.all_layers_accounted).toBe(true);
      expect(
        plan.layer_plan.vram_layers + plan.layer_plan.ram_layers + plan.layer_plan.ssd_layers
      ).toBe(24);
      if (profile.unifiedMemory) {
        expect(plan.memory_plan?.placement_vram_gib).toBe(0);
        expect(plan.layer_plan.vram_layers).toBe(0);
      } else {
        expect(plan.memory_plan?.placement_vram_gib).toBeGreaterThan(0);
      }
    }
  });

  it('wires GGUF hints, MoE expert simulation, and speculative decoding honestly', () => {
    const plan = computeAiePlanPreview({
      target: 'rtx-5080-laptop-64g',
      paramsB: 30,
      quant: mapGgufFileTypeToQuant('Q4_K_M'),
      contextTokens: 8192,
      speculativeDraftB: 0.5,
      objective: 'max-decode-speed',
      gguf: {
        architecture: 'qwen3moe',
        name: 'Qwen3-30B-A3B',
        blockCount: 48,
        contextLength: 32768,
        kvHeads: 4,
        headDim: 128,
        expertCount: 128,
        expertUsedCount: 8,
        fileType: 'Q4_K_M'
      }
    });

    expect(plan.feasible).toBe(true);
    expect(plan.is_moe).toBe(true);
    expect(plan.expert_sim).not.toBeNull();
    expect(plan.expert_sim?.routing_preserved).toBe(true);
    expect(plan.expert_sim?.active_experts_per_token).toBe(8);
    expect(plan.expert_sim?.total_experts_per_layer).toBe(128);
    expect(plan.expert_sim?.simulated).toBe(true);
    expect(plan.expert_sim?.measured).toBe(false);

    expect(plan.speculative_estimate).not.toBeNull();
    expect(plan.speculative_estimate?.simulated).toBe(true);
    expect(plan.speculative_estimate?.measured).toBe(false);
    // MoE offloaded to RAM penalizes speculative decoding
    expect(plan.speculative_enabled).toBe(false);
  });

  it('disables speculative decoding on battery and penalizes infeasible dense models', () => {
    const ac = computeAiePlanPreview({
      target: 'rtx-5080-laptop-64g',
      paramsB: 14,
      quant: 'q4_k_m',
      contextTokens: 8192,
      layers: 48,
      kvHeads: 8,
      headDim: 128,
      speculativeDraftB: 0.5,
      onBattery: false
    });
    expect(ac.feasible).toBe(true);
    expect(ac.speculative_enabled).toBe(true);
    expect(ac.speculative_estimate?.net_speedup_est).toBeGreaterThan(1.05);

    const battery = computeAiePlanPreview({
      target: 'rtx-5080-laptop-64g',
      paramsB: 14,
      quant: 'q4_k_m',
      contextTokens: 8192,
      layers: 48,
      kvHeads: 8,
      headDim: 128,
      speculativeDraftB: 0.5,
      onBattery: true
    });
    expect(battery.speculative_enabled).toBe(false);

    const overflow = computeAiePlanPreview({
      target: 'intel-iris-xe-16g',
      paramsB: 70,
      quant: 'q4_k_m',
      contextTokens: 16384
    });
    expect(overflow.feasible).toBe(false);
    expect(overflow.selected_kv_quant).toBeNull();
    expect(overflow.rejected_candidates.length).toBeGreaterThan(0);
  });

  it('rejects invalid and zero configurations', () => {
    expect(() =>
      computeAiePlanPreview({ target: 'rtx-5080-laptop-64g', paramsB: 0, quant: 'q4_k_m', contextTokens: 2048 })
    ).toThrow();
    expect(() =>
      computeAiePlanPreview({ target: 'rtx-5080-laptop-64g', paramsB: 14, quant: 'q4_k_m', contextTokens: 0 })
    ).toThrow();
    expect(() =>
      computeAiePlanPreview({
        target: 'rtx-5080-laptop-64g',
        paramsB: 14,
        quant: 'q4_k_m',
        contextTokens: 2048,
        experts: 8,
        activeExperts: 16
      })
    ).toThrow();
    expect(() =>
      computeAiePlanPreview({
        target: 'rtx-5080-laptop-64g',
        paramsB: 1.5,
        quant: 'q4_k_m',
        contextTokens: 2048,
        speculativeDraftB: 2.0
      })
    ).toThrow();
    expect(() =>
      computeAiePlanPreview({ target: 'nonexistent', paramsB: 1, quant: 'q4_k_m', contextTokens: 2048 })
    ).toThrow();
  });

  it('falls back cleanly to deterministic preview outside Tauri IPC', async () => {
    const res = await computeAiePlanWithFallback({
      target: 'rtx-spark-128g',
      paramsB: 32,
      quant: 'q4_k_m',
      contextTokens: 8192
    });
    expect(res.source).toBe('preview');
    expect(res.plan.feasible).toBe(true);
    expect(res.plan.simulated).toBe(true);
  });

  it('exposes honest model presets without fabricated speed claims', () => {
    expect(AIE_MODEL_PRESETS.length).toBeGreaterThanOrEqual(4);
    const json = JSON.stringify(AIE_MODEL_PRESETS);
    expect(json).not.toContain('Measured (456 MB @ 2K)');
    expect(json).not.toContain('61–66 tok/s');
  });
});
