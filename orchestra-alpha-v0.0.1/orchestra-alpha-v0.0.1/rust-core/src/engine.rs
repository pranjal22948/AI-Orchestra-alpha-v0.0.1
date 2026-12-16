//! Engine capability abstraction, OS/GPU-aware routing (Linux Blackwell -> Basalt,
//! Windows / non-Blackwell -> llama.cpp), and MoE hybrid VRAM+RAM layer-split planner.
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

pub fn select_engine(hw: &HardwareProfile, basalt_available: bool, llama_available: bool) -> Value {
    let blackwell = is_blackwell_gpu(hw.gpu_name.as_deref());
    let native_linux = hw.os == "linux";
    let basalt_eligible = native_linux && blackwell;

    let (selected, fallback, reason) = if basalt_eligible && basalt_available {
        (
            EngineKind::Basalt,
            if llama_available {
                Some(EngineKind::LlamaCpp)
            } else {
                None
            },
            "Native Linux + NVIDIA Blackwell detected and Basalt runtime available",
        )
    } else if basalt_eligible && llama_available {
        (
            EngineKind::LlamaCpp,
            None,
            "Native Linux + NVIDIA Blackwell detected, but Basalt runtime not found; falling back to llama.cpp",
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
        "gpu_name": hw.gpu_name,
        "blackwell_detected": blackwell,
        "capabilities": [
            {
                "engine": "Basalt",
                "eligible": basalt_eligible,
                "binary_detected": basalt_available,
                "requires_native_linux": true,
                "requires_blackwell_sm120": true,
                "formats": ["NVFP4 Basalt pack"],
                "supports_kv_quant": true,
                "supports_parallel_slots": true
            },
            {
                "engine": "llama.cpp",
                "eligible": true,
                "binary_detected": llama_available,
                "requires_native_linux": false,
                "requires_blackwell_sm120": false,
                "formats": ["GGUF"],
                "supports_moe_tensor_offload": true,
                "supports_kv_quant": true,
                "supports_parallel_slots": true
            },
            {
                "engine": "mock",
                "eligible": true,
                "binary_detected": true,
                "formats": ["synthetic"],
                "supports_parallel_slots": true
            }
        ]
    })
}

/// Plans how many MoE expert layers safely fit into GPU VRAM vs system RAM,
/// returning the exact llama.cpp `-ot` tensor-offload pattern for the RAM spill.
pub fn plan_moe_offload(
    total_layers: u64,
    per_layer_expert_mib: u64,
    base_non_expert_mib: u64,
    vram_free_mib: u64,
    kv_cache_mib: u64,
    safety_headroom_mib: u64,
) -> Value {
    if total_layers == 0 || per_layer_expert_mib == 0 {
        return json!({
            "error": "total_layers and per_layer_expert_mib must be > 0",
            "gpu_layers": 0,
            "ram_layers": total_layers
        });
    }
    let fixed_vram_mib = base_non_expert_mib
        .saturating_add(kv_cache_mib)
        .saturating_add(safety_headroom_mib);
    let available_for_experts_mib = vram_free_mib.saturating_sub(fixed_vram_mib);
    let gpu_layers = (available_for_experts_mib / per_layer_expert_mib).min(total_layers);
    let ram_layers = total_layers.saturating_sub(gpu_layers);
    let estimated_vram_used_mib = base_non_expert_mib
        .saturating_add(kv_cache_mib)
        .saturating_add(gpu_layers.saturating_mul(per_layer_expert_mib));
    let estimated_vram_free_mib = vram_free_mib.saturating_sub(estimated_vram_used_mib);

    let offload_pattern = if ram_layers == 0 {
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
        "total_layers": total_layers,
        "gpu_layers": gpu_layers,
        "ram_layers": ram_layers,
        "per_layer_expert_mib": per_layer_expert_mib,
        "base_non_expert_mib": base_non_expert_mib,
        "kv_cache_mib": kv_cache_mib,
        "safety_headroom_mib": safety_headroom_mib,
        "vram_free_input_mib": vram_free_mib,
        "estimated_vram_used_mib": estimated_vram_used_mib,
        "estimated_vram_free_mib": estimated_vram_free_mib,
        "llama_cpp_ot_flag": offload_pattern,
        "advisory_only": true
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resource::simulation_profile;

    #[test]
    fn linux_blackwell_selects_basalt_when_available_and_falls_back_otherwise() {
        let legion = simulation_profile("legion-32").unwrap();
        let with_basalt = select_engine(&legion, true, true);
        assert_eq!(with_basalt["selected_engine"], "Basalt");
        assert_eq!(with_basalt["fallback_engine"], "llama.cpp");
        assert_eq!(with_basalt["blackwell_detected"], true);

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
    fn moe_offload_planner_matches_t4_sweet_spot() {
        // Matches measured Tesla T4 15 GiB VRAM + Qwen3.5-35B-A3B (40 layers, ~455 MiB/layer)
        let plan = plan_moe_offload(40, 455, 2650, 14912, 600, 600);
        assert_eq!(plan["gpu_layers"], 24);
        assert_eq!(plan["ram_layers"], 16);
        let ot = plan["llama_cpp_ot_flag"].as_str().unwrap();
        assert!(ot.contains("24|25"));
        assert!(ot.contains("|39"));
        assert!(!ot.contains("23|"));
    }
}
