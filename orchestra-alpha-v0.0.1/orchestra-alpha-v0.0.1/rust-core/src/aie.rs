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

use crate::gguf::GgufSummary;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, VecDeque};

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
const MIB: f64 = 1024.0 * 1024.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provenance {
    Measured,
    Estimated,
    Simulated,
}

impl Provenance {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Measured => "measured",
            Self::Estimated => "estimated",
            Self::Simulated => "simulated",
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct HostMeasurement {
    #[serde(alias = "totalRamBytes")]
    pub total_ram_bytes: Option<u64>,
    #[serde(alias = "availableRamBytes")]
    pub available_ram_bytes: Option<u64>,
    #[serde(alias = "measuredModel")]
    pub measured_model: Option<String>,
    #[serde(alias = "measuredEvalTokS")]
    pub measured_eval_tok_s: Option<f64>,
    #[serde(alias = "ggufBlobBytes")]
    pub gguf_blob_bytes: Option<u64>,
}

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

    pub fn from_id(id: &str) -> Option<Self> {
        match id.trim().to_ascii_lowercase().as_str() {
            "intel-iris-xe-16g" => Some(Self::intel_iris_xe_16g()),
            "rtx-5080-laptop-32g" => Some(Self::rtx_5080_laptop(32)),
            "rtx-5080-laptop-64g" => Some(Self::rtx_5080_laptop(64)),
            "rtx-5080-laptop-96g" => Some(Self::rtx_5080_laptop(96)),
            "rtx-spark-64g" => Some(Self::rtx_spark_unified(64)),
            "rtx-spark-128g" => Some(Self::rtx_spark_unified(128)),
            _ => None,
        }
    }

    pub fn all_presets() -> Vec<Self> {
        vec![
            Self::intel_iris_xe_16g(),
            Self::rtx_5080_laptop(32),
            Self::rtx_5080_laptop(64),
            Self::rtx_5080_laptop(96),
            Self::rtx_spark_unified(64),
            Self::rtx_spark_unified(128),
        ]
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
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().replace('-', "_").as_str() {
            "bf16" | "f16" | "fp16" => Some(Self::Bf16),
            "fp8" | "f8" => Some(Self::Fp8),
            "q8_0" | "q8" => Some(Self::Q8_0),
            "q4_k_m" | "q4km" | "q4_k_s" | "q4_0" | "q4_1" | "q4" => Some(Self::Q4KM),
            "iq3_s" | "iq3s" | "iq3_xxs" | "q3_k_m" | "q3_k_s" => Some(Self::Iq3S),
            "nvfp4" | "mxfp4" => Some(Self::Nvfp4),
            _ => None,
        }
    }

    pub fn from_gguf_file_type(ft: &str) -> Option<Self> {
        Self::parse(ft)
    }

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

/// Build an MoE model profile for `params_billions` at a given `QuantFormat`,
/// separating attention/shared parameters from routed expert parameters.
#[allow(clippy::too_many_arguments)]
pub fn moe_profile_for_quant(
    name: &str,
    params_billions: f64,
    quant: QuantFormat,
    total_experts: usize,
    active_experts: usize,
    layers: u64,
    kv_heads: u64,
    head_dim: u64,
    runtime_gib: f64,
) -> ModelProfile {
    let total_gib = (params_billions * 1e9 * quant.bytes_per_param()) / GIB;
    // Shared attention, norms, embeddings, and router typically account for ~12% (bounded).
    let shared_frac = (1.5 / (total_experts.max(2) as f64)).clamp(0.08, 0.25);
    let shared_gib = total_gib * shared_frac;
    let routed_gib = (total_gib - shared_gib).max(0.0);
    ModelProfile::moe(
        name,
        shared_gib,
        routed_gib,
        total_experts,
        active_experts,
        layers,
        kv_heads,
        head_dim,
        runtime_gib,
    )
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GgufPlanHints {
    pub architecture: Option<String>,
    pub name: Option<String>,
    #[serde(alias = "blockCount")]
    pub block_count: Option<u64>,
    #[serde(alias = "contextLength")]
    pub context_length: Option<u64>,
    #[serde(alias = "embeddingLength")]
    pub embedding_length: Option<u64>,
    #[serde(alias = "kvHeads")]
    pub kv_heads: Option<u64>,
    #[serde(alias = "headDim")]
    pub head_dim: Option<u64>,
    #[serde(alias = "expertCount")]
    pub expert_count: Option<usize>,
    #[serde(alias = "expertUsedCount")]
    pub expert_used_count: Option<usize>,
    #[serde(alias = "fileType")]
    pub file_type: Option<String>,
}

impl From<&GgufSummary> for GgufPlanHints {
    fn from(s: &GgufSummary) -> Self {
        Self {
            architecture: s.architecture.clone(),
            name: s.name.clone(),
            block_count: s.block_count,
            context_length: s.context_length,
            embedding_length: s.embedding_length,
            kv_heads: s.kv_heads,
            head_dim: s.head_dim,
            expert_count: s.expert_count.and_then(|v| usize::try_from(v).ok()),
            expert_used_count: s.expert_used_count.and_then(|v| usize::try_from(v).ok()),
            file_type: s.file_type.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AiePlanRequest {
    #[serde(alias = "targetId")]
    pub target: String,
    #[serde(alias = "paramsB")]
    pub params_b: f64,
    pub quant: String,
    #[serde(alias = "contextTokens")]
    pub context: u64,
    pub layers: Option<u64>,
    #[serde(alias = "kvHeads")]
    pub kv_heads: Option<u64>,
    #[serde(alias = "headDim")]
    pub head_dim: Option<u64>,
    pub experts: Option<usize>,
    #[serde(alias = "activeExperts")]
    pub active_experts: Option<usize>,
    #[serde(alias = "speculativeDraftB")]
    pub speculative_draft_b: Option<f64>,
    pub objective: Option<String>,
    #[serde(alias = "onBattery")]
    pub on_battery: bool,
    #[serde(alias = "concurrentAgents")]
    pub concurrent_agents: usize,
    #[serde(alias = "modelName")]
    pub model_name: Option<String>,
    pub gguf: Option<GgufPlanHints>,
    #[serde(alias = "hostMeasurement")]
    pub host_measurement: Option<HostMeasurement>,
}

impl Default for AiePlanRequest {
    fn default() -> Self {
        Self {
            target: "intel-iris-xe-16g".into(),
            params_b: 0.5,
            quant: "q4_k_m".into(),
            context: 2048,
            layers: None,
            kv_heads: None,
            head_dim: None,
            experts: None,
            active_experts: None,
            speculative_draft_b: None,
            objective: Some("balanced".into()),
            on_battery: false,
            concurrent_agents: 1,
            model_name: None,
            gguf: None,
            host_measurement: None,
        }
    }
}

fn generate_skewed_moe_trace(
    total_experts: usize,
    active_experts: usize,
    steps: usize,
) -> Vec<usize> {
    let mut trace = Vec::with_capacity(steps.saturating_mul(active_experts));
    for step in 0..steps {
        let mut chosen: Vec<usize> = Vec::with_capacity(active_experts);
        for k in 0..active_experts {
            // Zipf-like deterministic routing concentrating ~70% on hot subset while preserving distinct top-k.
            let candidate = if (step + k) % 10 < 7 {
                let hot_span = (total_experts / 4).max(active_experts).min(total_experts);
                ((step * 3 + k * 7) % hot_span).min(total_experts - 1)
            } else {
                (step * 13 + k * 17 + 5) % total_experts
            };
            let mut exp = candidate;
            while chosen.contains(&exp) {
                exp = (exp + 1) % total_experts;
            }
            chosen.push(exp);
            trace.push(exp);
        }
    }
    trace
}

/// Full end-to-end AIE planning pipeline ready for CLI (`aie-plan`) and Tauri IPC (`compute_aie_plan`).
pub fn compute_aie_plan(req: &AiePlanRequest) -> Result<Value, String> {
    let mut target = HardwareTarget::from_id(&req.target).ok_or_else(|| {
        format!(
            "unknown target '{}' (expected intel-iris-xe-16g, rtx-5080-laptop-{{32,64,96}}g, rtx-spark-{{64,128}}g)",
            req.target
        )
    })?;
    if !req.params_b.is_finite() || req.params_b <= 0.0 || req.params_b > 2000.0 {
        return Err(format!(
            "invalid params_b {} (must be finite in (0, 2000])",
            req.params_b
        ));
    }
    if req.context == 0 || req.context > 2_097_152 {
        return Err(format!(
            "invalid context {} (must be in 1..=2097152)",
            req.context
        ));
    }
    if req.concurrent_agents == 0 || req.concurrent_agents > 64 {
        return Err(format!(
            "invalid concurrent_agents {} (must be in 1..=64)",
            req.concurrent_agents
        ));
    }

    let hints = req.gguf.as_ref();
    let quant_str = if req.quant.trim().is_empty() {
        hints
            .and_then(|h| h.file_type.as_deref())
            .unwrap_or("q4_k_m")
    } else {
        req.quant.as_str()
    };
    let quant = QuantFormat::parse(quant_str)
        .ok_or_else(|| format!("unknown quant format '{quant_str}'"))?;

    let layers = req
        .layers
        .or_else(|| hints.and_then(|h| h.block_count))
        .unwrap_or(48);
    if layers == 0 || layers > 512 {
        return Err(format!("invalid layers {layers} (must be in 1..=512)"));
    }

    let kv_heads = req
        .kv_heads
        .or_else(|| hints.and_then(|h| h.kv_heads))
        .unwrap_or(8);
    if kv_heads == 0 || kv_heads > 512 {
        return Err(format!("invalid kv_heads {kv_heads} (must be in 1..=512)"));
    }

    let head_dim = req
        .head_dim
        .or_else(|| hints.and_then(|h| h.head_dim))
        .unwrap_or(128);
    if head_dim == 0 || head_dim > 2048 {
        return Err(format!("invalid head_dim {head_dim} (must be in 1..=2048)"));
    }

    let experts = req.experts.or_else(|| hints.and_then(|h| h.expert_count));
    let active_experts = req
        .active_experts
        .or_else(|| hints.and_then(|h| h.expert_used_count));

    if let Some(0) = experts {
        return Err("experts must be >= 1 when specified".into());
    }
    if let Some(0) = active_experts {
        return Err("active_experts must be >= 1 when specified".into());
    }
    if active_experts.is_some() && experts.is_none() {
        return Err("active_experts requires experts to be specified".into());
    }
    if let (Some(tot), Some(act)) = (experts, active_experts) {
        if act > tot {
            return Err(format!(
                "active_experts ({act}) cannot exceed total experts ({tot})"
            ));
        }
    }

    if let Some(draft_b) = req.speculative_draft_b {
        if !draft_b.is_finite() || draft_b <= 0.0 || draft_b >= req.params_b {
            return Err(format!(
                "invalid speculative_draft_b {draft_b} (must be finite in (0, params_b={}))",
                req.params_b
            ));
        }
    }

    let objective_raw = req.objective.as_deref().unwrap_or("balanced");
    let objective = OptimizationObjective::parse(objective_raw)
        .ok_or_else(|| format!("unknown objective '{objective_raw}'"))?;

    let host_measured = if target.id == "intel-iris-xe-16g" {
        if let Some(hm) = &req.host_measurement {
            if let Some(tot) = hm.total_ram_bytes.filter(|&v| v > 0) {
                target.system_ram_bytes = tot;
                if let Some(avail) = hm.available_ram_bytes {
                    target.os_reserve_bytes = tot.saturating_sub(avail).min(tot);
                }
            }
            hm.total_ram_bytes.is_some() || hm.measured_eval_tok_s.is_some()
        } else {
            false
        }
    } else {
        false
    };

    let runtime_gib = if req.params_b <= 2.0 {
        0.15
    } else if req.params_b <= 16.0 {
        0.9
    } else {
        1.3
    };
    let default_name = match (experts, active_experts) {
        (Some(tot), Some(act)) if tot > 1 => {
            format!("moe-{}b-e{tot}-a{act}-{}", req.params_b, quant.as_str())
        }
        _ => format!("dense-{}b-{}", req.params_b, quant.as_str()),
    };
    let model_name = req
        .model_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| hints.and_then(|h| h.name.as_deref()))
        .unwrap_or(&default_name);

    let model = match experts {
        Some(tot) if tot > 1 => {
            let act = active_experts.unwrap_or_else(|| (tot / 8).clamp(1, 8).min(tot));
            moe_profile_for_quant(
                model_name,
                req.params_b,
                quant,
                tot,
                act,
                layers,
                kv_heads,
                head_dim,
                runtime_gib,
            )
        }
        _ => dense_profile_for_quant(
            model_name,
            req.params_b,
            quant,
            layers,
            kv_heads,
            head_dim,
            runtime_gib,
        ),
    };

    let mut rec = recommend_config(
        &target,
        &model,
        req.context,
        req.concurrent_agents,
        objective,
        req.on_battery,
    );
    if quant.requires_blackwell_nvfp4() && !target.nvfp4_hardware {
        rec.notes
            .push("NVFP4 requested on target without Blackwell NVFP4 hardware kernels".into());
    }
    if let Some(ctx_max) = hints.and_then(|h| h.context_length) {
        if req.context > ctx_max {
            rec.notes.push(format!(
                "Requested context ({}) exceeds GGUF header max context_length ({ctx_max})",
                req.context
            ));
        }
    }

    let kv_for_layers = rec.selected_kv_quant.unwrap_or(KvQuant::Q8_0);
    let layer_plan = plan_dense_layers(
        &target,
        &model,
        req.context,
        kv_for_layers,
        req.concurrent_agents,
    );

    let expert_sim = if model.is_moe {
        let per_expert_bytes =
            (model.routed_expert_bytes / (model.total_experts_per_layer as u64).max(1)).max(1);
        let kv_bytes = model.kv_cache_bytes(req.context, kv_for_layers);
        let cache_slots = if target.unified_memory {
            model
                .total_experts_per_layer
                .min(model.active_experts_per_token.saturating_mul(4).max(4))
        } else {
            let vram_left = target
                .dedicated_vram_bytes
                .saturating_sub(model.attention_and_shared_bytes)
                .saturating_sub(kv_bytes)
                .saturating_sub(model.runtime_buffer_bytes);
            ((vram_left / per_expert_bytes) as usize).clamp(
                model.active_experts_per_token,
                model.total_experts_per_layer,
            )
        };
        let trace = generate_skewed_moe_trace(
            model.total_experts_per_layer,
            model.active_experts_per_token,
            96,
        );
        let bw = if target.pcie_bw_gbs > 0.0 {
            target.pcie_bw_gbs
        } else {
            target.ram_bw_gbs
        };
        let static_sim = simulate_expert_cache(
            &trace,
            cache_slots,
            per_expert_bytes,
            bw,
            ExpertCachePolicy::Static,
        );
        let lru_sim = simulate_expert_cache(
            &trace,
            cache_slots,
            per_expert_bytes,
            bw,
            ExpertCachePolicy::Lru,
        );
        let pred_sim = simulate_expert_cache(
            &trace,
            cache_slots,
            per_expert_bytes,
            bw,
            ExpertCachePolicy::PredictivePrefetch,
        );
        json!({
            "active_experts_per_token": model.active_experts_per_token,
            "total_experts_per_layer": model.total_experts_per_layer,
            "cache_slots": lru_sim.cache_slots,
            "policy": lru_sim.policy.as_str(),
            "hit_rate": lru_sim.hit_rate,
            "hits": lru_sim.hits,
            "misses": lru_sim.misses,
            "total_accesses": lru_sim.total_accesses,
            "total_bytes_transferred_mib": lru_sim.total_bytes_transferred as f64 / MIB,
            "est_pcie_transfer_ms": lru_sim.est_pcie_transfer_ms,
            "routing_preserved": lru_sim.routing_preserved && static_sim.routing_preserved && pred_sim.routing_preserved,
            "policies": [
                static_sim.to_json(),
                lru_sim.to_json(),
                pred_sim.to_json(),
            ],
            "provenance": Provenance::Simulated.as_str(),
            "measured": false,
            "simulated": true,
        })
    } else {
        Value::Null
    };

    let (speculative_enabled, speculative_estimate) = match req.speculative_draft_b {
        Some(draft_b) => {
            let active_frac = if model.is_moe {
                (model.attention_and_shared_bytes + model.active_expert_bytes_per_token) as f64
                    / model.total_weight_bytes.max(1) as f64
            } else {
                1.0
            };
            let active_b = (req.params_b * active_frac).max(0.1);
            let draft_cost_ratio = (draft_b / active_b).clamp(0.03, 0.90);
            let acceptance_rate =
                (0.86 - 0.12 * (1.0 - (draft_b / req.params_b).min(1.0))).clamp(0.55, 0.88);
            let is_moe_offloaded = model.is_moe
                && rec
                    .memory_plan
                    .as_ref()
                    .is_some_and(|p| p.placement_ram_bytes > 0);
            let mut est = estimate_speculative_speedup(&SpeculativeConfig {
                draft_tokens_k: 4,
                acceptance_rate,
                draft_cost_ratio,
                is_moe_offloaded,
            });
            if req.on_battery {
                est.recommended = false;
                est.warning = Some(
                    "Battery mode active: speculative decoding disabled to cap sustained power"
                        .into(),
                );
            }
            let enabled = rec.feasible && est.recommended && !req.on_battery;
            (
                enabled,
                json!({
                    "draft_params_b": draft_b,
                    "draft_tokens_k": 4,
                    "acceptance_rate_assumed": acceptance_rate,
                    "expected_tokens_per_verify": est.expected_tokens_per_verify,
                    "est_step_cost_ratio": est.est_step_cost_ratio,
                    "net_speedup_est": est.net_speedup_est,
                    "recommended": est.recommended,
                    "warning": est.warning,
                    "provenance": Provenance::Simulated.as_str(),
                    "measured": est.measured,
                    "simulated": est.simulated,
                }),
            )
        }
        None => (rec.speculative_enabled, Value::Null),
    };

    let target_provenance = if host_measured && target.id == "intel-iris-xe-16g" {
        Provenance::Measured
    } else {
        Provenance::Simulated
    };

    Ok(json!({
        "target": target.id,
        "target_label": target.label,
        "target_provenance": target_provenance.as_str(),
        "model": model.name,
        "quant": quant.as_str(),
        "is_moe": model.is_moe,
        "objective": rec.objective.as_str(),
        "feasible": rec.feasible,
        "selected_kv_quant": rec.selected_kv_quant.map(|q| q.as_str()),
        "speculative_enabled": speculative_enabled,
        "speculative_estimate": speculative_estimate,
        "memory_plan": rec.memory_plan.as_ref().map(|p| p.to_json()),
        "layer_plan": {
            "total_layers": layer_plan.total_layers,
            "vram_layers": layer_plan.vram_layers,
            "ram_layers": layer_plan.ram_layers,
            "ssd_layers": layer_plan.ssd_layers,
            "async_prefetch_possible": layer_plan.async_prefetch_possible,
            "all_layers_accounted": layer_plan.all_layers_accounted,
            "provenance": Provenance::Estimated.as_str(),
            "measured": layer_plan.measured,
            "simulated": layer_plan.simulated,
        },
        "expert_sim": expert_sim,
        "gguf_applied": hints.map(|h| json!({
            "architecture": h.architecture,
            "block_count": h.block_count,
            "context_length": h.context_length,
            "kv_heads": h.kv_heads,
            "head_dim": h.head_dim,
            "expert_count": h.expert_count,
            "expert_used_count": h.expert_used_count,
            "file_type": h.file_type,
            "provenance": Provenance::Measured.as_str(),
        })),
        "host_telemetry": req.host_measurement.as_ref().map(|hm| json!({
            "total_ram_bytes": hm.total_ram_bytes,
            "available_ram_bytes": hm.available_ram_bytes,
            "measured_model": hm.measured_model,
            "measured_eval_tok_s": hm.measured_eval_tok_s,
            "gguf_blob_bytes": hm.gguf_blob_bytes,
            "provenance": Provenance::Measured.as_str(),
            "measured": true,
        })),
        "rejected_candidates": rec.rejected_candidates,
        "notes": rec.notes,
        "provenance": Provenance::Simulated.as_str(),
        "measured": false,
        "simulated": true,
    }))
}

pub fn validated_qwen05b_backend_config() -> Value {
    json!({
        "model": "qwen2.5:0.5b",
        "backend": "ollama",
        "loopback_only": true,
        "shield_action": "net.request",
        "validated_flags": {
            "num_ctx": 2048,
            "num_predict": 256,
            "num_parallel": 1,
            "max_loaded_models": 1,
            "no_cloud": true
        },
        "provenance": "verified_config",
    })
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
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "max-decode-speed" => Some(Self::MaxDecodeSpeed),
            "min-memory" => Some(Self::MinMemory),
            "max-context" => Some(Self::MaxContext),
            "max-quality" => Some(Self::MaxQuality),
            "balanced" => Some(Self::Balanced),
            _ => None,
        }
    }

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

    #[test]
    fn all_six_hardware_profiles_plan_honestly_without_equating_ram_to_vram() {
        let presets = HardwareTarget::all_presets();
        assert_eq!(presets.len(), 6);
        let expected_ids = [
            "intel-iris-xe-16g",
            "rtx-5080-laptop-32g",
            "rtx-5080-laptop-64g",
            "rtx-5080-laptop-96g",
            "rtx-spark-64g",
            "rtx-spark-128g",
        ];
        for id in expected_ids {
            let t = HardwareTarget::from_id(id).expect("preset must resolve");
            let out = compute_aie_plan(&AiePlanRequest {
                target: id.to_string(),
                params_b: 0.5,
                quant: "q4_k_m".into(),
                context: 2048,
                layers: Some(24),
                kv_heads: Some(2),
                head_dim: Some(64),
                speculative_draft_b: Some(0.1),
                ..Default::default()
            })
            .unwrap();
            assert_eq!(out["target"], id);
            assert_eq!(out["feasible"], true);
            assert_eq!(out["measured"], false);
            assert_eq!(out["simulated"], true);
            assert_eq!(out["layer_plan"]["all_layers_accounted"], true);
            if t.unified_memory {
                assert_eq!(out["memory_plan"]["placement_vram_gib"], 0.0);
                assert_eq!(out["layer_plan"]["vram_layers"], 0);
            } else {
                assert!(out["memory_plan"]["placement_vram_gib"].as_f64().unwrap() > 0.0);
            }
        }
    }

    #[test]
    fn compute_aie_plan_wires_gguf_moe_routing_and_speculative_speedup() {
        let out = compute_aie_plan(&AiePlanRequest {
            target: "rtx-5080-laptop-64g".into(),
            params_b: 30.0,
            quant: "q4_k_m".into(),
            context: 8192,
            experts: Some(128),
            active_experts: Some(8),
            speculative_draft_b: Some(0.5),
            objective: Some("max-decode-speed".into()),
            gguf: Some(GgufPlanHints {
                architecture: Some("qwen3moe".into()),
                name: Some("Qwen3-30B-A3B".into()),
                block_count: Some(48),
                context_length: Some(32768),
                embedding_length: Some(2048),
                kv_heads: Some(4),
                head_dim: Some(128),
                expert_count: Some(128),
                expert_used_count: Some(8),
                file_type: Some("Q4_K_M".into()),
            }),
            ..Default::default()
        })
        .unwrap();

        assert_eq!(out["feasible"], true);
        assert_eq!(out["is_moe"], true);
        assert_eq!(out["expert_sim"]["routing_preserved"], true);
        assert_eq!(out["expert_sim"]["active_experts_per_token"], 8);
        assert_eq!(out["expert_sim"]["total_experts_per_layer"], 128);
        assert_eq!(out["expert_sim"]["simulated"], true);
        assert_eq!(out["expert_sim"]["measured"], false);
        assert_eq!(out["speculative_estimate"]["simulated"], true);
        assert_eq!(out["speculative_estimate"]["measured"], false);
        // MoE offloaded to RAM should penalize speculative decoding and keep it off.
        assert_eq!(out["speculative_enabled"], false);
        assert_eq!(out["gguf_applied"]["head_dim"], 128);
        assert_eq!(out["gguf_applied"]["provenance"], "measured");
    }

    #[test]
    fn compute_aie_plan_rejects_invalid_and_zero_configs() {
        assert!(compute_aie_plan(&AiePlanRequest {
            params_b: 0.0,
            ..Default::default()
        })
        .is_err());
        assert!(compute_aie_plan(&AiePlanRequest {
            params_b: f64::NAN,
            ..Default::default()
        })
        .is_err());
        assert!(compute_aie_plan(&AiePlanRequest {
            context: 0,
            ..Default::default()
        })
        .is_err());
        assert!(compute_aie_plan(&AiePlanRequest {
            layers: Some(0),
            ..Default::default()
        })
        .is_err());
        assert!(compute_aie_plan(&AiePlanRequest {
            experts: Some(8),
            active_experts: Some(16),
            ..Default::default()
        })
        .is_err());
        assert!(compute_aie_plan(&AiePlanRequest {
            params_b: 1.5,
            speculative_draft_b: Some(2.0),
            ..Default::default()
        })
        .is_err());
        assert!(compute_aie_plan(&AiePlanRequest {
            target: "unknown-gpu".into(),
            ..Default::default()
        })
        .is_err());
        assert!(compute_aie_plan(&AiePlanRequest {
            quant: "invalid-q".into(),
            ..Default::default()
        })
        .is_err());
    }
}
