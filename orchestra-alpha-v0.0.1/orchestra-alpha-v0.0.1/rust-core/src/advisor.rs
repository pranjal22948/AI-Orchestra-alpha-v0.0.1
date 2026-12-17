//! Rust-native hardware-aware model advisor maintaining deterministic parity
//! with model_recommend.py while preserving the original catalog and registry.

use crate::resource::{evaluate_budget, HardwareProfile};
use serde_json::{json, Value};
use std::path::Path;

const CONTEXT: u64 = 4096;

pub fn recommend(
    hw: &HardwareProfile,
    catalog: &Value,
    configured_min_ram_mib: u64,
) -> crate::Result<Value> {
    let budget = evaluate_budget(hw, configured_min_ram_mib, 85, 60.0);
    let ram = budget.usable_ram_mib;
    let vram = budget.usable_vram_mib;
    let reserve = budget.ram_reserve_mib;
    let blackwell_re = regex::Regex::new(r"(?i)\bRTX\s+50[0-9]{2}\b")?;
    let blackwell = hw
        .gpu_name
        .as_deref()
        .is_some_and(|n| blackwell_re.is_match(n));

    let raw_candidates = catalog["candidates"]
        .as_array()
        .ok_or_else(|| crate::err("catalog missing candidates array"))?;

    let mut ranked: Vec<(i64, i64, i64, Value)> = Vec::with_capacity(raw_candidates.len());
    for c in raw_candidates {
        let size_gb = c["size_gb"].as_f64().unwrap_or(0.0);
        let w = ((size_gb * 1_000_000_000.0) / 1_048_576.0).ceil() as u64;
        let overhead = if w < 10240 { 2048 } else { 4096 };
        let engine = c["engine"].as_str().unwrap_or("");
        let (mode, reason) = if engine == "Basalt" {
            if hw.os != "linux" || !blackwell {
                (
                    "blocked",
                    "Basalt trial requires native Linux and detected supported Blackwell; backend compatibility must be checked",
                )
            } else if ram >= w.saturating_sub(vram).saturating_add(overhead) && vram >= 8192 {
                (
                    "offload-experimental",
                    "Combined weight budget only; verify Basalt pack and actual residency",
                )
            } else {
                ("blocked", "Insufficient measured RAM/VRAM headroom")
            }
        } else if ram >= overhead && vram >= w {
            (
                "gpu-candidate",
                "Weight budget with GPU and host reserves; verify actual context allocation",
            )
        } else if vram >= 4096 && ram >= w.saturating_sub(vram).saturating_add(overhead) {
            (
                "offload-experimental",
                "Partial GPU offload may fit; actual split and speed unknown",
            )
        } else if ram >= w.saturating_add(overhead) {
            (
                "cpu-candidate",
                "Host weight budget with runtime allowance; CPU speed unknown",
            )
        } else {
            ("blocked", "Insufficient measured RAM/VRAM headroom")
        };

        let storage_ok = hw
            .disk_free_gib
            .is_some_and(|d| d.is_finite() && d >= (w as f64 / 1024.0) + 10.0);

        let mut item = c.clone();
        if let Some(obj) = item.as_object_mut() {
            obj.insert("weights_mib".into(), json!(w));
            obj.insert("runtime_allowance_mib".into(), json!(overhead));
            obj.insert("fit_status".into(), json!(mode));
            obj.insert("fit_reason".into(), json!(reason));
            obj.insert("new_download_storage_ok".into(), json!(storage_ok));
            obj.insert("start_context_tokens".into(), json!(CONTEXT));
            obj.insert("start_slots".into(), json!(1));
            obj.insert("local_fit_verified".into(), json!(false));
        }

        let tier = c["tier"].as_i64().unwrap_or(0);
        let key = match mode {
            "gpu-candidate" => (0, (tier - 3).abs(), -tier),
            "cpu-candidate" => (1, (tier - 2).abs(), tier),
            "offload-experimental" => (2, tier, 0),
            _ => (3, tier, 0),
        };
        ranked.push((key.0, key.1, key.2, item));
    }

    ranked.sort_by_key(|x| (x.0, x.1, x.2));
    let candidates: Vec<Value> = ranked.into_iter().map(|x| x.3).collect();
    let suggested = candidates
        .iter()
        .find(|c| {
            matches!(
                c["fit_status"].as_str(),
                Some("gpu-candidate" | "cpu-candidate")
            ) && c["new_download_storage_ok"].as_bool() == Some(true)
        })
        .and_then(|c| c["id"].as_str())
        .map(str::to_string);

    Ok(json!({
        "hardware": hw.to_json(),
        "hardware_identity": hw.identity_json(),
        "catalog_snapshot": catalog["snapshot_date"],
        "host_reserve_mib": reserve,
        "host_weight_budget_mib": ram,
        "gpu_weight_budget_mib": vram,
        "disk_reserve_gib": 10,
        "suggested_first_trial": suggested,
        "candidates": candidates,
        "unresolved_registry_names": catalog["unresolved_registry_names"],
        "limitations": [
            "Read-only estimates, not verified fits or approval to launch/download.",
            "GPU budget is for first detected NVIDIA GPU only; no pooling or integrated-GPU inference assumed.",
            "Unknown memory/storage blocks relevant estimates; WSL host and guest availability both required.",
            "Only one text slot at 4096 tokens; no vision/draft overhead included.",
            "Check exact artifact, checksum, license, engine version and model compatibility.",
            "Abliterated models may lose accuracy and safety behavior; use independent permissions and moderation rather than model trust. Publisher benchmark data are not used as comparable local scores."
        ]
    }))
}

pub fn recommend_from_root(
    root: &Path,
    scenario_name: Option<&str>,
    headless: bool,
) -> crate::Result<Value> {
    let catalog: Value = serde_json::from_str(&std::fs::read_to_string(
        root.join("config/model-recommendations.json"),
    )?)?;
    let settings: Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("config/settings.json"))?)?;
    let configured = settings["min_ram_mib"].as_u64().unwrap_or(8192);
    let mut hw = match scenario_name {
        Some(name) => crate::resource::simulation_profile(name)
            .ok_or_else(|| crate::err(&format!("unknown simulation profile: {name}")))?,
        None => {
            let live = crate::platform::hardware();
            HardwareProfile {
                name: "live".into(),
                os: if live["wsl"].as_bool() == Some(true) {
                    "wsl".into()
                } else {
                    live["os"].as_str().unwrap_or("linux").into()
                },
                cpu: None,
                total_ram_mib: live["total"].as_u64(),
                available_ram_mib: live["available"].as_u64(),
                disk_free_gib: crate::platform::disk_free_gib(root),
                gpu_name: live["native_nvml"]
                    .as_array()
                    .and_then(|a| a.first())
                    .and_then(|g| g["name"].as_str())
                    .map(str::to_string),
                gpu_total_vram_mib: live["native_nvml"]
                    .as_array()
                    .and_then(|a| a.first())
                    .and_then(|g| g["memory"]["total_mib"].as_u64()),
                gpu_free_vram_mib: live["vram_free"].as_u64(),
                gpu_temp_c: live["temperature"].as_u64(),
                cpu_temp_c: None,
                psi_full: live["psi_full"].as_f64(),
                headless,
                host_available_mib: None,
                telemetry_age_secs: Some(0.0),
                simulated: false,
            }
        }
    };
    if scenario_name.is_some() && headless {
        hw.headless = true;
    }
    recommend(&hw, &catalog, configured)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resource::simulation_profile;

    #[test]
    fn advisor_cpu_16_and_legion_32_match_expected_tiers() {
        let catalog = json!({
            "snapshot_date": "2026-12-16",
            "unresolved_registry_names": [],
            "candidates": [
                {"id": "qwen3-1.7b-q4", "name": "Qwen3-1.7B", "quant": "Q4_K_M", "size_gb": 1.11, "engine": "llama.cpp", "tier": 1},
                {"id": "rana-9b-q4", "name": "Qwen3.5-9B", "quant": "Q4_K_M", "size_gb": 5.63, "engine": "llama.cpp", "tier": 3},
                {"id": "qwen4-35b-basalt", "name": "Qwen4-35B", "quant": "NVFP4", "size_gb": 34.4, "engine": "Basalt", "tier": 7}
            ]
        });
        let cpu = simulation_profile("cpu-16").unwrap();
        let cpu_res = recommend(&cpu, &catalog, 8192).unwrap();
        assert_eq!(cpu_res["suggested_first_trial"], "qwen3-1.7b-q4");

        let legion = simulation_profile("legion-32").unwrap();
        let legion_res = recommend(&legion, &catalog, 8192).unwrap();
        assert_eq!(legion_res["suggested_first_trial"], "rana-9b-q4");

        let mut no_disk = legion.clone();
        no_disk.disk_free_gib = None;
        let no_disk_res = recommend(&no_disk, &catalog, 8192).unwrap();
        assert!(no_disk_res["suggested_first_trial"].is_null());

        let live_disk = crate::platform::disk_free_gib(Path::new("."));
        assert!(live_disk.is_some_and(|d| d.is_finite() && d >= 0.0));
    }
}
