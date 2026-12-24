// SPDX-License-Identifier: Apache-2.0
//! Documented `llama.cpp` (`llama-server`) argument generator connecting AIE
//! plans to real, supported flags without inventing undocumented switches.
//!
//! Security rules:
//! - Binds to loopback (`127.0.0.1`) only.
//! - Uses `--api-key-file` (never `--api-key`, which leaks in `/proc/<pid>/cmdline`).
//! - Uses only documented flags: `-m`, `-c`, `-ngl`, `-ctk`, `-ctv`, `--host`, `--port`,
//!   `--api-key-file`, and `-fa` (when requested).
#![allow(dead_code)]

use crate::aie::{KvQuant, LayerPlacementPlan};
use std::path::Path;

pub struct LlamaServerPlan<'a> {
    pub model_path: &'a Path,
    pub context_tokens: u64,
    pub kv_quant: KvQuant,
    pub layer_plan: &'a LayerPlacementPlan,
    pub port: u16,
    pub api_key_file: Option<&'a Path>,
    pub flash_attn: bool,
}

fn kv_flag(q: KvQuant) -> &'static str {
    match q {
        KvQuant::F16 => "f16",
        KvQuant::Q8_0 => "q8_0",
        KvQuant::Q4_0 => "q4_0",
    }
}

pub fn build_llama_server_args(plan: &LlamaServerPlan<'_>) -> Result<Vec<String>, String> {
    if !plan.layer_plan.all_layers_accounted {
        return Err(
            "refusing llama-server args: layer_plan does not account for all layers".into(),
        );
    }
    if plan.context_tokens == 0 {
        return Err("context_tokens must be greater than zero".into());
    }
    let mut args = vec![
        "-m".to_string(),
        plan.model_path.to_string_lossy().into_owned(),
        "-c".to_string(),
        plan.context_tokens.to_string(),
        "-ngl".to_string(),
        plan.layer_plan.vram_layers.to_string(),
        "-ctk".to_string(),
        kv_flag(plan.kv_quant).to_string(),
        "-ctv".to_string(),
        kv_flag(plan.kv_quant).to_string(),
        "--host".to_string(),
        "127.0.0.1".to_string(),
        "--port".to_string(),
        plan.port.to_string(),
    ];
    if plan.flash_attn {
        args.push("-fa".to_string());
    }
    if let Some(key_file) = plan.api_key_file {
        args.push("--api-key-file".to_string());
        args.push(key_file.to_string_lossy().into_owned());
    }
    Ok(args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_safe_loopback_args_with_api_key_file_and_kv_quant() {
        let layers = LayerPlacementPlan {
            total_layers: 48,
            vram_layers: 32,
            ram_layers: 16,
            ssd_layers: 0,
            async_prefetch_possible: true,
            all_layers_accounted: true,
            measured: false,
            simulated: true,
        };
        let args = build_llama_server_args(&LlamaServerPlan {
            model_path: Path::new("/models/model.gguf"),
            context_tokens: 16_384,
            kv_quant: KvQuant::Q8_0,
            layer_plan: &layers,
            port: 8080,
            api_key_file: Some(Path::new("/home/user/.config/llama/api-key")),
            flash_attn: true,
        })
        .unwrap();
        assert!(args.windows(2).any(|w| w == ["-ngl", "32"]));
        assert!(args.windows(2).any(|w| w == ["-ctk", "q8_0"]));
        assert!(args.windows(2).any(|w| w == ["-ctv", "q8_0"]));
        assert!(args.windows(2).any(|w| w == ["--host", "127.0.0.1"]));
        assert!(args.iter().any(|a| a == "--api-key-file"));
        assert!(!args.iter().any(|a| a == "--api-key"));
        assert!(args.iter().any(|a| a == "-fa"));
    }

    #[test]
    fn refuses_incomplete_layer_plan() {
        let bad = LayerPlacementPlan {
            total_layers: 48,
            vram_layers: 30,
            ram_layers: 10,
            ssd_layers: 0,
            async_prefetch_possible: false,
            all_layers_accounted: false,
            measured: false,
            simulated: true,
        };
        assert!(build_llama_server_args(&LlamaServerPlan {
            model_path: Path::new("/models/model.gguf"),
            context_tokens: 4096,
            kv_quant: KvQuant::F16,
            layer_plan: &bad,
            port: 8080,
            api_key_file: None,
            flash_attn: false,
        })
        .is_err());
    }
}
