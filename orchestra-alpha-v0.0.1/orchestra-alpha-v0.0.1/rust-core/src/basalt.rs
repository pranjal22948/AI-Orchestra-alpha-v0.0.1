// SPDX-License-Identifier: Apache-2.0
//! Stage F — Basalt Inference Backend Foundations (`github.com/jesdga95/basalt`).
//!
//! Integrates Basalt as a first-class local inference backend alongside
//! `llama.cpp` and Ollama without replacing either.
//!
//! Upstream reference (`jesdga95/basalt`, `basaltllm.com`):
//! - Target hardware: NVIDIA Blackwell (`sm_120` / `sm_121`) with hybrid VRAM + RAM MoE offloading.
//! - Model packs: single-file `.basalt` packs (e.g. `Qwen4-35B-A3B-NVFP4.basalt`).
//! - Speculative decoding: native DFlash 2 block drafters embedded in `.basalt` packs.
//! - API: OpenAI-compatible loopback HTTP (`http://127.0.0.1:8080/v1/chat/completions`, `/v1/models`).
//! - Runtime tuning: KV-cache precision (`int8`/`fp16`/`bf16`/`fp8`), continuous batching,
//!   prefix caching, and PLE file-cache mode (`BASALT_PLE_CACHED`).
//!
//! Never fabricates Blackwell hardware presence or unavailable telemetry.

#![allow(dead_code)]

use crate::http_transport::{parse_loopback_http_url, send_cancelable_post};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

pub const DEFAULT_BASALT_ENDPOINT: &str = "http://127.0.0.1:8080";
pub const MAX_BASALT_CONCURRENCY_CAP: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BasaltOperatingProfile {
    Eco,
    Balanced,
    Performance,
    Turbo,
    Experimental,
}

impl BasaltOperatingProfile {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Eco => "eco",
            Self::Balanced => "balanced",
            Self::Performance => "performance",
            Self::Turbo => "turbo",
            Self::Experimental => "experimental",
        }
    }

    pub fn target_concurrency(&self) -> usize {
        match self {
            Self::Eco => 1,
            Self::Balanced => 2,
            Self::Performance => 4,
            Self::Turbo => 8,
            Self::Experimental => 16,
        }
    }
}

pub fn operating_profiles_json() -> Value {
    json!({
        "supported_blackwell_targets": [
            {
                "id": "rtx_5050_blackwell",
                "target_hardware": "NVIDIA GeForce RTX 5050 (Blackwell, sm_120, VRAM probed at runtime)",
                "default_concurrency": 1,
                "primary_model_candidate": "qwen2.5-coder:7b (Ollama CUDA baseline; Basalt NVFP4 gated on probed VRAM)",
                "fallback_backend": "ollama_cuda_or_llamacpp",
                "hardware_verified": false
            },
            {
                "id": "rtx_5090_laptop",
                "target_hardware": "RTX 5090 Laptop (24GB GDDR7 VRAM, 64GB DDR5 RAM, native Linux)",
                "default_concurrency": 4,
                "primary_model_candidate": "Qwen4-35B-A3B-NVFP4.basalt",
                "fallback_backend": "ollama_cuda_or_llamacpp",
                "hardware_verified": false
            }
        ],
        "target_hardware": "Blackwell Heterogeneous (RTX 5050 conservative 1-req + RTX 5090 24GB target)",
        "primary_model_candidate": "Qwen4-35B-A3B-NVFP4.basalt",
        "registered_agents_target": "hardware-admitted (1 on RTX 5050 baseline; up to 32-64 on RTX 5090)",
        "hardware_verified": false,
        "profiles": [
            {"id": "eco", "active_inference_requests": 1, "status": "rtx5050_and_rtx5090_default"},
            {"id": "balanced", "active_inference_requests": 2, "status": "vram_headroom_gated"},
            {"id": "performance", "active_inference_requests": 4, "status": "rtx5090_design_target"},
            {"id": "turbo", "active_inference_requests": 8, "status": "rtx5090_experimental_target"},
            {"id": "experimental", "active_inference_requests": 16, "status": "rtx5090_extended_target"}
        ]
    })
}

/// Hardware-aware Blackwell admission for RTX 5050 and RTX 5090.
/// Never assumes VRAM capacity before probing; starts RTX 5050 at concurrency 1
/// and falls back to Ollama/llama.cpp when VRAM headroom is insufficient for Basalt.
pub fn evaluate_blackwell_admission(
    gpu_name: &str,
    probed_vram_mib: Option<u64>,
    probed_ram_mib: u64,
    model_mib: u64,
    kv_cache_mib: u64,
) -> Value {
    let is_5050 = gpu_name.to_ascii_lowercase().contains("5050");
    let is_5090 = gpu_name.to_ascii_lowercase().contains("5090");
    let Some(vram) = probed_vram_mib else {
        return json!({
            "gpu": gpu_name,
            "admitted": false,
            "recommended_backend": "cpu_fallback",
            "max_concurrency": 1,
            "reason": "VRAM not probed; refusing to assume capacity"
        });
    };
    let reserve_mib = 1024u64;
    let Some(required) = model_mib
        .checked_add(kv_cache_mib)
        .and_then(|v| v.checked_add(reserve_mib))
    else {
        return json!({
            "gpu": gpu_name,
            "admitted": false,
            "recommended_backend": "rejected_overflow",
            "max_concurrency": 0,
            "reason": "Memory admission arithmetic overflow"
        });
    };
    let fits_vram = vram >= required;
    let max_conc = if !fits_vram {
        1
    } else if is_5050 {
        // Conservative RTX 5050 profile: begin at 1 active request; only scale with verified headroom
        1
    } else if is_5090 && vram.saturating_sub(required) >= 6144 {
        4
    } else {
        1
    };
    json!({
        "gpu": gpu_name,
        "target_class": if is_5050 { "rtx_5050_blackwell" } else if is_5090 { "rtx_5090_blackwell" } else { "generic_gpu" },
        "probed_vram_mib": vram,
        "probed_ram_mib": probed_ram_mib,
        "required_vram_mib": required,
        "fits_vram": fits_vram,
        "admitted": fits_vram || probed_ram_mib >= required.saturating_add(4096),
        "recommended_backend": if fits_vram { "ollama_cuda_or_basalt" } else { "ollama_hybrid_offload_fallback" },
        "max_concurrency": max_conc
    })
}

/// Safe heterogeneous hardware capability probe separating device detection,
/// runtime compatibility, and actual verified execution. Never claims NPU or
/// GPU inference readiness merely because a device node exists.
pub fn probe_heterogeneous_devices() -> Value {
    let cpu_threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let dri_render_nodes: Vec<String> = std::fs::read_dir("/dev/dri")
        .ok()
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.starts_with("renderD"))
                .collect()
        })
        .unwrap_or_default();
    let accel_npu_nodes: Vec<String> = std::fs::read_dir("/dev/accel")
        .ok()
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();

    let mut vulkan_devices: Vec<Value> = Vec::new();
    if let Ok(out) = Command::new("vulkaninfo").arg("--summary").output() {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            let mut cur_api: Option<String> = None;
            for line in text.lines() {
                let t = line.trim();
                if let Some(rest) = t.strip_prefix("apiVersion") {
                    if let Some((_, val)) = rest.split_once('=') {
                        cur_api = Some(val.trim().to_string());
                    }
                } else if let Some(rest) = t.strip_prefix("deviceName") {
                    if let Some((_, val)) = rest.split_once('=') {
                        vulkan_devices.push(json!({
                            "name": val.trim(),
                            "api_version": cur_api.clone(),
                            "detected": true,
                            "verified_inference": false
                        }));
                    }
                }
            }
        }
    }

    let nvml_gpus = crate::nvml::sample();
    let nvidia_cuda_detected = nvml_gpus
        .as_ref()
        .and_then(|v| v.as_array())
        .is_some_and(|a| !a.is_empty());

    json!({
        "cpu": {
            "detected": true,
            "logical_threads": cpu_threads,
            "runtime_compatible": true,
            "verified_execution": true
        },
        "vulkan": {
            "dri_render_nodes": dri_render_nodes,
            "detected": !vulkan_devices.is_empty(),
            "devices": vulkan_devices,
            "verified_execution": false
        },
        "nvidia_cuda": {
            "detected": nvidia_cuda_detected,
            "verified_execution": false
        },
        "npu": {
            "accel_nodes": accel_npu_nodes,
            "detected": !accel_npu_nodes.is_empty(),
            "runtime_compatible": false,
            "verified_execution": false
        }
    })
}

#[derive(Debug, Clone)]
pub struct BasaltConfig {
    pub endpoint: String,
    pub model_pack_path: Option<String>,
    pub kv_precision: String,
    pub dflash_enabled: bool,
    pub continuous_batching: bool,
    pub prefix_caching: bool,
    pub ple_cached: bool,
    pub embedding_backing: String,
    pub max_context_tokens: u32,
    pub max_concurrent_requests: usize,
    pub vram_budget_mib: u64,
    pub ram_budget_mib: u64,
}

impl BasaltConfig {
    /// Future RTX 5090 Laptop (24 GB GDDR7 VRAM, 64 GB DDR5 RAM) engineering target profile
    /// for `Qwen4-35B-A3B-NVFP4.basalt`. Design target only — not certified hardware capacity.
    pub fn rtx5090_qwen4_nvfp4_target() -> Self {
        Self {
            endpoint: DEFAULT_BASALT_ENDPOINT.into(),
            model_pack_path: Some("models/Qwen4-35B-A3B-NVFP4.basalt".into()),
            kv_precision: "int8".into(),
            dflash_enabled: true,
            continuous_batching: true,
            prefix_caching: true,
            ple_cached: true,
            embedding_backing: "ram".into(),
            max_context_tokens: 32_768,
            max_concurrent_requests: 4,
            vram_budget_mib: 22_528,
            ram_budget_mib: 49_152,
        }
    }

    pub fn for_rtx5090_profile(profile: BasaltOperatingProfile) -> Self {
        let mut cfg = Self::rtx5090_qwen4_nvfp4_target();
        cfg.max_concurrent_requests = profile.target_concurrency();
        cfg
    }

    pub fn validate(&self) -> Result<(), String> {
        let trimmed = self.endpoint.trim().trim_end_matches('/');
        if trimmed.is_empty() {
            return Err("basalt endpoint cannot be empty".into());
        }
        parse_loopback_http_url(&format!("{trimmed}/v1/models"))?;
        if let Some(pack) = &self.model_pack_path {
            let p = pack.trim();
            if p.is_empty() || !p.ends_with(".basalt") {
                return Err("basalt model_pack_path must end with '.basalt'".into());
            }
        }
        if !matches!(self.kv_precision.as_str(), "fp16" | "bf16" | "int8" | "fp8") {
            return Err(format!("unsupported basalt kv_precision '{}'", self.kv_precision));
        }
        if !matches!(self.embedding_backing.as_str(), "ram" | "ssd") {
            return Err(format!(
                "unsupported basalt embedding_backing '{}' (expected 'ram' or 'ssd')",
                self.embedding_backing
            ));
        }
        if self.max_context_tokens == 0 || self.max_context_tokens > 262_144 {
            return Err("basalt max_context_tokens out of bounds (1..=262144)".into());
        }
        if self.max_concurrent_requests == 0 || self.max_concurrent_requests > MAX_BASALT_CONCURRENCY_CAP {
            return Err(format!(
                "basalt max_concurrent_requests must be in 1..={MAX_BASALT_CONCURRENCY_CAP}"
            ));
        }
        Ok(())
    }
}

/// Honest capability & health probe for Basalt. Marks unavailable telemetry explicitly.
pub fn probe_basalt(cfg: &BasaltConfig) -> Value {
    let config_valid = cfg.validate().is_ok();
    let binary_version = Command::new("basalt")
        .arg("--version")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());

    let nvml_sample = crate::nvml::sample();
    let blackwell_detected = nvml_sample
        .as_ref()
        .and_then(|v| v.as_array())
        .is_some_and(|gpus| {
            gpus.iter().any(|g| {
                let name = g["name"].as_str().unwrap_or("").to_ascii_lowercase();
                name.contains("rtx 50") || name.contains("blackwell") || name.contains("b200")
            })
        });

    let mut endpoint_reachable = false;
    let mut loaded_models: Vec<String> = Vec::new();
    let mut health_error: Option<String> = None;

    if config_valid {
        let base = cfg.endpoint.trim().trim_end_matches('/');
        let url = format!("{base}/v1/models");
        match reqwest::blocking::Client::builder()
            .timeout(Duration::from_millis(750))
            .no_proxy()
            .build()
        {
            Ok(client) => match client.get(&url).header("Accept", "application/json").send() {
                Ok(resp) if resp.status().is_success() => {
                    endpoint_reachable = true;
                    if let Ok(val) = resp.json::<Value>() {
                        if let Some(arr) = val["data"].as_array() {
                            for m in arr {
                                if let Some(id) = m["id"].as_str() {
                                    loaded_models.push(id.to_string());
                                }
                            }
                        }
                    }
                }
                Ok(resp) => {
                    health_error = Some(format!("HTTP {}", resp.status().as_u16()));
                }
                Err(e) => {
                    health_error = Some(format!("unreachable: {e}"));
                }
            },
            Err(e) => health_error = Some(format!("http client init failed: {e}")),
        }
    } else {
        health_error = cfg.validate().err();
    }

    json!({
        "backend": "basalt",
        "config_valid": config_valid,
        "binary_available": binary_version.is_some(),
        "binary_version": binary_version,
        "endpoint": cfg.endpoint,
        "endpoint_reachable": endpoint_reachable,
        "blackwell_sm120_detected": blackwell_detected,
        "loaded_models": loaded_models,
        "telemetry_available": endpoint_reachable,
        "dflash2_configured": cfg.dflash_enabled,
        "continuous_batching_configured": cfg.continuous_batching,
        "prefix_caching_configured": cfg.prefix_caching,
        "ple_cached_configured": cfg.ple_cached,
        "kv_precision": cfg.kv_precision,
        "embedding_backing": cfg.embedding_backing,
        "fallback_backend": "llamacpp",
        "error": health_error
    })
}

/// Manages single-model residency across 32–64 registered specialist agents
/// while enforcing dynamic concurrency & KV-cache admission limits.
#[derive(Debug, Default)]
pub struct BasaltAdmissionController {
    pub resident_model: Option<String>,
    pub registered_agents: HashSet<String>,
    pub active_requests: HashMap<String, u64>, // request_id -> reserved_kv_mib
    pub vram_free_mib: u64,
    pub ram_free_mib: u64,
    pub target_concurrency: usize,
}

impl BasaltAdmissionController {
    pub fn new(vram_free_mib: u64, ram_free_mib: u64, target_concurrency: usize) -> Self {
        Self {
            resident_model: None,
            registered_agents: HashSet::new(),
            active_requests: HashMap::new(),
            vram_free_mib,
            ram_free_mib,
            target_concurrency: target_concurrency.clamp(1, MAX_BASALT_CONCURRENCY_CAP),
        }
    }

    /// Registers a logical specialist agent against the single resident model
    /// without duplicating model weights.
    pub fn register_agent(&mut self, agent_id: &str) {
        self.registered_agents.insert(agent_id.to_string());
    }

    /// Sets the single resident model pack (never loads duplicate copies per agent).
    pub fn set_resident_model(&mut self, model_pack: &str) {
        self.resident_model = Some(model_pack.to_string());
    }

    /// Dynamically reduces effective concurrency under VRAM/RAM pressure.
    pub fn effective_concurrency(&self) -> usize {
        let reserved_kv: u64 = self.active_requests.values().sum();
        let remaining_vram = self.vram_free_mib.saturating_sub(reserved_kv);
        if self.ram_free_mib < 4_096 || remaining_vram < 1_024 {
            1
        } else if remaining_vram < 4_096 {
            self.target_concurrency.min(2)
        } else {
            self.target_concurrency
        }
    }

    pub fn admit_request(&mut self, request_id: &str, est_kv_mib: u64) -> Result<(), String> {
        if self.resident_model.is_none() {
            return Err("no resident basalt model loaded".into());
        }
        let eff = self.effective_concurrency();
        if self.active_requests.len() >= eff {
            return Err(format!(
                "basalt concurrency limit reached ({}/{})",
                self.active_requests.len(),
                eff
            ));
        }
        let reserved: u64 = self.active_requests.values().sum();
        if reserved.saturating_add(est_kv_mib) > self.vram_free_mib {
            return Err(format!(
                "insufficient VRAM KV budget (need {} MiB, free {} MiB)",
                est_kv_mib,
                self.vram_free_mib.saturating_sub(reserved)
            ));
        }
        self.active_requests.insert(request_id.to_string(), est_kv_mib);
        Ok(())
    }

    pub fn release_request(&mut self, request_id: &str) {
        self.active_requests.remove(request_id);
    }

    pub fn residency_report(&self) -> Value {
        let reserved_kv_mib: u64 = self.active_requests.values().sum();
        json!({
            "resident_model": self.resident_model,
            "resident_model_copies": if self.resident_model.is_some() { 1 } else { 0 },
            "registered_agents": self.registered_agents.len(),
            "active_requests": self.active_requests.len(),
            "effective_concurrency": self.effective_concurrency(),
            "reserved_kv_mib": reserved_kv_mib,
            "vram_free_mib": self.vram_free_mib,
            "ram_free_mib": self.ram_free_mib
        })
    }
}

/// Submits a cancelable OpenAI-compatible chat completion to a loopback Basalt endpoint.
pub fn chat_completion_cancelable(
    cfg: &BasaltConfig,
    request_id: &str,
    model: &str,
    prompt: &str,
    max_tokens: u32,
    cancel: &AtomicBool,
) -> Result<Value, String> {
    cfg.validate()?;
    let base = cfg.endpoint.trim().trim_end_matches('/');
    let url = format!("{base}/v1/chat/completions");
    let body = json!({
        "model": model,
        "messages": [{"role": "user", "content": prompt}],
        "max_tokens": max_tokens,
        "stream": false,
        "user": request_id
    });
    let resp = send_cancelable_post(&url, &body, 30, cancel).map_err(|e| {
        if e.cancelled {
            format!("basalt request '{request_id}' cancelled: {}", e.message)
        } else {
            format!("basalt request '{request_id}' failed: {}", e.message)
        }
    })?;
    if !(200..300).contains(&resp.status) {
        return Err(format!(
            "basalt HTTP {}: {}",
            resp.status,
            String::from_utf8_lossy(&resp.body).trim()
        ));
    }
    serde_json::from_slice::<Value>(&resp.body)
        .map_err(|e| format!("invalid basalt JSON response: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn basalt_config_validation_enforces_loopback_kv_precision_and_pack_extension() {
        let mut cfg = BasaltConfig::rtx5090_qwen4_nvfp4_target();
        assert!(cfg.validate().is_ok());

        cfg.endpoint = "https://remote.example.com".into();
        assert!(cfg.validate().is_err());

        cfg.endpoint = DEFAULT_BASALT_ENDPOINT.into();
        cfg.kv_precision = "int2".into();
        assert!(cfg.validate().is_err());

        cfg.kv_precision = "int8".into();
        cfg.model_pack_path = Some("models/wrong.gguf".into());
        assert!(cfg.validate().is_err());

        cfg.model_pack_path = Some("models/Qwen4-35B-A3B-NVFP4.basalt".into());
        cfg.max_concurrent_requests = 99;
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn basalt_admission_shares_single_model_across_64_agents_and_reduces_concurrency_under_pressure() {
        let mut ctrl = BasaltAdmissionController::new(6_000, 32_768, 8);
        ctrl.set_resident_model("Qwen4-35B-A3B-NVFP4.basalt");
        for i in 0..64 {
            ctrl.register_agent(&format!("specialist-{i:02}"));
        }
        assert_eq!(ctrl.residency_report()["resident_model_copies"], 1);
        assert_eq!(ctrl.residency_report()["registered_agents"], 64);

        assert!(ctrl.admit_request("req-1", 1_500).is_ok());
        assert!(ctrl.admit_request("req-2", 1_500).is_ok());
        // Remaining VRAM is now 3,000 MiB (< 4,096 MiB), so effective concurrency throttles to 2!
        assert_eq!(ctrl.effective_concurrency(), 2);
        assert!(
            ctrl.admit_request("req-3", 1_500).is_err(),
            "dynamic concurrency reduction must block 3rd request under VRAM pressure"
        );
        ctrl.release_request("req-2");
        assert!(ctrl.admit_request("req-3", 1_500).is_ok());
    }

    #[test]
    fn basalt_probe_reports_honest_unavailable_on_non_blackwell_host() {
        let mut cfg = BasaltConfig::rtx5090_qwen4_nvfp4_target();
        cfg.endpoint = "http://127.0.0.1:1".into(); // guaranteed closed port
        let probe = probe_basalt(&cfg);
        assert_eq!(probe["backend"], "basalt");
        assert_eq!(probe["endpoint_reachable"], false);
        assert_eq!(probe["telemetry_available"], false);
        assert_eq!(probe["fallback_backend"], "llamacpp");
    }

    #[test]
    fn basalt_loopback_health_and_cancelable_chat_completion_contract() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            for _ in 0..2 {
                if let Ok((mut stream, _)) = listener.accept() {
                    let mut buf = [0u8; 4096];
                    let n = stream.read(&mut buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let body = if req.starts_with("GET /v1/models") {
                        r#"{"data":[{"id":"Qwen4-35B-A3B-NVFP4.basalt"}]}"#
                    } else {
                        r#"{"id":"cmpl-1","choices":[{"message":{"role":"assistant","content":"hello from basalt mock"}}]}"#
                    };
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    let _ = stream.write_all(resp.as_bytes());
                }
            }
        });

        let mut cfg = BasaltConfig::rtx5090_qwen4_nvfp4_target();
        cfg.endpoint = format!("http://127.0.0.1:{port}");
        let probe = probe_basalt(&cfg);
        assert_eq!(probe["endpoint_reachable"], true);
        assert_eq!(probe["loaded_models"][0], "Qwen4-35B-A3B-NVFP4.basalt");

        let cancel = AtomicBool::new(false);
        let reply = chat_completion_cancelable(
            &cfg,
            "req-basalt-001",
            "Qwen4-35B-A3B-NVFP4.basalt",
            "ping",
            16,
            &cancel,
        )
        .expect("loopback basalt chat completion");
        assert_eq!(
            reply["choices"][0]["message"]["content"],
            "hello from basalt mock"
        );
        let _ = server.join();
    }

    #[test]
    fn basalt_operating_profiles_and_heterogeneous_probe_are_honest() {
        let profiles = operating_profiles_json();
        assert_eq!(profiles["hardware_verified"], false);
        assert_eq!(profiles["profiles"].as_array().unwrap().len(), 5);
        assert_eq!(
            BasaltConfig::for_rtx5090_profile(BasaltOperatingProfile::Eco).max_concurrent_requests,
            1
        );
        assert_eq!(
            BasaltConfig::for_rtx5090_profile(BasaltOperatingProfile::Experimental)
                .max_concurrent_requests,
            16
        );
        assert_eq!(BasaltOperatingProfile::Performance.as_str(), "performance");

        let hetero = probe_heterogeneous_devices();
        assert_eq!(hetero["cpu"]["detected"], true);
        assert_eq!(hetero["npu"]["verified_execution"], false);
        assert_eq!(hetero["vulkan"]["verified_execution"], false);
    }
}
