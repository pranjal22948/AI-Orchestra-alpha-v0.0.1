// SPDX-License-Identifier: Apache-2.0
//! Orchestra 2.1 — Adaptive Inference Engine (AIE) research prototype.
//!
//! Pure, deterministic, zero-extra-dependency memory planning, backend capability
//! registry, and MoE expert-cache simulator.
//!
//! Honesty rules:
//! - Never treats system RAM or SSD capacity as equivalent to dedicated VRAM.
//! - All preset targets (RTX 5080 Laptop, RTX Spark) are simulated/unmeasured unless
//!   backed by real telemetry; `measured` is always `false` in planning outputs.
//! - Expert caching never alters model routing decisions or omits required experts.
#![allow(dead_code)]

use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, VecDeque};

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
const MIB: f64 = 1024.0 * 1024.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryTier {
    DedicatedVram,
    UnifiedMemory,
    SystemRam,
    SsdCache,
    RemoteGpu,
}

impl MemoryTier {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DedicatedVram => "dedicated_vram",
            Self::UnifiedMemory => "unified_memory",
            Self::SystemRam => "system_ram",
            Self::SsdCache => "ssd_cache",
            Self::RemoteGpu => "remote_gpu",
        }
    }

    pub fn is_vram_equivalent(self) -> bool {
        matches!(self, Self::DedicatedVram)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KvQuant {
    F16,
    Q8_0,
    Q4_0,
}

impl KvQuant {
    pub fn bytes_per_element(self) -> f64 {
        match self {
            Self::F16 => 2.0,
            Self::Q8_0 => 1.0625, // 32 bytes + 2-byte scale per 32 elements
            Self::Q4_0 => 0.5625, // 16 bytes + 2-byte scale per 32 elements
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::F16 => "f16",
            Self::Q8_0 => "q8_0",
            Self::Q4_0 => "q4_0",
        }
    }
}

#[derive(Clone, Debug)]
pub struct HardwareTarget {
    pub id: String,
    pub label: String,
    pub unified_memory: bool,
    pub dedicated_vram_bytes: u64,
    pub system_ram_bytes: u64,
    pub os_reserve_bytes: u64,
    pub vram_bw_gbs: f64,
    pub ram_bw_gbs: f64,
    pub pcie_bw_gbs: f64,
    pub ssd_bw_gbs: f64,
    pub cuda_available: bool,
    pub nvfp4_hardware: bool,
    pub tdp_watts: f64,
    pub simulated: bool,
}

impl HardwareTarget {
    pub fn intel_iris_xe_16g() -> Self {
        Self {
            id: "intel-iris-xe-16g".into(),
            label: "Intel Core i5-1235U / Iris Xe / 16 GiB RAM (dev host)".into(),
            unified_memory: true,
            dedicated_vram_bytes: 0,
            system_ram_bytes: (15.3 * GIB) as u64,
            os_reserve_bytes: (4.0 * GIB) as u64,
            vram_bw_gbs: 0.0,
            ram_bw_gbs: 40.0,
            pcie_bw_gbs: 0.0,
            ssd_bw_gbs: 2.5,
            cuda_available: false,
            nvfp4_hardware: false,
            tdp_watts: 15.0,
            simulated: true,
        }
    }

    pub fn rtx_5080_laptop(ram_gib: u64) -> Self {
        Self {
            id: format!("rtx-5080-laptop-{ram_gib}g"),
            label: format!("RTX 5080 Laptop (16 GB GDDR7) + {ram_gib} GiB RAM (simulated)"),
            unified_memory: false,
            dedicated_vram_bytes: (15.92 * GIB) as u64,
            system_ram_bytes: ram_gib.saturating_mul(GIB as u64),
            os_reserve_bytes: (6.0 * GIB) as u64,
            vram_bw_gbs: 896.0,
            ram_bw_gbs: 65.0,  // DDR5 dual-channel nominal estimate
            pcie_bw_gbs: 25.0, // PCIe 4.0 x16 practical ceiling
            ssd_bw_gbs: 5.0,
            cuda_available: true,
            nvfp4_hardware: true,
            tdp_watts: 150.0,
            simulated: true,
        }
    }

    pub fn rtx_spark_unified(ram_gib: u64) -> Self {
        Self {
            id: format!("rtx-spark-{ram_gib}g"),
            label: format!("RTX Spark Unified {ram_gib} GiB (simulated)"),
            unified_memory: true,
            dedicated_vram_bytes: 0,
            system_ram_bytes: ram_gib.saturating_mul(GIB as u64),
            os_reserve_bytes: (8.0 * GIB) as u64,
            vram_bw_gbs: 0.0,
            ram_bw_gbs: 273.0, // LPDDR5x unified nominal estimate
            pcie_bw_gbs: 0.0,
            ssd_bw_gbs: 5.0,
            cuda_available: true,
            nvfp4_hardware: true,
            tdp_watts: 140.0,
            simulated: true,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ModelProfile {
    pub name: String,
    pub total_weight_bytes: u64,
    pub attention_and_shared_bytes: u64,
    pub routed_expert_bytes: u64,
    pub active_expert_bytes_per_token: u64,
    pub is_moe: bool,
    pub total_experts_per_layer: usize,
    pub active_experts_per_token: usize,
    pub layers: u64,
    pub kv_heads: u64,
    pub head_dim: u64,
    pub runtime_buffer_bytes: u64,
}

impl ModelProfile {
    pub fn dense(
        name: &str,
        weight_gib: f64,
        layers: u64,
        kv_heads: u64,
        head_dim: u64,
        runtime_gib: f64,
    ) -> Self {
        let w = (weight_gib * GIB) as u64;
        Self {
            name: name.into(),
            total_weight_bytes: w,
            attention_and_shared_bytes: w,
            routed_expert_bytes: 0,
            active_expert_bytes_per_token: 0,
            is_moe: false,
            total_experts_per_layer: 0,
            active_experts_per_token: 0,
            layers,
            kv_heads,
            head_dim,
            runtime_buffer_bytes: (runtime_gib * GIB) as u64,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn moe(
        name: &str,
        shared_gib: f64,
        routed_gib: f64,
        total_experts: usize,
        active_experts: usize,
        layers: u64,
        kv_heads: u64,
        head_dim: u64,
        runtime_gib: f64,
    ) -> Self {
        let shared = (shared_gib * GIB) as u64;
        let routed = (routed_gib * GIB) as u64;
        let active_frac = if total_experts > 0 {
            active_experts as f64 / total_experts as f64
        } else {
            0.0
        };
        Self {
            name: name.into(),
            total_weight_bytes: shared.saturating_add(routed),
            attention_and_shared_bytes: shared,
            routed_expert_bytes: routed,
            active_expert_bytes_per_token: (routed as f64 * active_frac) as u64,
            is_moe: true,
            total_experts_per_layer: total_experts,
            active_experts_per_token: active_experts,
            layers,
            kv_heads,
            head_dim,
            runtime_buffer_bytes: (runtime_gib * GIB) as u64,
        }
    }

    pub fn kv_cache_bytes(&self, context_tokens: u64, kv_quant: KvQuant) -> u64 {
        // K + V => factor 2
        let elements = 2.0 * self.layers as f64 * self.kv_heads as f64 * self.head_dim as f64;
        (elements * context_tokens as f64 * kv_quant.bytes_per_element()) as u64
    }
}

#[derive(Clone, Debug)]
pub struct MemoryPlan {
    pub target_id: String,
    pub model_name: String,
    pub context_tokens: u64,
    pub kv_quant: KvQuant,
    pub feasible_in_mem: bool,
    pub requires_ssd_overflow: bool,
    pub placement_vram_bytes: u64,
    pub placement_ram_bytes: u64,
    pub ssd_overflow_bytes: u64,
    pub kv_cache_bytes: u64,
    pub agent_reserve_bytes: u64,
    pub bytes_read_per_token_vram: u64,
    pub bytes_read_per_token_ram: u64,
    pub est_decode_tok_s_ceiling: Option<f64>,
    pub warnings: Vec<String>,
    pub measured: bool,
    pub simulated: bool,
}

impl MemoryPlan {
    pub fn to_json(&self) -> Value {
        json!({
            "target_id": self.target_id,
            "model_name": self.model_name,
            "context_tokens": self.context_tokens,
            "kv_quant": self.kv_quant.as_str(),
            "feasible_in_mem": self.feasible_in_mem,
            "requires_ssd_overflow": self.requires_ssd_overflow,
            "placement_vram_gib": self.placement_vram_bytes as f64 / GIB,
            "placement_ram_gib": self.placement_ram_bytes as f64 / GIB,
            "ssd_overflow_gib": self.ssd_overflow_bytes as f64 / GIB,
            "kv_cache_gib": self.kv_cache_bytes as f64 / GIB,
            "agent_reserve_gib": self.agent_reserve_bytes as f64 / GIB,
            "est_decode_tok_s_ceiling": self.est_decode_tok_s_ceiling,
            "warnings": self.warnings,
            "measured": self.measured,
            "simulated": self.simulated,
        })
    }
}

/// Hardware-aware memory planner that strictly separates dedicated VRAM, unified
/// memory, system RAM, and SSD overflow.
pub fn plan_memory(
    target: &HardwareTarget,
    model: &ModelProfile,
    context_tokens: u64,
    kv_quant: KvQuant,
    concurrent_agents: usize,
) -> MemoryPlan {
    let kv_bytes = model.kv_cache_bytes(context_tokens, kv_quant);
    let agent_reserve = (concurrent_agents as u64).saturating_mul((0.5 * GIB) as u64);
    let mut warnings = Vec::new();

    if !target.cuda_available {
        warnings.push("CUDA unavailable on this target; CPU/Vulkan/SYCL paths only".into());
    }

    let usable_ram = target
        .system_ram_bytes
        .saturating_sub(target.os_reserve_bytes)
        .saturating_sub(agent_reserve);

    let (
        placement_vram_bytes,
        placement_ram_bytes,
        ssd_overflow_bytes,
        bytes_vram_tok,
        bytes_ram_tok,
        est_tok_s,
    ) = if target.unified_memory {
        let hot_needed = model
            .total_weight_bytes
            .saturating_add(kv_bytes)
            .saturating_add(model.runtime_buffer_bytes);
        let in_ram = hot_needed.min(usable_ram);
        let overflow = hot_needed.saturating_sub(usable_ram);
        if overflow > 0 {
            warnings.push(
                "Unified RAM insufficient; SSD overflow is orders of magnitude slower than RAM"
                    .into(),
            );
        }
        let active_bytes = if model.is_moe {
            model
                .attention_and_shared_bytes
                .saturating_add(model.active_expert_bytes_per_token)
        } else {
            model.total_weight_bytes
        }
        .saturating_add(kv_bytes);
        let ceiling = if overflow == 0 && target.ram_bw_gbs > 0.0 && active_bytes > 0 {
            Some((target.ram_bw_gbs * GIB) / active_bytes as f64)
        } else {
            None
        };
        (0, in_ram, overflow, 0, active_bytes, ceiling)
    } else {
        // Discrete GPU: pin runtime buffers, KV cache, and attention/shared layers in VRAM first.
        let vram_budget = target.dedicated_vram_bytes;
        let vram_core = model
            .attention_and_shared_bytes
            .saturating_add(kv_bytes)
            .saturating_add(model.runtime_buffer_bytes);
        let placed_vram_core = vram_core.min(vram_budget);
        let vram_left_for_experts = vram_budget.saturating_sub(placed_vram_core);
        let vram_experts = model.routed_expert_bytes.min(vram_left_for_experts);
        let placed_vram = placed_vram_core.saturating_add(vram_experts);

        let spilled_core = vram_core.saturating_sub(placed_vram_core);
        let spilled_experts = model.routed_expert_bytes.saturating_sub(vram_experts);
        let ram_needed = spilled_core.saturating_add(spilled_experts);
        let placed_ram = ram_needed.min(usable_ram);
        let overflow = ram_needed.saturating_sub(usable_ram);

        if spilled_core > 0 {
            warnings.push("Attention/KV/runtime spill out of dedicated VRAM into RAM".into());
        }
        if overflow > 0 {
            warnings.push(
                "RAM exhausted; SSD overflow required (not equivalent to VRAM or RAM)".into(),
            );
        }

        let vram_active_experts = if model.routed_expert_bytes > 0 {
            let frac = vram_experts as f64 / model.routed_expert_bytes as f64;
            (model.active_expert_bytes_per_token as f64 * frac) as u64
        } else {
            0
        };
        let ram_active_experts = model
            .active_expert_bytes_per_token
            .saturating_sub(vram_active_experts);
        let b_vram = model
            .attention_and_shared_bytes
            .saturating_sub(spilled_core)
            .saturating_add(vram_active_experts)
            .saturating_add(kv_bytes);
        let b_ram = spilled_core.saturating_add(ram_active_experts);

        let ceiling = if overflow == 0 && (b_vram > 0 || b_ram > 0) {
            let t_vram = if target.vram_bw_gbs > 0.0 {
                b_vram as f64 / (target.vram_bw_gbs * GIB)
            } else {
                0.0
            };
            let t_ram = if b_ram > 0 {
                let effective_bw = target.ram_bw_gbs.min(target.pcie_bw_gbs).max(1.0);
                b_ram as f64 / (effective_bw * GIB)
            } else {
                0.0
            };
            let denom = t_vram + t_ram;
            if denom > 0.0 {
                Some(1.0 / denom)
            } else {
                None
            }
        } else {
            None
        };

        (placed_vram, placed_ram, overflow, b_vram, b_ram, ceiling)
    };

    MemoryPlan {
        target_id: target.id.clone(),
        model_name: model.name.clone(),
        context_tokens,
        kv_quant,
        feasible_in_mem: ssd_overflow_bytes == 0,
        requires_ssd_overflow: ssd_overflow_bytes > 0,
        placement_vram_bytes,
        placement_ram_bytes,
        ssd_overflow_bytes,
        kv_cache_bytes: kv_bytes,
        agent_reserve_bytes: agent_reserve,
        bytes_read_per_token_vram: bytes_vram_tok,
        bytes_read_per_token_ram: bytes_ram_tok,
        est_decode_tok_s_ceiling: est_tok_s,
        warnings,
        measured: false,
        simulated: true,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExpertCachePolicy {
    Static,
    Lru,
    Lfu,
    FrequencyPinned,
    PredictivePrefetch,
}

impl ExpertCachePolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Static => "static",
            Self::Lru => "lru",
            Self::Lfu => "lfu",
            Self::FrequencyPinned => "frequency_pinned_oracle",
            Self::PredictivePrefetch => "predictive_prefetch_markov1",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ExpertSimResult {
    pub policy: ExpertCachePolicy,
    pub cache_slots: usize,
    pub total_accesses: usize,
    pub hits: usize,
    pub misses: usize,
    pub hit_rate: f64,
    pub prefetches: usize,
    pub prefetch_hits: usize,
    pub total_bytes_transferred: u64,
    pub est_pcie_transfer_ms: f64,
    pub routing_preserved: bool,
}

impl ExpertSimResult {
    pub fn to_json(&self) -> Value {
        json!({
            "policy": self.policy.as_str(),
            "cache_slots": self.cache_slots,
            "total_accesses": self.total_accesses,
            "hits": self.hits,
            "misses": self.misses,
            "hit_rate": self.hit_rate,
            "prefetches": self.prefetches,
            "prefetch_hits": self.prefetch_hits,
            "total_bytes_transferred_mib": self.total_bytes_transferred as f64 / MIB,
            "est_pcie_transfer_ms": self.est_pcie_transfer_ms,
            "routing_preserved": self.routing_preserved,
            "measured": false,
            "simulated": true,
        })
    }
}

/// Deterministic MoE expert-cache simulator. Never modifies routing decisions.
pub fn simulate_expert_cache(
    trace: &[usize],
    cache_slots: usize,
    expert_bytes: u64,
    pcie_bw_gbs: f64,
    policy: ExpertCachePolicy,
) -> ExpertSimResult {
    let mut hits = 0usize;
    let mut misses = 0usize;
    let mut prefetches = 0usize;
    let mut prefetch_hits = 0usize;
    let mut bytes_transferred = 0u64;

    if cache_slots == 0 || trace.is_empty() {
        let total = trace.len();
        return ExpertSimResult {
            policy,
            cache_slots,
            total_accesses: total,
            hits: 0,
            misses: total,
            hit_rate: 0.0,
            prefetches: 0,
            prefetch_hits: 0,
            total_bytes_transferred: (total as u64).saturating_mul(expert_bytes),
            est_pcie_transfer_ms: if pcie_bw_gbs > 0.0 {
                ((total as u64).saturating_mul(expert_bytes) as f64 / (pcie_bw_gbs * GIB)) * 1000.0
            } else {
                0.0
            },
            routing_preserved: true,
        };
    }

    match policy {
        ExpertCachePolicy::Static => {
            for &exp in trace {
                if exp < cache_slots {
                    hits += 1;
                } else {
                    misses += 1;
                    bytes_transferred = bytes_transferred.saturating_add(expert_bytes);
                }
            }
        }
        ExpertCachePolicy::FrequencyPinned => {
            let mut counts: HashMap<usize, usize> = HashMap::new();
            for &exp in trace {
                *counts.entry(exp).or_insert(0) += 1;
            }
            let mut ranked: Vec<(usize, usize)> = counts.into_iter().collect();
            ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            let pinned: std::collections::HashSet<usize> = ranked
                .into_iter()
                .take(cache_slots)
                .map(|(e, _)| e)
                .collect();
            for &exp in trace {
                if pinned.contains(&exp) {
                    hits += 1;
                } else {
                    misses += 1;
                    bytes_transferred = bytes_transferred.saturating_add(expert_bytes);
                }
            }
        }
        ExpertCachePolicy::Lru => {
            let mut q: VecDeque<usize> = VecDeque::with_capacity(cache_slots);
            for &exp in trace {
                if let Some(idx) = q.iter().position(|&e| e == exp) {
                    hits += 1;
                    q.remove(idx);
                    q.push_back(exp);
                } else {
                    misses += 1;
                    bytes_transferred = bytes_transferred.saturating_add(expert_bytes);
                    if q.len() == cache_slots {
                        q.pop_front();
                    }
                    q.push_back(exp);
                }
            }
        }
        ExpertCachePolicy::Lfu => {
            let mut freq: HashMap<usize, usize> = HashMap::new();
            let mut last_seen: HashMap<usize, usize> = HashMap::new();
            let mut resident: Vec<usize> = Vec::with_capacity(cache_slots);
            for (step, &exp) in trace.iter().enumerate() {
                *freq.entry(exp).or_insert(0) += 1;
                last_seen.insert(exp, step);
                if resident.contains(&exp) {
                    hits += 1;
                } else {
                    misses += 1;
                    bytes_transferred = bytes_transferred.saturating_add(expert_bytes);
                    if resident.len() == cache_slots {
                        if let Some((evict_idx, _)) =
                            resident.iter().enumerate().min_by_key(|(_, &e)| {
                                (
                                    freq.get(&e).copied().unwrap_or(0),
                                    last_seen.get(&e).copied().unwrap_or(0),
                                )
                            })
                        {
                            resident.remove(evict_idx);
                        }
                    }
                    resident.push(exp);
                }
            }
        }
        ExpertCachePolicy::PredictivePrefetch => {
            let mut q: VecDeque<usize> = VecDeque::with_capacity(cache_slots);
            let mut transitions: BTreeMap<(usize, usize), usize> = BTreeMap::new();
            let mut prev: Option<usize> = None;
            let mut prefetched_next: Option<usize> = None;

            for &exp in trace {
                if let Some(idx) = q.iter().position(|&e| e == exp) {
                    hits += 1;
                    if prefetched_next == Some(exp) {
                        prefetch_hits += 1;
                    }
                    q.remove(idx);
                    q.push_back(exp);
                } else {
                    misses += 1;
                    bytes_transferred = bytes_transferred.saturating_add(expert_bytes);
                    if q.len() == cache_slots {
                        q.pop_front();
                    }
                    q.push_back(exp);
                }
                prefetched_next = None;

                if let Some(p) = prev {
                    *transitions.entry((p, exp)).or_insert(0) += 1;
                }
                prev = Some(exp);

                // Predict most frequent follower of `exp` and prefetch into LRU cache.
                let next_guess = transitions
                    .range((exp, 0)..=(exp, usize::MAX))
                    .max_by_key(|(_, &cnt)| cnt)
                    .map(|((_, next), _)| *next);
                if let Some(ng) = next_guess {
                    if !q.contains(&ng) {
                        prefetches += 1;
                        bytes_transferred = bytes_transferred.saturating_add(expert_bytes);
                        if q.len() == cache_slots {
                            q.pop_front();
                        }
                        q.push_back(ng);
                        prefetched_next = Some(ng);
                    }
                }
            }
        }
    }

    let total = trace.len();
    let est_pcie_transfer_ms = if pcie_bw_gbs > 0.0 {
        (bytes_transferred as f64 / (pcie_bw_gbs * GIB)) * 1000.0
    } else {
        0.0
    };
    ExpertSimResult {
        policy,
        cache_slots,
        total_accesses: total,
        hits,
        misses,
        hit_rate: hits as f64 / total as f64,
        prefetches,
        prefetch_hits,
        total_bytes_transferred: bytes_transferred,
        est_pcie_transfer_ms,
        routing_preserved: hits + misses == total,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuantFormat {
    Bf16,
    Fp8,
    Q8_0,
    Q4KM,
    Iq3S,
    Nvfp4,
}

impl QuantFormat {
    pub fn bytes_per_param(self) -> f64 {
        match self {
            Self::Bf16 => 2.0,
            Self::Fp8 => 1.0,
            Self::Q8_0 => 1.0625,
            Self::Q4KM => 0.59,
            Self::Iq3S => 0.44,
            Self::Nvfp4 => 0.5625, // 4-bit value + FP8 block scale per 16 elements
        }
    }

    pub fn requires_blackwell_nvfp4(self) -> bool {
        matches!(self, Self::Nvfp4)
    }

    pub fn requires_quality_eval(self) -> bool {
        matches!(self, Self::Q4KM | Self::Iq3S | Self::Nvfp4)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bf16 => "bf16",
            Self::Fp8 => "fp8",
            Self::Q8_0 => "q8_0",
            Self::Q4KM => "q4_k_m",
            Self::Iq3S => "iq3_s",
            Self::Nvfp4 => "nvfp4",
        }
    }
}

#[derive(Clone, Debug)]
pub struct SpeculativeConfig {
    pub draft_tokens_k: usize,
    pub acceptance_rate: f64,
    pub draft_cost_ratio: f64, // draft step time / target verify step time
    pub is_moe_offloaded: bool,
}

#[derive(Clone, Debug)]
pub struct SpeculativeEstimate {
    pub expected_tokens_per_verify: f64,
    pub est_step_cost_ratio: f64,
    pub net_speedup_est: f64,
    pub recommended: bool,
    pub warning: Option<String>,
    pub measured: bool,
    pub simulated: bool,
}

/// Analytical speculative decoding estimate using E[tokens] = (1 - a^(k+1)) / (1 - a).
pub fn estimate_speculative_speedup(cfg: &SpeculativeConfig) -> SpeculativeEstimate {
    let k = cfg.draft_tokens_k;
    let a = cfg.acceptance_rate.clamp(0.0, 0.9999);
    let expected = if k == 0 {
        1.0
    } else if (1.0 - a).abs() < 1e-6 {
        (k + 1) as f64
    } else {
        (1.0 - a.powi((k + 1) as i32)) / (1.0 - a)
    };
    let step_cost = 1.0 + (k as f64) * cfg.draft_cost_ratio.max(0.0);
    let mut net = expected / step_cost;
    let mut warning = None;
    if cfg.is_moe_offloaded {
        // Offloaded MoE draft verification triggers extra uncached expert transfers.
        net *= 0.75;
        warning = Some(
            "MoE expert offload penalizes speculative decoding due to extra uncached expert reads"
                .into(),
        );
    }
    if net < 1.0 && warning.is_none() {
        warning = Some("Draft overhead outweighs expected acceptance gain".into());
    }
    SpeculativeEstimate {
        expected_tokens_per_verify: expected,
        est_step_cost_ratio: step_cost,
        net_speedup_est: net,
        recommended: net > 1.05 && !cfg.is_moe_offloaded,
        warning,
        measured: false,
        simulated: true,
    }
}

#[derive(Clone, Debug)]
pub struct LayerPlacementPlan {
    pub total_layers: u64,
    pub vram_layers: u64,
    pub ram_layers: u64,
    pub ssd_layers: u64,
    pub async_prefetch_possible: bool,
    pub all_layers_accounted: bool,
    pub measured: bool,
    pub simulated: bool,
}

/// Contiguous layer placement planner that never skips required layers.
pub fn plan_dense_layers(
    target: &HardwareTarget,
    model: &ModelProfile,
    context_tokens: u64,
    kv_quant: KvQuant,
    concurrent_agents: usize,
) -> LayerPlacementPlan {
    let total = model.layers.max(1);
    let kv_bytes = model.kv_cache_bytes(context_tokens, kv_quant);
    let agent_reserve = (concurrent_agents as u64).saturating_mul((0.5 * GIB) as u64);
    let per_layer_bytes = model.total_weight_bytes / total;

    let vram_avail = if target.unified_memory {
        0
    } else {
        target
            .dedicated_vram_bytes
            .saturating_sub(kv_bytes)
            .saturating_sub(model.runtime_buffer_bytes)
    };
    let ram_avail = target
        .system_ram_bytes
        .saturating_sub(target.os_reserve_bytes)
        .saturating_sub(agent_reserve);

    let vram_layers = if per_layer_bytes > 0 {
        (vram_avail / per_layer_bytes).min(total)
    } else {
        total
    };
    let remaining_after_vram = total.saturating_sub(vram_layers);
    let ram_budget_for_layers = if target.unified_memory {
        ram_avail
            .saturating_sub(kv_bytes)
            .saturating_sub(model.runtime_buffer_bytes)
    } else {
        ram_avail
    };
    let ram_layers = if per_layer_bytes > 0 {
        (ram_budget_for_layers / per_layer_bytes).min(remaining_after_vram)
    } else {
        remaining_after_vram
    };
    let ssd_layers = remaining_after_vram.saturating_sub(ram_layers);

    LayerPlacementPlan {
        total_layers: total,
        vram_layers,
        ram_layers,
        ssd_layers,
        async_prefetch_possible: !target.unified_memory
            && target.pcie_bw_gbs > 0.0
            && ram_layers > 0,
        all_layers_accounted: vram_layers + ram_layers + ssd_layers == total,
        measured: false,
        simulated: true,
    }
}

/// Build a dense model profile for `params_billions` at a given `QuantFormat`.
pub fn dense_profile_for_quant(
    name: &str,
    params_billions: f64,
    quant: QuantFormat,
    layers: u64,
    kv_heads: u64,
    head_dim: u64,
    runtime_gib: f64,
) -> ModelProfile {
    let weight_gib = (params_billions * 1e9 * quant.bytes_per_param()) / GIB;
    ModelProfile::dense(name, weight_gib, layers, kv_heads, head_dim, runtime_gib)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptimizationObjective {
    MaxDecodeSpeed,
    MinMemory,
    MaxContext,
    MaxQuality,
    Balanced,
}

impl OptimizationObjective {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MaxDecodeSpeed => "max_decode_speed",
            Self::MinMemory => "min_memory",
            Self::MaxContext => "max_context",
            Self::MaxQuality => "max_quality",
            Self::Balanced => "balanced",
        }
    }
}

#[derive(Clone, Debug)]
pub struct RecommendedConfig {
    pub objective: OptimizationObjective,
    pub selected_kv_quant: Option<KvQuant>,
    pub speculative_enabled: bool,
    pub feasible: bool,
    pub memory_plan: Option<MemoryPlan>,
    pub rejected_candidates: Vec<(String, String)>,
    pub notes: Vec<String>,
    pub measured: bool,
    pub simulated: bool,
}

/// Bounded, hardware-aware configuration optimizer. Evaluates valid KV-cache
/// precision candidates, rejects unsafe/infeasible options, and keeps negative
/// results in `rejected_candidates`.
pub fn recommend_config(
    target: &HardwareTarget,
    model: &ModelProfile,
    context_tokens: u64,
    concurrent_agents: usize,
    objective: OptimizationObjective,
    on_battery: bool,
) -> RecommendedConfig {
    let candidates: &[KvQuant] = match objective {
        OptimizationObjective::MaxQuality => &[KvQuant::F16, KvQuant::Q8_0],
        OptimizationObjective::MinMemory | OptimizationObjective::MaxContext => {
            &[KvQuant::Q4_0, KvQuant::Q8_0, KvQuant::F16]
        }
        OptimizationObjective::MaxDecodeSpeed | OptimizationObjective::Balanced => {
            &[KvQuant::Q8_0, KvQuant::Q4_0, KvQuant::F16]
        }
    };

    let mut rejected = Vec::new();
    let mut notes = Vec::new();
    if on_battery {
        notes.push(
            "Battery mode active: speculative decoding disabled to avoid sustained peak power"
                .into(),
        );
    }
    if !target.cuda_available {
        notes.push("CUDA unavailable: NVFP4/TensorRT-LLM candidates excluded".into());
    }

    let mut feasible_plans: Vec<(KvQuant, MemoryPlan)> = Vec::new();
    for &kv in candidates {
        let plan = plan_memory(target, model, context_tokens, kv, concurrent_agents);
        if !plan.feasible_in_mem {
            rejected.push((
                format!("kv={}", kv.as_str()),
                "exceeds available RAM+VRAM; requires SSD overflow".into(),
            ));
        } else {
            feasible_plans.push((kv, plan));
        }
    }

    let chosen = match objective {
        OptimizationObjective::MaxDecodeSpeed => feasible_plans.into_iter().max_by(|a, b| {
            a.1.est_decode_tok_s_ceiling
                .unwrap_or(0.0)
                .total_cmp(&b.1.est_decode_tok_s_ceiling.unwrap_or(0.0))
        }),
        OptimizationObjective::MinMemory => feasible_plans
            .into_iter()
            .min_by_key(|(_, p)| p.placement_ram_bytes.saturating_add(p.kv_cache_bytes)),
        OptimizationObjective::MaxQuality => feasible_plans.into_iter().next(),
        OptimizationObjective::MaxContext | OptimizationObjective::Balanced => {
            feasible_plans.into_iter().next()
        }
    };

    if let Some((kv, plan)) = chosen {
        let spec_ok =
            !on_battery && !model.is_moe && target.cuda_available && plan.placement_ram_bytes == 0;
        if model.is_moe {
            notes.push("MoE model: speculative decoding left disabled by default".into());
        }
        RecommendedConfig {
            objective,
            selected_kv_quant: Some(kv),
            speculative_enabled: spec_ok,
            feasible: true,
            memory_plan: Some(plan),
            rejected_candidates: rejected,
            notes,
            measured: false,
            simulated: true,
        }
    } else {
        RecommendedConfig {
            objective,
            selected_kv_quant: None,
            speculative_enabled: false,
            feasible: false,
            memory_plan: None,
            rejected_candidates: rejected,
            notes,
            measured: false,
            simulated: true,
        }
    }
}

/// Verified upstream backend capability registry (metadata checked 2026-12-25).
pub fn backend_registry() -> Value {
    json!({
        "registry_version": "aie-2.1.0-alpha",
        "backends": [
            {
                "id": "llama.cpp",
                "repo": "ggml-org/llama.cpp",
                "license": "MIT",
                "moe_offload": true,
                "kv_quant": true,
                "speculative_decoding": true,
                "prefix_caching": true,
                "native_state_serialization": true,
                "intel_iris_xe_paths": ["cpu", "vulkan", "sycl"],
                "live_verified_on_host": false
            },
            {
                "id": "ktransformers",
                "repo": "kvcache-ai/ktransformers",
                "license": "Apache-2.0",
                "moe_offload": true,
                "heterogeneous_cpu_gpu": true,
                "cuda_required": true,
                "live_verified_on_host": false
            },
            {
                "id": "sglang",
                "repo": "sgl-project/sglang",
                "license": "Apache-2.0",
                "radix_prefix_caching": true,
                "cuda_or_rocm_primary": true,
                "live_verified_on_host": false
            },
            {
                "id": "tensorrt-llm",
                "repo": "NVIDIA/TensorRT-LLM",
                "license": "NOASSERTION (Apache-2.0 + NVIDIA SLA for precompiled cubin/kernels)",
                "nvfp4_blackwell": true,
                "cuda_required": true,
                "live_verified_on_host": false
            },
            {
                "id": "ollama",
                "repo": "ollama/ollama",
                "license": "MIT",
                "installed_on_host": true,
                "loopback_reachable_on_host": true,
                "native_kv_serialization_exposed": false,
                "live_verified_on_host": false
            }
        ]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_tiers_never_equate_ram_or_ssd_to_dedicated_vram() {
        assert!(MemoryTier::DedicatedVram.is_vram_equivalent());
        assert!(!MemoryTier::UnifiedMemory.is_vram_equivalent());
        assert!(!MemoryTier::SystemRam.is_vram_equivalent());
        assert!(!MemoryTier::SsdCache.is_vram_equivalent());
    }

    #[test]
    fn memory_planner_separates_5080_discrete_vs_spark_unified() {
        let m_moe = ModelProfile::moe("moe-80b-q4", 4.0, 40.0, 64, 4, 48, 8, 128, 1.5);
        let t_5080_64 = HardwareTarget::rtx_5080_laptop(64);
        let p_5080 = plan_memory(&t_5080_64, &m_moe, 8192, KvQuant::Q8_0, 1);
        assert!(p_5080.feasible_in_mem);
        assert!(!p_5080.requires_ssd_overflow);
        assert!(p_5080.placement_vram_bytes > 0);
        assert!(p_5080.placement_ram_bytes > 0);
        assert!(!p_5080.measured);
        assert!(p_5080.simulated);

        let t_spark_64 = HardwareTarget::rtx_spark_unified(64);
        let p_spark = plan_memory(&t_spark_64, &m_moe, 8192, KvQuant::Q8_0, 1);
        assert!(p_spark.feasible_in_mem);
        assert_eq!(p_spark.placement_vram_bytes, 0);

        let t_dev = HardwareTarget::intel_iris_xe_16g();
        let p_dev = plan_memory(&t_dev, &m_moe, 4096, KvQuant::Q8_0, 1);
        assert!(!p_dev.feasible_in_mem);
        assert!(p_dev.requires_ssd_overflow);
        assert!(!t_dev.cuda_available);
    }

    #[test]
    fn kv_cache_quantization_reduces_memory_monotonically() {
        let m = ModelProfile::dense("dense-27b", 12.0, 64, 8, 128, 1.0);
        let f16 = m.kv_cache_bytes(32_768, KvQuant::F16);
        let q8 = m.kv_cache_bytes(32_768, KvQuant::Q8_0);
        let q4 = m.kv_cache_bytes(32_768, KvQuant::Q4_0);
        assert!(f16 > q8);
        assert!(q8 > q4);
    }

    #[test]
    fn expert_cache_policies_preserve_routing_and_rank_skewed_trace() {
        // Skewed synthetic trace: experts 10..14 dominate, outside static 0..4 slots.
        let mut trace = Vec::new();
        for i in 0..200 {
            let e = match i % 10 {
                0..=3 => 10,
                4..=5 => 11,
                6 => 12,
                7 => 13,
                8 => 14,
                _ => i % 20,
            };
            trace.push(e);
        }
        let expert_bytes = 64 * 1024 * 1024;
        for pol in [
            ExpertCachePolicy::Static,
            ExpertCachePolicy::Lru,
            ExpertCachePolicy::Lfu,
            ExpertCachePolicy::FrequencyPinned,
            ExpertCachePolicy::PredictivePrefetch,
        ] {
            let res = simulate_expert_cache(&trace, 4, expert_bytes, 25.0, pol);
            assert!(res.routing_preserved);
            assert_eq!(res.hits + res.misses, trace.len());
        }
        let static_res =
            simulate_expert_cache(&trace, 4, expert_bytes, 25.0, ExpertCachePolicy::Static);
        let lru_res = simulate_expert_cache(&trace, 4, expert_bytes, 25.0, ExpertCachePolicy::Lru);
        let oracle_res = simulate_expert_cache(
            &trace,
            4,
            expert_bytes,
            25.0,
            ExpertCachePolicy::FrequencyPinned,
        );
        assert!(lru_res.hit_rate > static_res.hit_rate);
        assert!(oracle_res.hit_rate >= lru_res.hit_rate);
    }

    #[test]
    fn backend_registry_is_honest_about_live_verification() {
        let reg = backend_registry();
        let arr = reg["backends"].as_array().unwrap();
        assert!(arr.len() >= 5);
        for b in arr {
            assert_eq!(b["live_verified_on_host"], false);
        }
    }

    #[test]
    fn dense_quant_and_layer_placement_never_skip_layers() {
        assert!(QuantFormat::Nvfp4.requires_blackwell_nvfp4());
        assert!(QuantFormat::Nvfp4.requires_quality_eval());
        assert!(!QuantFormat::Bf16.requires_quality_eval());

        let m14 = dense_profile_for_quant("dense-14b", 14.0, QuantFormat::Q4KM, 48, 8, 128, 1.0);
        let m70 = dense_profile_for_quant("dense-70b", 70.0, QuantFormat::Q4KM, 80, 8, 128, 1.5);
        let t5080 = HardwareTarget::rtx_5080_laptop(64);
        let tspark = HardwareTarget::rtx_spark_unified(64);

        let l14_5080 = plan_dense_layers(&t5080, &m14, 16_384, KvQuant::Q8_0, 1);
        assert!(l14_5080.all_layers_accounted);
        assert_eq!(l14_5080.vram_layers, 48);
        assert_eq!(l14_5080.ssd_layers, 0);

        let l70_5080 = plan_dense_layers(&t5080, &m70, 16_384, KvQuant::Q8_0, 1);
        assert!(l70_5080.all_layers_accounted);
        assert!(l70_5080.ram_layers > 0);
        assert!(l70_5080.async_prefetch_possible);

        let l70_spark = plan_dense_layers(&tspark, &m70, 16_384, KvQuant::Q8_0, 1);
        assert!(l70_spark.all_layers_accounted);
        assert_eq!(l70_spark.vram_layers, 0);
        assert!(!l70_spark.async_prefetch_possible);
    }

    #[test]
    fn speculative_decoding_rewards_dense_and_penalizes_moe_offload() {
        let good_dense = estimate_speculative_speedup(&SpeculativeConfig {
            draft_tokens_k: 4,
            acceptance_rate: 0.85,
            draft_cost_ratio: 0.10,
            is_moe_offloaded: false,
        });
        assert!(good_dense.recommended);
        assert!(good_dense.net_speedup_est > 1.5);
        assert!(!good_dense.measured);

        let slow_draft = estimate_speculative_speedup(&SpeculativeConfig {
            draft_tokens_k: 4,
            acceptance_rate: 0.30,
            draft_cost_ratio: 0.40,
            is_moe_offloaded: false,
        });
        assert!(!slow_draft.recommended);
        assert!(slow_draft.net_speedup_est < 1.0);
        assert!(slow_draft.warning.is_some());

        let moe_penalized = estimate_speculative_speedup(&SpeculativeConfig {
            draft_tokens_k: 4,
            acceptance_rate: 0.85,
            draft_cost_ratio: 0.10,
            is_moe_offloaded: true,
        });
        assert!(!moe_penalized.recommended);
        assert!(moe_penalized.net_speedup_est < good_dense.net_speedup_est);
    }

    #[test]
    fn recommend_config_respects_battery_moe_and_rejects_overflow() {
        let dense_14b =
            dense_profile_for_quant("dense-14b", 14.0, QuantFormat::Q4KM, 48, 8, 128, 1.0);
        let t5080 = HardwareTarget::rtx_5080_laptop(64);
        let ac = recommend_config(
            &t5080,
            &dense_14b,
            16_384,
            1,
            OptimizationObjective::MaxDecodeSpeed,
            false,
        );
        assert!(ac.feasible);
        assert!(ac.speculative_enabled);
        assert!(!ac.measured);

        let battery = recommend_config(
            &t5080,
            &dense_14b,
            16_384,
            1,
            OptimizationObjective::MaxDecodeSpeed,
            true,
        );
        assert!(battery.feasible);
        assert!(!battery.speculative_enabled);

        let dense_70b =
            dense_profile_for_quant("dense-70b", 70.0, QuantFormat::Q4KM, 80, 8, 128, 1.5);
        let t_dev = HardwareTarget::intel_iris_xe_16g();
        let infeasible = recommend_config(
            &t_dev,
            &dense_70b,
            16_384,
            1,
            OptimizationObjective::Balanced,
            false,
        );
        assert!(!infeasible.feasible);
        assert!(infeasible.selected_kv_quant.is_none());
        assert!(!infeasible.rejected_candidates.is_empty());
    }
}
