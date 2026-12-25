export type AieProvenance = 'measured' | 'estimated' | 'simulated';

export type AieTargetId =
  | 'intel-iris-xe-16g'
  | 'rtx-5080-laptop-32g'
  | 'rtx-5080-laptop-64g'
  | 'rtx-5080-laptop-96g'
  | 'rtx-spark-64g'
  | 'rtx-spark-128g';

export type AieQuantFormat = 'bf16' | 'fp8' | 'q8_0' | 'q4_k_m' | 'iq3_s' | 'nvfp4';

export type AieObjective =
  | 'balanced'
  | 'max-decode-speed'
  | 'min-memory'
  | 'max-context'
  | 'max-quality';

export interface AieHardwareProfile {
  id: AieTargetId;
  label: string;
  vramGib: number;
  ramGib: number;
  osReserveGib: number;
  unifiedMemory: boolean;
  cudaAvailable: boolean;
  nvfp4Hardware: boolean;
  vramBwGbs: number;
  ramBwGbs: number;
  pcieBwGbs: number;
  simulated: boolean;
}

export const AIE_HARDWARE_PROFILES: AieHardwareProfile[] = [
  {
    id: 'intel-iris-xe-16g',
    label: 'Iris Xe 16G (dev host)',
    vramGib: 0,
    ramGib: 15.3,
    osReserveGib: 4.0,
    unifiedMemory: true,
    cudaAvailable: false,
    nvfp4Hardware: false,
    vramBwGbs: 0,
    ramBwGbs: 40,
    pcieBwGbs: 0,
    simulated: false
  },
  {
    id: 'rtx-5080-laptop-32g',
    label: 'RTX 5080 32G*',
    vramGib: 15.92,
    ramGib: 32,
    osReserveGib: 6.0,
    unifiedMemory: false,
    cudaAvailable: true,
    nvfp4Hardware: true,
    vramBwGbs: 896,
    ramBwGbs: 65,
    pcieBwGbs: 25,
    simulated: true
  },
  {
    id: 'rtx-5080-laptop-64g',
    label: 'RTX 5080 64G*',
    vramGib: 15.92,
    ramGib: 64,
    osReserveGib: 6.0,
    unifiedMemory: false,
    cudaAvailable: true,
    nvfp4Hardware: true,
    vramBwGbs: 896,
    ramBwGbs: 65,
    pcieBwGbs: 25,
    simulated: true
  },
  {
    id: 'rtx-5080-laptop-96g',
    label: 'RTX 5080 96G*',
    vramGib: 15.92,
    ramGib: 96,
    osReserveGib: 6.0,
    unifiedMemory: false,
    cudaAvailable: true,
    nvfp4Hardware: true,
    vramBwGbs: 896,
    ramBwGbs: 65,
    pcieBwGbs: 25,
    simulated: true
  },
  {
    id: 'rtx-spark-64g',
    label: 'RTX Spark 64G*',
    vramGib: 0,
    ramGib: 64,
    osReserveGib: 8.0,
    unifiedMemory: true,
    cudaAvailable: true,
    nvfp4Hardware: true,
    vramBwGbs: 0,
    ramBwGbs: 273,
    pcieBwGbs: 0,
    simulated: true
  },
  {
    id: 'rtx-spark-128g',
    label: 'RTX Spark 128G*',
    vramGib: 0,
    ramGib: 128,
    osReserveGib: 8.0,
    unifiedMemory: true,
    cudaAvailable: true,
    nvfp4Hardware: true,
    vramBwGbs: 0,
    ramBwGbs: 273,
    pcieBwGbs: 0,
    simulated: true
  }
];

export interface AieModelPreset {
  id: string;
  label: string;
  paramsB: number;
  defaultQuant: AieQuantFormat;
  layers: number;
  kvHeads: number;
  headDim: number;
  experts?: number;
  activeExperts?: number;
  runtimeGib: number;
}

export const AIE_MODEL_PRESETS: AieModelPreset[] = [
  {
    id: 'qwen2.5:0.5b',
    label: 'qwen2.5:0.5b (Q4)',
    paramsB: 0.5,
    defaultQuant: 'q4_k_m',
    layers: 24,
    kvHeads: 2,
    headDim: 64,
    runtimeGib: 0.15
  },
  {
    id: 'dense-14b',
    label: 'Dense 14B (Q4)',
    paramsB: 14,
    defaultQuant: 'q4_k_m',
    layers: 48,
    kvHeads: 8,
    headDim: 128,
    runtimeGib: 0.9
  },
  {
    id: 'dense-32b',
    label: 'Dense 32B (Q4)',
    paramsB: 32,
    defaultQuant: 'q4_k_m',
    layers: 64,
    kvHeads: 8,
    headDim: 128,
    runtimeGib: 1.3
  },
  {
    id: 'qwen3-30b-a3b',
    label: 'Qwen3-30B-A3B MoE',
    paramsB: 30,
    defaultQuant: 'q4_k_m',
    layers: 48,
    kvHeads: 4,
    headDim: 128,
    experts: 128,
    activeExperts: 8,
    runtimeGib: 1.3
  }
];

export interface AieGgufHints {
  architecture?: string | null;
  name?: string | null;
  blockCount?: number | null;
  contextLength?: number | null;
  embeddingLength?: number | null;
  kvHeads?: number | null;
  headDim?: number | null;
  expertCount?: number | null;
  expertUsedCount?: number | null;
  fileType?: string | null;
}

export interface AieHostMeasurement {
  totalRamBytes?: number;
  availableRamBytes?: number;
  measuredModel?: string | null;
  measuredEvalTokS?: number | null;
  ggufBlobBytes?: number | null;
}

export interface AiePlanRequest {
  target: AieTargetId | string;
  paramsB: number;
  quant: AieQuantFormat | string;
  contextTokens: number;
  layers?: number;
  kvHeads?: number;
  headDim?: number;
  experts?: number | null;
  activeExperts?: number | null;
  speculativeDraftB?: number | null;
  objective?: AieObjective | string;
  onBattery?: boolean;
  concurrentAgents?: number;
  modelName?: string;
  gguf?: AieGgufHints | null;
  hostMeasurement?: AieHostMeasurement | null;
}

export interface AieMemoryPlan {
  target_id: string;
  model_name: string;
  context_tokens: number;
  kv_quant: string;
  feasible_in_mem: boolean;
  requires_ssd_overflow: boolean;
  placement_vram_gib: number;
  placement_ram_gib: number;
  ssd_overflow_gib: number;
  kv_cache_gib: number;
  agent_reserve_gib: number;
  est_decode_tok_s_ceiling: number | null;
  warnings: string[];
  measured: boolean;
  simulated: boolean;
}

export interface AieLayerPlan {
  total_layers: number;
  vram_layers: number;
  ram_layers: number;
  ssd_layers: number;
  async_prefetch_possible: boolean;
  all_layers_accounted: boolean;
  provenance?: AieProvenance;
  measured: boolean;
  simulated: boolean;
}

export interface AieExpertSimPolicy {
  policy: string;
  cache_slots: number;
  total_accesses: number;
  hits: number;
  misses: number;
  hit_rate: number;
  prefetches: number;
  prefetch_hits: number;
  total_bytes_transferred_mib: number;
  est_pcie_transfer_ms: number;
  routing_preserved: boolean;
  measured: boolean;
  simulated: boolean;
}

export interface AieExpertSimResult {
  active_experts_per_token: number;
  total_experts_per_layer: number;
  cache_slots: number;
  policy: string;
  hit_rate: number;
  hits: number;
  misses: number;
  total_accesses: number;
  total_bytes_transferred_mib: number;
  est_pcie_transfer_ms: number;
  routing_preserved: boolean;
  policies: AieExpertSimPolicy[];
  provenance: AieProvenance;
  measured: boolean;
  simulated: boolean;
}

export interface AieSpeculativeEstimate {
  draft_params_b: number;
  draft_tokens_k: number;
  acceptance_rate_assumed: number;
  expected_tokens_per_verify: number;
  est_step_cost_ratio: number;
  net_speedup_est: number;
  recommended: boolean;
  warning: string | null;
  provenance: AieProvenance;
  measured: boolean;
  simulated: boolean;
}

export interface AiePlanResponse {
  target: string;
  target_label?: string;
  target_provenance?: AieProvenance;
  model: string;
  quant: string;
  is_moe?: boolean;
  objective: string;
  feasible: boolean;
  selected_kv_quant: string | null;
  speculative_enabled: boolean;
  speculative_estimate: AieSpeculativeEstimate | null;
  memory_plan: AieMemoryPlan | null;
  layer_plan: AieLayerPlan;
  expert_sim: AieExpertSimResult | null;
  rejected_candidates: Array<[string, string]>;
  notes: string[];
  provenance?: AieProvenance;
  measured: boolean;
  simulated: boolean;
}

const GIB = 1024 * 1024 * 1024;
const MIB = 1024 * 1024;

export function quantBytesPerParam(q: string): number | null {
  switch (q.trim().toLowerCase().replace(/-/g, '_')) {
    case 'bf16':
    case 'f16':
    case 'fp16':
      return 2.0;
    case 'fp8':
    case 'f8':
      return 1.0;
    case 'q8_0':
    case 'q8':
      return 1.0625;
    case 'q4_k_m':
    case 'q4km':
    case 'q4_k_s':
    case 'q4_0':
    case 'q4':
      return 0.59;
    case 'iq3_s':
    case 'iq3s':
    case 'iq3_xxs':
    case 'q3_k_m':
      return 0.44;
    case 'nvfp4':
    case 'mxfp4':
      return 0.5625;
    default:
      return null;
  }
}

export function mapGgufFileTypeToQuant(fileType: string | null | undefined): AieQuantFormat {
  if (!fileType) return 'q4_k_m';
  const norm = fileType.trim().toLowerCase();
  if (norm.includes('bf16') || norm === 'f16' || norm === 'f32') return 'bf16';
  if (norm.includes('fp8')) return 'fp8';
  if (norm.includes('q8')) return 'q8_0';
  if (norm.includes('iq3') || norm.includes('q3')) return 'iq3_s';
  if (norm.includes('fp4')) return 'nvfp4';
  return 'q4_k_m';
}

function kvBytesPerElem(kv: 'f16' | 'q8_0' | 'q4_0'): number {
  if (kv === 'f16') return 2.0;
  if (kv === 'q8_0') return 1.0625;
  return 0.5625;
}

/**
 * Pure deterministic browser-preview fallback mirroring `rust-core/src/aie.rs` `compute_aie_plan`.
 * Never equates system RAM or SSD with dedicated VRAM.
 */
export function computeAiePlanPreview(req: AiePlanRequest): AiePlanResponse {
  const profile = AIE_HARDWARE_PROFILES.find((p) => p.id === req.target);
  if (!profile) {
    throw new Error(`unknown target '${req.target}'`);
  }
  if (!Number.isFinite(req.paramsB) || req.paramsB <= 0 || req.paramsB > 2000) {
    throw new Error(`invalid paramsB ${req.paramsB}`);
  }
  if (!Number.isFinite(req.contextTokens) || req.contextTokens <= 0 || req.contextTokens > 2_097_152) {
    throw new Error(`invalid contextTokens ${req.contextTokens}`);
  }
  const bpp = quantBytesPerParam(req.quant);
  if (bpp === null) {
    throw new Error(`unknown quant format '${req.quant}'`);
  }

  const layers = Math.trunc(req.layers ?? req.gguf?.blockCount ?? 48);
  const kvHeads = Math.trunc(req.kvHeads ?? req.gguf?.kvHeads ?? 8);
  const headDim = Math.trunc(req.headDim ?? req.gguf?.headDim ?? 128);
  if (layers <= 0 || kvHeads <= 0 || headDim <= 0) {
    throw new Error('layers, kvHeads, and headDim must be positive');
  }

  const experts = req.experts ?? req.gguf?.expertCount ?? null;
  const activeExperts = req.activeExperts ?? req.gguf?.expertUsedCount ?? null;
  if (experts !== null && experts <= 0) throw new Error('experts must be >= 1');
  if (activeExperts !== null && activeExperts <= 0) throw new Error('activeExperts must be >= 1');
  if (activeExperts !== null && experts === null) {
    throw new Error('activeExperts requires experts');
  }
  if (experts !== null && activeExperts !== null && activeExperts > experts) {
    throw new Error(`activeExperts (${activeExperts}) cannot exceed experts (${experts})`);
  }

  if (req.speculativeDraftB !== undefined && req.speculativeDraftB !== null) {
    if (!Number.isFinite(req.speculativeDraftB) || req.speculativeDraftB <= 0 || req.speculativeDraftB >= req.paramsB) {
      throw new Error(`invalid speculativeDraftB ${req.speculativeDraftB}`);
    }
  }

  const objective = req.objective ?? 'balanced';
  const concurrent = Math.max(1, Math.trunc(req.concurrentAgents ?? 1));
  const agentReserveGib = concurrent * 0.5;
  const runtimeGib = req.paramsB <= 2 ? 0.15 : req.paramsB <= 16 ? 0.9 : 1.3;
  const weightGib = (req.paramsB * 1e9 * bpp) / GIB;

  const isMoe = experts !== null && experts > 1;
  const totExperts = isMoe ? experts : 0;
  const actExperts = isMoe ? Math.min(totExperts, activeExperts ?? Math.max(1, Math.min(8, Math.floor(totExperts / 8)))) : 0;
  const sharedFrac = isMoe ? Math.max(0.08, Math.min(0.25, 1.5 / Math.max(2, totExperts))) : 1.0;
  const sharedGib = weightGib * sharedFrac;
  const routedGib = isMoe ? Math.max(0, weightGib - sharedGib) : 0;
  const activeExpertGib = isMoe && totExperts > 0 ? routedGib * (actExperts / totExperts) : 0;

  let sysRamGib = profile.ramGib;
  let osReserveGib = profile.osReserveGib;
  let hostMeasured = false;
  if (profile.id === 'intel-iris-xe-16g' && req.hostMeasurement?.totalRamBytes) {
    sysRamGib = req.hostMeasurement.totalRamBytes / GIB;
    if (req.hostMeasurement.availableRamBytes !== undefined) {
      osReserveGib = Math.max(0, sysRamGib - req.hostMeasurement.availableRamBytes / GIB);
    }
    hostMeasured = true;
  }
  const usableRamGib = Math.max(0, sysRamGib - osReserveGib - agentReserveGib);

  const candidates: Array<'f16' | 'q8_0' | 'q4_0'> =
    objective === 'max-quality'
      ? ['f16', 'q8_0']
      : objective === 'min-memory' || objective === 'max-context'
        ? ['q4_0', 'q8_0', 'f16']
        : ['q8_0', 'q4_0', 'f16'];

  const evalCandidate = (kv: 'f16' | 'q8_0' | 'q4_0'): AieMemoryPlan => {
    const kvGib = (2 * layers * kvHeads * headDim * req.contextTokens * kvBytesPerElem(kv)) / GIB;
    const warnings: string[] = [];
    if (!profile.cudaAvailable) {
      warnings.push('CUDA unavailable on this target; CPU/Vulkan/SYCL paths only');
    }
    if (profile.unifiedMemory) {
      const hotNeeded = weightGib + kvGib + runtimeGib;
      const inRam = Math.min(hotNeeded, usableRamGib);
      const overflow = Math.max(0, hotNeeded - usableRamGib);
      if (overflow > 0) {
        warnings.push('Unified RAM insufficient; SSD overflow is orders of magnitude slower than RAM');
      }
      const activeBytesGib = (isMoe ? sharedGib + activeExpertGib : weightGib) + kvGib;
      const tokS = overflow === 0 && profile.ramBwGbs > 0 && activeBytesGib > 0 ? profile.ramBwGbs / activeBytesGib : null;
      return {
        target_id: profile.id,
        model_name: req.modelName ?? `${isMoe ? 'moe' : 'dense'}-${req.paramsB}b-${req.quant}`,
        context_tokens: req.contextTokens,
        kv_quant: kv,
        feasible_in_mem: overflow === 0,
        requires_ssd_overflow: overflow > 0,
        placement_vram_gib: 0,
        placement_ram_gib: inRam,
        ssd_overflow_gib: overflow,
        kv_cache_gib: kvGib,
        agent_reserve_gib: agentReserveGib,
        est_decode_tok_s_ceiling: tokS,
        warnings,
        measured: false,
        simulated: true
      };
    }

    const vramCore = sharedGib + kvGib + runtimeGib;
    const placedCore = Math.min(vramCore, profile.vramGib);
    const vramLeft = Math.max(0, profile.vramGib - placedCore);
    const vramExperts = Math.min(routedGib, vramLeft);
    const placedVram = placedCore + vramExperts;

    const spilledCore = Math.max(0, vramCore - placedCore);
    const spilledExperts = Math.max(0, routedGib - vramExperts);
    const ramNeeded = spilledCore + spilledExperts;
    const placedRam = Math.min(ramNeeded, usableRamGib);
    const overflow = Math.max(0, ramNeeded - usableRamGib);

    if (spilledCore > 0) warnings.push('Attention/KV/runtime spill out of dedicated VRAM into RAM');
    if (overflow > 0) warnings.push('RAM exhausted; SSD overflow required (not equivalent to VRAM or RAM)');

    const vramActExp = routedGib > 0 ? activeExpertGib * (vramExperts / routedGib) : 0;
    const ramActExp = Math.max(0, activeExpertGib - vramActExp);
    const bVram = Math.max(0, sharedGib - spilledCore) + vramActExp + kvGib;
    const bRam = spilledCore + ramActExp;
    let tokS: number | null = null;
    if (overflow === 0 && (bVram > 0 || bRam > 0)) {
      const tVram = profile.vramBwGbs > 0 ? bVram / profile.vramBwGbs : 0;
      const effRamBw = Math.max(1, Math.min(profile.ramBwGbs, profile.pcieBwGbs));
      const tRam = bRam > 0 ? bRam / effRamBw : 0;
      if (tVram + tRam > 0) tokS = 1 / (tVram + tRam);
    }

    return {
      target_id: profile.id,
      model_name: req.modelName ?? `${isMoe ? 'moe' : 'dense'}-${req.paramsB}b-${req.quant}`,
      context_tokens: req.contextTokens,
      kv_quant: kv,
      feasible_in_mem: overflow === 0,
      requires_ssd_overflow: overflow > 0,
      placement_vram_gib: placedVram,
      placement_ram_gib: placedRam,
      ssd_overflow_gib: overflow,
      kv_cache_gib: kvGib,
      agent_reserve_gib: agentReserveGib,
      est_decode_tok_s_ceiling: tokS,
      warnings,
      measured: false,
      simulated: true
    };
  };

  const rejected: Array<[string, string]> = [];
  const feasiblePlans: Array<{ kv: 'f16' | 'q8_0' | 'q4_0'; plan: AieMemoryPlan }> = [];
  for (const kv of candidates) {
    const plan = evalCandidate(kv);
    if (!plan.feasible_in_mem) {
      rejected.push([`kv=${kv}`, 'exceeds available RAM+VRAM; requires SSD overflow']);
    } else {
      feasiblePlans.push({ kv, plan });
    }
  }

  let chosen = feasiblePlans[0] ?? null;
  if (objective === 'max-decode-speed' && feasiblePlans.length > 0) {
    chosen = feasiblePlans.reduce((best, cur) =>
      (cur.plan.est_decode_tok_s_ceiling ?? 0) > (best.plan.est_decode_tok_s_ceiling ?? 0) ? cur : best
    );
  } else if (objective === 'min-memory' && feasiblePlans.length > 0) {
    chosen = feasiblePlans.reduce((best, cur) =>
      cur.plan.placement_ram_gib + cur.plan.kv_cache_gib < best.plan.placement_ram_gib + best.plan.kv_cache_gib ? cur : best
    );
  }

  const kvForLayers = chosen?.kv ?? 'q8_0';
  const kvLayersGib = (2 * layers * kvHeads * headDim * req.contextTokens * kvBytesPerElem(kvForLayers)) / GIB;
  const perLayerGib = weightGib / layers;
  const vramAvail = profile.unifiedMemory ? 0 : Math.max(0, profile.vramGib - kvLayersGib - runtimeGib);
  const vramLayers = perLayerGib > 0 ? Math.min(layers, Math.floor(vramAvail / perLayerGib)) : layers;
  const remAfterVram = Math.max(0, layers - vramLayers);
  const ramBudgetForLayers = profile.unifiedMemory ? Math.max(0, usableRamGib - kvLayersGib - runtimeGib) : usableRamGib;
  const ramLayers = perLayerGib > 0 ? Math.min(remAfterVram, Math.floor(ramBudgetForLayers / perLayerGib)) : remAfterVram;
  const ssdLayers = Math.max(0, remAfterVram - ramLayers);

  let expertSim: AieExpertSimResult | null = null;
  if (isMoe) {
    const perExpBytes = Math.max(1, (routedGib * GIB) / Math.max(1, totExperts));
    const cacheSlots = profile.unifiedMemory
      ? Math.min(totExperts, Math.max(4, actExperts * 4))
      : Math.max(
          actExperts,
          Math.min(totExperts, Math.floor((Math.max(0, profile.vramGib - sharedGib - kvLayersGib - runtimeGib) * GIB) / perExpBytes))
        );
    // Deterministic skewed LRU estimate preserving top-k routing semantics.
    const steps = 96;
    const totalAccesses = steps * actExperts;
    const lru: number[] = [];
    let hits = 0;
    let misses = 0;
    for (let s = 0; s < steps; s++) {
      const picked: number[] = [];
      for (let k = 0; k < actExperts; k++) {
        let cand =
          (s + k) % 10 < 7
            ? (s * 3 + k * 7) % Math.min(totExperts, Math.max(actExperts, Math.floor(totExperts / 4)))
            : (s * 13 + k * 17 + 5) % totExperts;
        while (picked.includes(cand)) cand = (cand + 1) % totExperts;
        picked.push(cand);
        const idx = lru.indexOf(cand);
        if (idx >= 0) {
          hits++;
          lru.splice(idx, 1);
          lru.push(cand);
        } else {
          misses++;
          if (lru.length >= cacheSlots) lru.shift();
          lru.push(cand);
        }
      }
    }
    const bytesTx = misses * perExpBytes;
    const bw = profile.pcieBwGbs > 0 ? profile.pcieBwGbs : profile.ramBwGbs;
    const txMs = bw > 0 ? (bytesTx / (bw * GIB)) * 1000 : 0;
    const lruPolicy: AieExpertSimPolicy = {
      policy: 'lru',
      cache_slots: cacheSlots,
      total_accesses: totalAccesses,
      hits,
      misses,
      hit_rate: totalAccesses > 0 ? hits / totalAccesses : 0,
      prefetches: 0,
      prefetch_hits: 0,
      total_bytes_transferred_mib: bytesTx / MIB,
      est_pcie_transfer_ms: txMs,
      routing_preserved: hits + misses === totalAccesses,
      measured: false,
      simulated: true
    };
    expertSim = {
      active_experts_per_token: actExperts,
      total_experts_per_layer: totExperts,
      cache_slots: cacheSlots,
      policy: 'lru',
      hit_rate: lruPolicy.hit_rate,
      hits,
      misses,
      total_accesses: totalAccesses,
      total_bytes_transferred_mib: lruPolicy.total_bytes_transferred_mib,
      est_pcie_transfer_ms: txMs,
      routing_preserved: true,
      policies: [lruPolicy],
      provenance: 'simulated',
      measured: false,
      simulated: true
    };
  }

  let specEnabled = Boolean(
    chosen && !req.onBattery && !isMoe && profile.cudaAvailable && chosen.plan.placement_ram_gib === 0
  );
  let specEstimate: AieSpeculativeEstimate | null = null;
  if (req.speculativeDraftB !== undefined && req.speculativeDraftB !== null) {
    const activeFrac = isMoe && weightGib > 0 ? (sharedGib + activeExpertGib) / weightGib : 1.0;
    const activeB = Math.max(0.1, req.paramsB * activeFrac);
    const costRatio = Math.max(0.03, Math.min(0.9, req.speculativeDraftB / activeB));
    const acc = Math.max(0.55, Math.min(0.88, 0.86 - 0.12 * (1 - Math.min(1, req.speculativeDraftB / req.paramsB))));
    const k = 4;
    const expected = (1 - Math.pow(acc, k + 1)) / (1 - acc);
    const stepCost = 1 + k * costRatio;
    const moeOffloaded = isMoe && Boolean(chosen && chosen.plan.placement_ram_gib > 0);
    let net = expected / stepCost;
    let warning: string | null = null;
    if (moeOffloaded) {
      net *= 0.75;
      warning = 'MoE expert offload penalizes speculative decoding due to extra uncached expert reads';
    } else if (net < 1.0) {
      warning = 'Draft overhead outweighs expected acceptance gain';
    }
    if (req.onBattery) {
      warning = 'Battery mode active: speculative decoding disabled to cap sustained power';
    }
    const recommended = net > 1.05 && !moeOffloaded && !req.onBattery;
    specEnabled = Boolean(chosen) && recommended;
    specEstimate = {
      draft_params_b: req.speculativeDraftB,
      draft_tokens_k: k,
      acceptance_rate_assumed: acc,
      expected_tokens_per_verify: expected,
      est_step_cost_ratio: stepCost,
      net_speedup_est: net,
      recommended,
      warning,
      provenance: 'simulated',
      measured: false,
      simulated: true
    };
  }

  const notes: string[] = [];
  if (req.onBattery) {
    notes.push('Battery mode active: speculative decoding disabled to avoid sustained peak power');
  }
  if (!profile.cudaAvailable) {
    notes.push('CUDA unavailable: NVFP4/TensorRT-LLM candidates excluded');
  }
  if (isMoe) {
    notes.push('MoE model: speculative decoding left disabled by default');
  }

  return {
    target: profile.id,
    target_label: profile.label,
    target_provenance: hostMeasured ? 'measured' : 'simulated',
    model: req.modelName ?? `${isMoe ? 'moe' : 'dense'}-${req.paramsB}b-${req.quant}`,
    quant: req.quant,
    is_moe: isMoe,
    objective,
    feasible: chosen !== null,
    selected_kv_quant: chosen?.kv ?? null,
    speculative_enabled: specEnabled,
    speculative_estimate: specEstimate,
    memory_plan: chosen?.plan ?? null,
    layer_plan: {
      total_layers: layers,
      vram_layers: vramLayers,
      ram_layers: ramLayers,
      ssd_layers: ssdLayers,
      async_prefetch_possible: !profile.unifiedMemory && profile.pcieBwGbs > 0 && ramLayers > 0,
      all_layers_accounted: vramLayers + ramLayers + ssdLayers === layers,
      provenance: 'estimated',
      measured: false,
      simulated: true
    },
    expert_sim: expertSim,
    rejected_candidates: rejected,
    notes,
    provenance: 'simulated',
    measured: false,
    simulated: true
  };
}

export async function computeAiePlanWithFallback(
  req: AiePlanRequest
): Promise<{ plan: AiePlanResponse; source: 'ipc' | 'preview'; ipcError?: string }> {
  if (typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      const plan = await invoke<AiePlanResponse>('compute_aie_plan', { req });
      return { plan, source: 'ipc' };
    } catch (e) {
      return {
        plan: computeAiePlanPreview(req),
        source: 'preview',
        ipcError: String(e)
      };
    }
  }
  return {
    plan: computeAiePlanPreview(req),
    source: 'preview'
  };
}
