//! Engine capability verification, OS/GPU-aware routing (Linux Blackwell -> Basalt,
//! Windows / non-Blackwell -> llama.cpp), and unified hybrid RAM+VRAM MoE admission planner.
#![allow(dead_code)]

use crate::resource::HardwareProfile;
use serde_json::{json, Value};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineKind {
    Basalt,
    LlamaCpp,
    Mock,
}

impl EngineKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            EngineKind::Basalt => "Basalt",
            EngineKind::LlamaCpp => "llama.cpp",
            EngineKind::Mock => "mock",
        }
    }
}

#[derive(Clone, Debug)]
pub struct HybridOffloadInput {
    pub os: String,
    pub total_layers: u64,
    pub per_layer_expert_mib: u64,
    pub layer_sizes_mib: Option<Vec<u64>>,
    pub base_non_expert_mib: u64,
    pub available_ram_mib: Option<u64>,
    pub wsl_host_available_mib: Option<u64>,
    pub os_reserve_mib: u64,
    pub existing_ram_alloc_mib: u64,
    pub vram_free_mib: Option<u64>,
    pub existing_vram_alloc_mib: u64,
    pub kv_cache_mib: u64,
    pub compute_buffer_mib: u64,
    pub runtime_overhead_mib: u64,
    pub load_peak_extra_mib: u64,
    pub mmap_weights: bool,
    pub host_safety_margin_mib: u64,
    pub gpu_safety_margin_mib: u64,
}

pub fn is_blackwell_gpu(gpu_name: Option<&str>) -> bool {
    let Some(name) = gpu_name else {
        return false;
    };
    regex::Regex::new(r"(?i)\bRTX\s+50[0-9]{2}\b")
        .map(|re| re.is_match(name))
        .unwrap_or(false)
}

pub fn command_available(cmd: &str) -> bool {
    let probe = if cfg!(windows) { "where" } else { "which" };
    std::process::Command::new(probe)
        .arg(cmd)
        .output()
        .is_ok_and(|o| o.status.success())
}

pub fn probe_engine_version(cmd: &str) -> Option<String> {
    std::process::Command::new(cmd)
        .arg("--version")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            let s = String::from_utf8_lossy(&o.stdout);
            let line = s.lines().next().unwrap_or("").trim();
            if line.is_empty() {
                String::from_utf8_lossy(&o.stderr)
                    .lines()
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string()
            } else {
                line.to_string()
            }
        })
        .filter(|s| !s.is_empty())
}

pub fn probe_gpu_compute_cap() -> Option<String> {
    std::process::Command::new("nvidia-smi")
        .args([
            "-i",
            "0",
            "--query-gpu=compute_cap",
            "--format=csv,noheader",
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn select_engine(hw: &HardwareProfile, basalt_available: bool, llama_available: bool) -> Value {
    let blackwell_name = is_blackwell_gpu(hw.gpu_name.as_deref());
    let compute_cap = if hw.simulated {
        None
    } else {
        probe_gpu_compute_cap()
    };
    let blackwell_arch_verified = compute_cap.as_deref().is_some_and(|c| c.starts_with("12."));
    let native_linux = hw.os == "linux";
    let basalt_eligible = native_linux && (blackwell_arch_verified || blackwell_name);
    let basalt_version = if basalt_available && !hw.simulated {
        probe_engine_version("basalt")
    } else {
        None
    };
    let llama_version = if llama_available && !hw.simulated {
        probe_engine_version("llama-server")
    } else {
        None
    };

    let (selected, fallback, reason) = if basalt_eligible && basalt_available {
        (
            EngineKind::Basalt,
            if llama_available {
                Some(EngineKind::LlamaCpp)
            } else {
                None
            },
            if blackwell_arch_verified {
                "Native Linux + verified Blackwell sm_120 architecture and Basalt runtime detected"
            } else {
                "Native Linux + Blackwell GPU name detected and Basalt runtime available (architecture verification pending physical probe)"
            },
        )
    } else if basalt_eligible && llama_available {
        (
            EngineKind::LlamaCpp,
            None,
            "Native Linux + NVIDIA Blackwell detected, but Basalt runtime not found; falling back to llama.cpp without auto-launching Basalt packs",
        )
    } else if llama_available {
        let msg = if hw.os == "windows" {
            "Windows host detected; routing to llama.cpp (Basalt requires native Linux + Blackwell sm_120)"
        } else if hw.os == "wsl" {
            "WSL environment detected; routing to llama.cpp (Basalt requires native Linux + Blackwell sm_120)"
        } else {
            "Non-Blackwell Linux host detected; routing to llama.cpp (Basalt requires Blackwell sm_120)"
        };
        (EngineKind::LlamaCpp, None, msg)
    } else {
        (
            EngineKind::Mock,
            None,
            "No local inference engine binary detected; assessment/mock mode only",
        )
    };

    json!({
        "selected_engine": selected.as_str(),
        "fallback_engine": fallback.map(|e| e.as_str()),
        "reason": reason,
        "hardware_os": hw.os,
        "simulated_hardware": hw.simulated,
        "gpu_name": hw.gpu_name,
        "gpu_compute_cap": compute_cap,
        "blackwell_detected": blackwell_name || blackwell_arch_verified,
        "architecture_verified": blackwell_arch_verified || compute_cap.is_some(),
        "basalt_capabilities_verified": false,
        "auto_launch_incompatible_models": false,
        "capabilities": [
            {
                "engine": "Basalt",
                "eligible": basalt_eligible,
                "binary_detected": basalt_available,
                "version": basalt_version,
                "capabilities_verified": false,
                "requires_native_linux": true,
                "requires_blackwell_sm120": true,
                "formats": ["NVFP4 Basalt pack"],
                "quantizations": ["NVFP4"],
                "cancellation_support": "unverified",
                "context_allocation_behavior": "unverified",
                "supports_kv_quant": true,
                "supports_parallel_slots": true,
                "supports_reasoning_budget": false
            },
            {
                "engine": "llama.cpp",
                "eligible": true,
                "binary_detected": llama_available,
                "version": llama_version,
                "capabilities_verified": llama_version.is_some(),
                "requires_native_linux": false,
                "requires_blackwell_sm120": false,
                "formats": ["GGUF"],
                "quantizations": ["Q4_K_M", "Q5_K_M", "Q6_K", "Q8_0", "IQ4_XS"],
                "cancellation_support": "http_request_cancel",
                "context_allocation_behavior": "preallocated_kv_pool_not_freed_on_concurrency_drop",
                "supports_moe_tensor_offload": true,
                "supports_kv_quant": true,
                "supports_parallel_slots": true,
                "supports_reasoning_budget": false
            },
            {
                "engine": "mock",
                "eligible": true,
                "binary_detected": true,
                "version": "builtin-mock",
                "capabilities_verified": true,
                "formats": ["synthetic"],
                "quantizations": ["none"],
                "cancellation_support": "immediate",
                "context_allocation_behavior": "stateless",
                "supports_parallel_slots": true,
                "supports_reasoning_budget": false
            }
        ]
    })
}

fn checked_sum(vals: &[u64]) -> Option<u64> {
    let mut acc = 0u64;
    for &v in vals {
        acc = acc.checked_add(v)?;
    }
    Some(acc)
}

fn reject_plan(reason: &str, details: Value) -> Value {
    json!({
        "admitted": false,
        "fit_classification": "estimated",
        "fit_guarantee": "none_estimated_only",
        "rejection_reason": reason,
        "details": details,
        "advisory_only": true
    })
}

/// Unified hybrid RAM+VRAM admission planner for MoE models.
/// Accounts for host RAM, OS reserve, WSL host RAM, existing allocations, non-expert
/// tensors, KV cache, compute buffers, runtime overhead, load peak, mmap vs resident
/// weights, and per-layer architecture sizes where available.
pub fn plan_moe_offload_detailed(inp: &HybridOffloadInput) -> Value {
    let layer_sizes: Vec<u64> = match &inp.layer_sizes_mib {
        Some(v) => {
            if v.is_empty() || v.len() > 4096 {
                return reject_plan(
                    "heterogeneous layer_sizes_mib must contain 1..=4096 entries",
                    json!({"layer_count": v.len()}),
                );
            }
            if v.contains(&0) {
                return reject_plan(
                    "heterogeneous layer_sizes_mib contains a zero-size layer",
                    json!({"layer_count": v.len()}),
                );
            }
            v.clone()
        }
        None => {
            if inp.total_layers == 0 || inp.per_layer_expert_mib == 0 {
                return reject_plan(
                    "total_layers and per_layer_expert_mib must be > 0",
                    json!({"total_layers": inp.total_layers, "per_layer_expert_mib": inp.per_layer_expert_mib}),
                );
            }
            if inp.total_layers > 4096 {
                return reject_plan(
                    "total_layers exceeds safe bound (4096)",
                    json!({"total_layers": inp.total_layers}),
                );
            }
            vec![inp.per_layer_expert_mib; inp.total_layers as usize]
        }
    };
    let total_layers = layer_sizes.len() as u64;
    let Some(total_expert_mib) = checked_sum(&layer_sizes) else {
        return reject_plan(
            "integer overflow summing expert layer weights",
            json!({"total_layers": total_layers}),
        );
    };

    // Resolve effective available host RAM (fail closed on missing telemetry or WSL host RAM)
    let effective_ram_mib = if inp.os == "wsl" {
        match (inp.available_ram_mib, inp.wsl_host_available_mib) {
            (Some(guest), Some(host)) => guest.min(host),
            _ => {
                return reject_plan(
                    "WSL host and guest available RAM telemetry are both required",
                    json!({
                        "available_ram_mib": inp.available_ram_mib,
                        "wsl_host_available_mib": inp.wsl_host_available_mib
                    }),
                );
            }
        }
    } else {
        match inp.available_ram_mib {
            Some(a) => a,
            None => {
                return reject_plan(
                    "unknown host available RAM telemetry; refusing to assume unlimited capacity",
                    json!({"available_ram_mib": Value::Null}),
                );
            }
        }
    };

    let Some(host_fixed_reserve_mib) = checked_sum(&[
        inp.os_reserve_mib,
        inp.existing_ram_alloc_mib,
        inp.runtime_overhead_mib,
        inp.host_safety_margin_mib,
    ]) else {
        return reject_plan(
            "integer overflow computing host fixed RAM reserve",
            json!({}),
        );
    };

    if effective_ram_mib < host_fixed_reserve_mib {
        return reject_plan(
            "available host RAM is below OS reserve + runtime overhead + safety margin",
            json!({
                "effective_ram_mib": effective_ram_mib,
                "host_fixed_reserve_mib": host_fixed_reserve_mib
            }),
        );
    }

    let cpu_only = inp.vram_free_mib.is_none_or(|v| v == 0);
    let mut gpu_layers = 0u64;
    let mut gpu_expert_mib = 0u64;
    let mut gpu_fixed_mib = 0u64;
    let mut estimated_vram_used_mib = 0u64;
    let mut estimated_vram_free_mib = 0u64;

    if !cpu_only {
        let vram_free = inp.vram_free_mib.unwrap_or(0);
        let Some(fixed_gpu) = checked_sum(&[
            inp.existing_vram_alloc_mib,
            inp.base_non_expert_mib,
            inp.kv_cache_mib,
            inp.compute_buffer_mib,
            inp.gpu_safety_margin_mib,
        ]) else {
            return reject_plan(
                "integer overflow computing fixed GPU VRAM requirements",
                json!({}),
            );
        };
        if fixed_gpu > vram_free {
            return reject_plan(
                "fixed GPU allocations (existing + non-expert + KV + compute + margin) exceed available VRAM",
                json!({
                    "vram_free_mib": vram_free,
                    "fixed_gpu_required_mib": fixed_gpu
                }),
            );
        }
        gpu_fixed_mib = fixed_gpu;
        let expert_vram_budget = vram_free - fixed_gpu;
        for &sz in &layer_sizes {
            let Some(next) = gpu_expert_mib.checked_add(sz) else {
                return reject_plan("integer overflow accumulating GPU expert layers", json!({}));
            };
            if next <= expert_vram_budget {
                gpu_expert_mib = next;
                gpu_layers += 1;
            } else {
                break;
            }
        }
        let Some(used_vram) = checked_sum(&[
            inp.existing_vram_alloc_mib,
            inp.base_non_expert_mib,
            inp.kv_cache_mib,
            inp.compute_buffer_mib,
            gpu_expert_mib,
        ]) else {
            return reject_plan("integer overflow computing estimated VRAM usage", json!({}));
        };
        estimated_vram_used_mib = used_vram;
        estimated_vram_free_mib = vram_free.saturating_sub(used_vram);
    }

    let ram_layers = total_layers.saturating_sub(gpu_layers);
    let cpu_expert_mib = total_expert_mib.saturating_sub(gpu_expert_mib);
    let cpu_base_and_kv_mib = if cpu_only {
        match checked_sum(&[
            inp.base_non_expert_mib,
            inp.kv_cache_mib,
            inp.compute_buffer_mib,
        ]) {
            Some(v) => v,
            None => {
                return reject_plan("integer overflow computing CPU-only base/KV RAM", json!({}));
            }
        }
    } else {
        0
    };

    // Always use full conservative upper bound for load_peak_extra_mib unless
    // engine-specific physical measurements justify lower peak allocations.
    let load_peak_effective_mib = inp.load_peak_extra_mib;
    let Some(already_reserved_ram_mib) = inp.os_reserve_mib.checked_add(inp.existing_ram_alloc_mib)
    else {
        return reject_plan(
            "integer overflow computing already-reserved host RAM",
            json!({}),
        );
    };
    let Some(projected_new_ram_steady_mib) = checked_sum(&[
        inp.runtime_overhead_mib,
        inp.host_safety_margin_mib,
        cpu_base_and_kv_mib,
        cpu_expert_mib,
    ]) else {
        return reject_plan(
            "integer overflow computing projected steady-state RAM allocation",
            json!({}),
        );
    };
    let Some(steady_ram_required_mib) =
        already_reserved_ram_mib.checked_add(projected_new_ram_steady_mib)
    else {
        return reject_plan(
            "integer overflow computing steady-state host RAM",
            json!({}),
        );
    };
    let Some(projected_new_ram_peak_mib) =
        projected_new_ram_steady_mib.checked_add(load_peak_effective_mib)
    else {
        return reject_plan("integer overflow computing projected peak RAM", json!({}));
    };
    let Some(peak_ram_required_mib) =
        already_reserved_ram_mib.checked_add(projected_new_ram_peak_mib)
    else {
        return reject_plan("integer overflow computing peak load host RAM", json!({}));
    };

    if peak_ram_required_mib > effective_ram_mib {
        return reject_plan(
            "CPU-resident weights, overhead, and load peak exceed available host RAM budget",
            json!({
                "effective_ram_mib": effective_ram_mib,
                "steady_ram_required_mib": steady_ram_required_mib,
                "peak_ram_required_mib": peak_ram_required_mib,
                "cpu_expert_mib": cpu_expert_mib,
                "gpu_layers_possible": gpu_layers,
                "ram_layers_required": ram_layers
            }),
        );
    }

    let offload_pattern = if cpu_only || ram_layers == 0 {
        None
    } else if gpu_layers == 0 {
        Some(".ffn_.*_exps.=CPU".to_string())
    } else {
        let cpu_blocks: Vec<String> = (gpu_layers..total_layers).map(|i| i.to_string()).collect();
        Some(format!(
            r"blk\.({})\.ffn_.*_exps.=CPU",
            cpu_blocks.join("|")
        ))
    };

    json!({
        "admitted": true,
        "mode": if cpu_only { "cpu-only" } else if ram_layers == 0 { "gpu-resident" } else { "hybrid-vram-ram" },
        "fit_classification": "estimated",
        "fit_levels_distinction": {
            "estimated": "Static budget calculation from declared sizes and current telemetry; not a guaranteed allocation.",
            "observed": "Single-run measured peak memory on this hardware.",
            "validated_sustained": "Repeated multi-agent sustained run passing thermal, memory, and answer-completion gates."
        },
        "total_layers": total_layers,
        "gpu_layers": gpu_layers,
        "ram_layers": ram_layers,
        "heterogeneous_layer_metadata_used": inp.layer_sizes_mib.is_some(),
        "mmap_weights": inp.mmap_weights,
        "mmap_load_peak_policy": "conservative_upper_bound_not_halved",
        "memory_accounting_mib": {
            "effective_ram_mib": effective_ram_mib,
            "already_reserved_ram_mib": already_reserved_ram_mib,
            "projected_new_ram_steady_mib": projected_new_ram_steady_mib,
            "projected_new_ram_peak_mib": projected_new_ram_peak_mib,
            "os_reserve_mib": inp.os_reserve_mib,
            "existing_ram_alloc_mib": inp.existing_ram_alloc_mib,
            "runtime_overhead_mib": inp.runtime_overhead_mib,
            "host_safety_margin_mib": inp.host_safety_margin_mib,
            "cpu_expert_mib": cpu_expert_mib,
            "cpu_base_and_kv_mib": cpu_base_and_kv_mib,
            "steady_ram_required_mib": steady_ram_required_mib,
            "peak_ram_required_mib": peak_ram_required_mib,
            "estimated_ram_headroom_after_peak_mib": effective_ram_mib.saturating_sub(peak_ram_required_mib),
            "vram_free_input_mib": inp.vram_free_mib,
            "gpu_fixed_with_margin_mib": gpu_fixed_mib,
            "gpu_expert_mib": gpu_expert_mib,
            "estimated_vram_used_mib": estimated_vram_used_mib,
            "estimated_vram_free_mib": estimated_vram_free_mib
        },
        "estimated_vram_used_mib": estimated_vram_used_mib,
        "estimated_vram_free_mib": estimated_vram_free_mib,
        "llama_cpp_ot_flag": offload_pattern,
        "advisory_only": true
    })
}

/// Convenience CLI wrapper using live or supplied RAM/VRAM budgets.
pub fn plan_moe_offload(
    total_layers: u64,
    per_layer_expert_mib: u64,
    base_non_expert_mib: u64,
    vram_free_mib: u64,
    kv_cache_mib: u64,
    safety_headroom_mib: u64,
    available_ram_mib: Option<u64>,
) -> Value {
    plan_moe_offload_detailed(&HybridOffloadInput {
        os: std::env::consts::OS.to_string(),
        total_layers,
        per_layer_expert_mib,
        layer_sizes_mib: None,
        base_non_expert_mib,
        available_ram_mib,
        wsl_host_available_mib: None,
        os_reserve_mib: 6144,
        existing_ram_alloc_mib: 0,
        vram_free_mib: if vram_free_mib == 0 {
            None
        } else {
            Some(vram_free_mib)
        },
        existing_vram_alloc_mib: 0,
        kv_cache_mib,
        compute_buffer_mib: 512,
        runtime_overhead_mib: 1024,
        load_peak_extra_mib: 1024,
        mmap_weights: true,
        host_safety_margin_mib: 1024,
        gpu_safety_margin_mib: safety_headroom_mib,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelTopology {
    Dense,
    Moe,
}

impl ModelTopology {
    pub fn from_name(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "dense" => Some(Self::Dense),
            "moe" => Some(Self::Moe),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dense => "dense",
            Self::Moe => "moe",
        }
    }
}

/// Calibrate GPU layer count after observing actual physical VRAM allocation.
/// Never permits allocation above `target_usable_vram_mib`.
pub fn calibrate_layer_placement(
    estimated_vram_mib: u64,
    actual_vram_mib: u64,
    current_gpu_layers: u64,
    per_layer_mib: u64,
    target_usable_vram_mib: u64,
) -> Value {
    let ratio = if estimated_vram_mib > 0 {
        ((actual_vram_mib as f64 / estimated_vram_mib as f64) * 1000.0).round() / 1000.0
    } else {
        1.0
    };
    let overshoot_mib = actual_vram_mib.saturating_sub(target_usable_vram_mib);
    let calibrated_layers = if overshoot_mib == 0 {
        current_gpu_layers
    } else if per_layer_mib == 0 {
        0
    } else {
        let drop_layers = overshoot_mib.div_ceil(per_layer_mib);
        current_gpu_layers.saturating_sub(drop_layers)
    };
    json!({
        "estimated_vram_mib": estimated_vram_mib,
        "actual_vram_mib": actual_vram_mib,
        "target_usable_vram_mib": target_usable_vram_mib,
        "calibration_ratio": ratio,
        "overshoot_mib": overshoot_mib,
        "within_target_budget": overshoot_mib == 0,
        "previous_gpu_layers": current_gpu_layers,
        "calibrated_gpu_layers": calibrated_layers,
        "oom_recovery_triggered": overshoot_mib > 0
    })
}

/// Plan dense or MoE hybrid placement strictly inside a ConstrainedTargetProfile
/// (e.g., A100 40GB constrained to RTX 5080 Laptop 14 GiB usable VRAM / 26 GiB RAM).
#[allow(clippy::too_many_arguments)]
pub fn plan_constrained_placement(
    physical_hw: &HardwareProfile,
    target: &crate::resource::ConstrainedTargetProfile,
    topology: ModelTopology,
    total_layers: u64,
    per_layer_mib: u64,
    layer_sizes_mib: Option<Vec<u64>>,
    base_non_expert_mib: u64,
    kv_cache_mib: u64,
    actual_vram_observed_mib: Option<u64>,
) -> Value {
    let (capped_hw, constraint_report) =
        crate::resource::apply_resource_constraint(physical_hw, target);
    let uniform_assumption = layer_sizes_mib.is_none();
    let plan = plan_moe_offload_detailed(&HybridOffloadInput {
        os: capped_hw.os.clone(),
        total_layers,
        per_layer_expert_mib: per_layer_mib,
        layer_sizes_mib,
        base_non_expert_mib,
        available_ram_mib: capped_hw.available_ram_mib,
        wsl_host_available_mib: capped_hw.host_available_mib,
        os_reserve_mib: target.os_ram_reserve_mib,
        existing_ram_alloc_mib: 0,
        vram_free_mib: capped_hw.gpu_free_vram_mib,
        existing_vram_alloc_mib: 0,
        kv_cache_mib,
        compute_buffer_mib: 512,
        runtime_overhead_mib: 1024,
        load_peak_extra_mib: 1024,
        mmap_weights: true,
        host_safety_margin_mib: 512,
        gpu_safety_margin_mib: 0, // target.usable_vram_budget_mib already subtracts 2 GiB reserve
    });

    let admitted = plan["admitted"].as_bool().unwrap_or(false);
    let gpu_layers = plan["gpu_layers"].as_u64().unwrap_or(0);
    let est_vram = plan["estimated_vram_used_mib"].as_u64().unwrap_or(0);
    let llama_flags = if !admitted {
        vec![]
    } else {
        match topology {
            ModelTopology::Dense => vec!["-ngl".to_string(), gpu_layers.to_string()],
            ModelTopology::Moe => {
                if gpu_layers >= total_layers {
                    vec!["-ngl".to_string(), "99".to_string()]
                } else {
                    vec![
                        "-ngl".to_string(),
                        "99".to_string(),
                        "-ot".to_string(),
                        format!(
                            "blk\\.({}..{})\\.ffn_.*_exps\\.weight=CPU",
                            gpu_layers,
                            total_layers.saturating_sub(1)
                        ),
                    ]
                }
            }
        }
    };
    let calibration = actual_vram_observed_mib.map(|actual| {
        calibrate_layer_placement(
            est_vram,
            actual,
            gpu_layers,
            per_layer_mib,
            target.usable_vram_budget_mib,
        )
    });
    json!({
        "admitted": admitted,
        "topology": topology.as_str(),
        "uniform_layer_assumption": uniform_assumption,
        "constraint": constraint_report,
        "placement_plan": plan,
        "llama_cpp_flags": llama_flags,
        "calibration": calibration,
        "performance_equivalence_claim": "NONE: simulated resource constraint only; not RTX 5080 performance proof"
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resource::simulation_profile;

    fn base_input() -> HybridOffloadInput {
        HybridOffloadInput {
            os: "linux".into(),
            total_layers: 40,
            per_layer_expert_mib: 455,
            layer_sizes_mib: None,
            base_non_expert_mib: 2650,
            available_ram_mib: Some(48000),
            wsl_host_available_mib: None,
            os_reserve_mib: 6144,
            existing_ram_alloc_mib: 0,
            vram_free_mib: Some(14912),
            existing_vram_alloc_mib: 0,
            kv_cache_mib: 600,
            compute_buffer_mib: 512,
            runtime_overhead_mib: 1024,
            load_peak_extra_mib: 1024,
            mmap_weights: true,
            host_safety_margin_mib: 1024,
            gpu_safety_margin_mib: 600,
        }
    }

    #[test]
    fn linux_blackwell_selects_basalt_when_available_and_falls_back_otherwise() {
        let legion = simulation_profile("legion-32").unwrap();
        let with_basalt = select_engine(&legion, true, true);
        assert_eq!(with_basalt["selected_engine"], "Basalt");
        assert_eq!(with_basalt["fallback_engine"], "llama.cpp");
        assert_eq!(with_basalt["blackwell_detected"], true);
        assert_eq!(with_basalt["basalt_capabilities_verified"], false);

        let without_basalt = select_engine(&legion, false, true);
        assert_eq!(without_basalt["selected_engine"], "llama.cpp");
    }

    #[test]
    fn windows_and_non_blackwell_linux_select_llama_cpp() {
        let win = simulation_profile("cpu-16").unwrap();
        let win_sel = select_engine(&win, true, true);
        assert_eq!(win_sel["selected_engine"], "llama.cpp");
        assert_eq!(win_sel["blackwell_detected"], false);

        let mut t4 = simulation_profile("legion-32").unwrap();
        t4.gpu_name = Some("Tesla T4".into());
        let t4_sel = select_engine(&t4, true, true);
        assert_eq!(t4_sel["selected_engine"], "llama.cpp");
        assert_eq!(t4_sel["blackwell_detected"], false);
    }

    #[test]
    fn moe_offload_planner_t4_and_legion32() {
        let t4 = plan_moe_offload_detailed(&base_input());
        assert_eq!(t4["admitted"], true);
        assert_eq!(t4["mode"], "hybrid-vram-ram");
        assert_eq!(t4["fit_classification"], "estimated");
        assert_eq!(t4["gpu_layers"], 23);
        assert_eq!(t4["ram_layers"], 17);
        assert!(t4["llama_cpp_ot_flag"].as_str().unwrap().contains("23|24"));

        let mut leg = base_input();
        leg.available_ram_mib = Some(24576);
        leg.vram_free_mib = Some(14336);
        let leg_plan = plan_moe_offload_detailed(&leg);
        assert_eq!(leg_plan["admitted"], true);
        assert_eq!(leg_plan["gpu_layers"], 21);
    }

    #[test]
    fn moe_offload_cpu_only_unknown_wsl_insufficient_and_overflow() {
        // CPU-only
        let mut cpu = base_input();
        cpu.vram_free_mib = None;
        cpu.available_ram_mib = Some(48000);
        let cpu_plan = plan_moe_offload_detailed(&cpu);
        assert_eq!(cpu_plan["admitted"], true);
        assert_eq!(cpu_plan["mode"], "cpu-only");
        assert_eq!(cpu_plan["gpu_layers"], 0);
        assert_eq!(cpu_plan["ram_layers"], 40);

        // Unknown telemetry fails closed
        let mut unk = base_input();
        unk.available_ram_mib = None;
        assert_eq!(plan_moe_offload_detailed(&unk)["admitted"], false);

        // WSL missing host RAM fails closed
        let mut wsl = base_input();
        wsl.os = "wsl".into();
        wsl.wsl_host_available_mib = None;
        assert_eq!(plan_moe_offload_detailed(&wsl)["admitted"], false);

        // WSL with tight host RAM rejects
        wsl.wsl_host_available_mib = Some(10000);
        assert_eq!(plan_moe_offload_detailed(&wsl)["admitted"], false);

        // Insufficient RAM
        let mut low_ram = base_input();
        low_ram.available_ram_mib = Some(10000);
        assert_eq!(plan_moe_offload_detailed(&low_ram)["admitted"], false);

        // Insufficient VRAM for fixed allocations
        let mut low_vram = base_input();
        low_vram.vram_free_mib = Some(2000);
        assert_eq!(plan_moe_offload_detailed(&low_vram)["admitted"], false);

        // Heterogeneous layer sizes (valid + invalid zero-size rejected)
        let mut hetero = base_input();
        hetero.layer_sizes_mib = Some(vec![200, 800, 400, 600]);
        let h_plan = plan_moe_offload_detailed(&hetero);
        assert_eq!(h_plan["admitted"], true);
        assert_eq!(h_plan["heterogeneous_layer_metadata_used"], true);
        assert_eq!(h_plan["gpu_layers"], 4);
        assert_eq!(
            h_plan["mmap_load_peak_policy"],
            "conservative_upper_bound_not_halved"
        );

        let mut bad_hetero = base_input();
        bad_hetero.layer_sizes_mib = Some(vec![400, 0, 400]);
        assert_eq!(plan_moe_offload_detailed(&bad_hetero)["admitted"], false);

        // Integer overflow rejected cleanly
        let mut ovf = base_input();
        ovf.base_non_expert_mib = u64::MAX;
        assert_eq!(plan_moe_offload_detailed(&ovf)["admitted"], false);
    }

    #[test]
    fn rtx5080_constrained_dense_moe_calibration_and_oom_recovery() {
        let a100 = HardwareProfile {
            name: "colab-a100-40gb".into(),
            os: "linux".into(),
            cpu: Some("Intel Xeon".into()),
            total_ram_mib: Some(85000),
            available_ram_mib: Some(78000),
            disk_free_gib: Some(150.0),
            gpu_name: Some("NVIDIA A100-SXM4-40GB".into()),
            gpu_total_vram_mib: Some(40960),
            gpu_free_vram_mib: Some(39500),
            gpu_temp_c: Some(58),
            cpu_temp_c: Some(52),
            psi_full: Some(0.0),
            headless: true,
            host_available_mib: None,
            telemetry_age_secs: Some(0.0),
            simulated: false,
        };
        let target =
            crate::resource::constrained_profile("a100-40g-constrained-to-rtx5080").unwrap();

        // 1. MoE model (40 layers * 455 MiB) under RTX 5080 14 GiB usable VRAM -> hybrid GPU+CPU
        let moe = plan_constrained_placement(
            &a100,
            &target,
            ModelTopology::Moe,
            40,
            455,
            None,
            2650,
            1024,
            Some(15200), // simulate 864 MiB overshoot above 14336 MiB -> triggers OOM calibration
        );
        assert_eq!(moe["admitted"], true);
        let gl = moe["placement_plan"]["gpu_layers"].as_u64().unwrap();
        assert!(gl < 40);
        assert!(moe["llama_cpp_flags"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f.as_str() == Some("-ot")));
        assert_eq!(moe["calibration"]["oom_recovery_triggered"], true);
        assert!(
            moe["calibration"]["calibrated_gpu_layers"]
                .as_u64()
                .unwrap()
                < gl
        );

        // 2. Dense model generates -ngl flag
        let dense = plan_constrained_placement(
            &a100,
            &target,
            ModelTopology::Dense,
            32,
            320,
            None,
            1800,
            1024,
            Some(13100),
        );
        assert_eq!(dense["admitted"], true);
        assert_eq!(dense["llama_cpp_flags"][0], "-ngl");
        assert_eq!(dense["calibration"]["within_target_budget"], true);

        // 3. Model exceeding 14 GiB fixed VRAM is rejected even on physical 40 GiB A100!
        let too_big_vram = plan_constrained_placement(
            &a100,
            &target,
            ModelTopology::Dense,
            32,
            400,
            None,
            14500,
            1024,
            None,
        );
        assert_eq!(too_big_vram["admitted"], false);
    }
}
