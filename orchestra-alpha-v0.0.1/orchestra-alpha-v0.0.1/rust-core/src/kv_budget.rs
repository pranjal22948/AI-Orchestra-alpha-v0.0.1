//! Architecture-aware KV-cache and context memory budgeting.
//! Estimates are conservative planning bounds, not guarantees of successful loading.
#![allow(dead_code)]

use serde_json::{json, Value};

#[derive(Clone, Debug)]
pub struct ModelArchMeta {
    pub layers: u64,
    pub kv_heads: u64,
    pub head_dim: u64,
    /// Bytes per KV cache element (e.g., 2.0 for FP16/BF16, 1.0 for Q8_0, 0.5625 for Q4_0).
    pub kv_bytes_per_elem: f64,
    pub weight_mib: u64,
    pub runtime_overhead_mib: u64,
}

#[derive(Clone, Debug)]
pub struct KvBudgetEstimate {
    pub configured_context_tokens: u64,
    pub parallel_slots: u64,
    pub per_slot_kv_mib: u64,
    pub kv_cache_mib: u64,
    pub total_estimated_mib: u64,
    pub fits_vram: bool,
    pub fits_combined: bool,
    pub conservative_fallback: bool,
    pub note: String,
}

impl KvBudgetEstimate {
    pub fn to_json(&self) -> Value {
        json!({
            "configured_context_tokens": self.configured_context_tokens,
            "parallel_slots": self.parallel_slots,
            "per_slot_kv_mib": self.per_slot_kv_mib,
            "kv_cache_mib": self.kv_cache_mib,
            "total_estimated_mib": self.total_estimated_mib,
            "fits_vram": self.fits_vram,
            "fits_combined": self.fits_combined,
            "conservative_fallback": self.conservative_fallback,
            "note": self.note
        })
    }
}

/// Exact KV-cache size in MiB (rounded up):
/// 2 (K + V) * layers * kv_heads * head_dim * context_tokens * parallel_slots * bytes_per_elem
pub fn estimate_kv_cache_mib(
    meta: &ModelArchMeta,
    context_tokens: u64,
    parallel_slots: u64,
) -> u64 {
    if meta.layers == 0
        || meta.kv_heads == 0
        || meta.head_dim == 0
        || context_tokens == 0
        || parallel_slots == 0
        || !meta.kv_bytes_per_elem.is_finite()
        || meta.kv_bytes_per_elem <= 0.0
    {
        return 0;
    }
    let elements = 2.0
        * (meta.layers as f64)
        * (meta.kv_heads as f64)
        * (meta.head_dim as f64)
        * (context_tokens as f64)
        * (parallel_slots as f64);
    let bytes = elements * meta.kv_bytes_per_elem;
    let mib = (bytes / 1_048_576.0).ceil();
    if !mib.is_finite() || mib <= 0.0 || mib >= u64::MAX as f64 {
        u64::MAX
    } else {
        mib as u64
    }
}

/// Conservative fallback KV estimate when architecture metadata is unavailable.
pub fn estimate_fallback_kv_mib(weight_mib: u64, context_tokens: u64, parallel_slots: u64) -> u64 {
    if context_tokens == 0 || parallel_slots == 0 {
        return 0;
    }
    // Scale conservatively: ~128 MiB per 4K slot for <=6 GiB weights, ~256 MiB for <=12 GiB, ~512 MiB above.
    let base_per_4k = if weight_mib <= 6144 {
        128.0
    } else if weight_mib <= 12288 {
        256.0
    } else {
        512.0
    };
    let factor = (context_tokens as f64 / 4096.0).max(0.25);
    let mib = (base_per_4k * factor * (parallel_slots as f64)).ceil();
    if !mib.is_finite() || mib <= 0.0 || mib >= u64::MAX as f64 {
        u64::MAX
    } else {
        mib as u64
    }
}

pub fn evaluate_context_budget(
    meta: Option<&ModelArchMeta>,
    weight_mib: u64,
    context_tokens: u64,
    parallel_slots: u64,
    usable_vram_mib: u64,
    usable_ram_mib: u64,
) -> KvBudgetEstimate {
    let runtime_overhead_mib = meta.map_or_else(
        || if weight_mib < 10240 { 2048 } else { 4096 },
        |m| m.runtime_overhead_mib,
    );
    let (per_slot_kv_mib, kv_cache_mib, conservative_fallback) = match meta {
        Some(m) => (
            estimate_kv_cache_mib(m, context_tokens, 1),
            estimate_kv_cache_mib(m, context_tokens, parallel_slots),
            false,
        ),
        None => (
            estimate_fallback_kv_mib(weight_mib, context_tokens, 1),
            estimate_fallback_kv_mib(weight_mib, context_tokens, parallel_slots),
            true,
        ),
    };
    let weight_plus_kv = weight_mib.checked_add(kv_cache_mib);
    let total_checked = weight_plus_kv.and_then(|v| v.checked_add(runtime_overhead_mib));
    let total_estimated_mib = total_checked.unwrap_or(u64::MAX);
    let fits_vram = weight_plus_kv.is_some_and(|wk| usable_vram_mib >= wk)
        && usable_ram_mib >= runtime_overhead_mib;
    let fits_combined = total_checked.is_some_and(|tot| {
        usable_vram_mib
            .checked_add(usable_ram_mib)
            .is_some_and(|avail| avail >= tot)
    });
    let note = if conservative_fallback {
        "Conservative fallback estimate (no model architecture metadata); configured capacity does not guarantee successful loading."
    } else {
        "Architecture-based estimate; configured context capacity differs from actual engine allocations and does not guarantee loading."
    };

    KvBudgetEstimate {
        configured_context_tokens: context_tokens,
        parallel_slots,
        per_slot_kv_mib,
        kv_cache_mib,
        total_estimated_mib,
        fits_vram,
        fits_combined,
        conservative_fallback,
        note: note.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn architecture_kv_estimate_scales_with_precision_and_slots() {
        let meta_fp16 = ModelArchMeta {
            layers: 36,
            kv_heads: 8,
            head_dim: 128,
            kv_bytes_per_elem: 2.0,
            weight_mib: 5630,
            runtime_overhead_mib: 2048,
        };
        let fp16_1 = estimate_kv_cache_mib(&meta_fp16, 4096, 1);
        let fp16_4 = estimate_kv_cache_mib(&meta_fp16, 4096, 4);
        assert_eq!(fp16_1, 576);
        assert_eq!(fp16_4, 2304);

        let mut meta_q8 = meta_fp16.clone();
        meta_q8.kv_bytes_per_elem = 1.0;
        assert_eq!(estimate_kv_cache_mib(&meta_q8, 4096, 1), 288);
    }

    #[test]
    fn fallback_budget_is_conservative_and_honest() {
        let est = evaluate_context_budget(None, 5630, 8192, 2, 11264, 16384);
        assert!(est.conservative_fallback);
        assert_eq!(est.per_slot_kv_mib, 256);
        assert_eq!(est.kv_cache_mib, 512);
        assert!(est.fits_vram);
        assert!(est.note.contains("does not guarantee"));
    }

    #[test]
    fn kv_budget_overflow_never_reports_fit() {
        let est = evaluate_context_budget(None, u64::MAX - 10, 8192, 4, u64::MAX, u64::MAX);
        assert!(!est.fits_vram);
        assert!(!est.fits_combined);
    }
}
