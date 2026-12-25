// SPDX-License-Identifier: Apache-2.0
//! Strict CLI dispatcher for `governor-plan`, `governor-run`, and `governor-hybrid`.
//!
//! Isolates positional `TASK` arguments from control-plane flags via
//! `cli_args::parse_cli_flags` while preserving JSON output schemas, exit codes,
//! measured vs. simulated hardware distinctions, and cloud-authorization boundaries.

use crate::cli_args::parse_cli_flags;
use crate::{governor, hw_profile_from_telemetry, platform, resource, shield};
use serde_json::Value;
use std::path::{Path, PathBuf};

pub(crate) struct GovernorCliOutcome {
    pub(crate) output: Value,
    pub(crate) exit_code: i32,
}

impl GovernorCliOutcome {
    fn ok(output: Value) -> Self {
        Self {
            output,
            exit_code: 0,
        }
    }
}

pub(crate) fn run_governor_cli(a: &[String]) -> Result<GovernorCliOutcome, String> {
    if a.len() < 2 {
        return Err("governor command requires a positional TASK argument".to_string());
    }
    match a[0].as_str() {
        "governor-plan" => {
            let parsed = parse_cli_flags(
                &a[2..],
                &["--scenario", "--profile", "--output", "--loaded-model"],
                &["--reasoning-supported"],
            )?;
            let hw = match parsed.get("--scenario") {
                Some(name) => resource::simulation_profile(&name)
                    .ok_or_else(|| format!("unknown simulation profile: {name}"))?,
                None => hw_profile_from_telemetry(&platform::hardware()),
            };
            let profile = parsed.get("--profile").unwrap_or_else(|| "balanced".into());
            let base_output: u64 = match parsed.get("--output") {
                Some(raw) => raw.parse().map_err(|_| {
                    "governor-plan --output must be an unsigned integer".to_string()
                })?,
                None => 512,
            };
            let loaded_model = parsed.get("--loaded-model");
            let out = governor::plan_governor(
                &a[1],
                &hw,
                &profile,
                base_output,
                parsed.has("--reasoning-supported"),
                loaded_model.as_deref(),
            )?;
            Ok(GovernorCliOutcome::ok(out))
        }
        "governor-run" => {
            let parsed = parse_cli_flags(
                &a[2..],
                &[
                    "--scenario",
                    "--profile",
                    "--output",
                    "--loaded-model",
                    "--vex",
                    "--verifier",
                    "--opencode-url",
                    "--opencode-provider",
                    "--opencode-model",
                    "--local-ollama-url",
                    "--model",
                    "--num-ctx",
                    "--num-predict",
                    "--wait-ms",
                    "--timeout-ms",
                    "--policy",
                    "--audit",
                    "--actor",
                ],
                &["--reasoning-supported"],
            )?;
            let scenario = parsed.get("--scenario");
            let hw = match &scenario {
                Some(name) => resource::simulation_profile(name)
                    .ok_or_else(|| format!("unknown simulation profile: {name}"))?,
                None => hw_profile_from_telemetry(&platform::hardware()),
            };
            let profile = parsed.get("--profile").unwrap_or_else(|| "balanced".into());
            let base_output: u64 = parsed
                .get("--output")
                .and_then(|s| s.parse().ok())
                .unwrap_or(512);
            let loaded_model = parsed.get("--loaded-model");
            let vex_db = parsed.get("--vex").map(PathBuf::from);
            let verifier = parsed.get("--verifier");
            let opencode_url = parsed.get("--opencode-url");
            let opencode_provider = parsed.get("--opencode-provider");
            let opencode_model = parsed.get("--opencode-model");
            let local_ollama_url = parsed.get("--local-ollama-url");
            let local_model = parsed.get("--model");
            let num_ctx = parsed
                .get("--num-ctx")
                .and_then(|s| s.parse::<u32>().ok())
                .map(|v| v.clamp(256, 32768));
            let num_predict = parsed
                .get("--num-predict")
                .and_then(|s| s.parse::<u32>().ok())
                .map(|v| v.clamp(8, 2048));
            let wait_ms: u64 = parsed
                .get("--wait-ms")
                .and_then(|s| s.parse().ok())
                .unwrap_or(15_000);
            let timeout_ms: u64 = parsed
                .get("--timeout-ms")
                .and_then(|s| s.parse().ok())
                .unwrap_or(30_000);
            let policy_loaded = match parsed.get("--policy") {
                Some(p) => Some(shield::Policy::load(Path::new(&p))?),
                None => None,
            };
            let audit_path = parsed.get("--audit").map(PathBuf::from);
            let actor = parsed.get("--actor").unwrap_or_else(|| "governor".into());
            let opencode = opencode_url
                .as_deref()
                .map(|base_url| governor::OpencodeBackend {
                    base_url,
                    provider: opencode_provider.as_deref(),
                    model: opencode_model.as_deref(),
                    wait_ms,
                    timeout_ms,
                    policy: policy_loaded.as_ref(),
                    audit_path: audit_path.as_deref(),
                    actor: &actor,
                });
            let local_ollama_model = local_model.unwrap_or_else(|| "qwen2.5:0.5b".into());
            let local_ollama =
                local_ollama_url
                    .as_deref()
                    .map(|base_url| governor::OllamaBackend {
                        base_url,
                        model: &local_ollama_model,
                        num_ctx,
                        num_predict,
                        timeout_ms,
                        policy: policy_loaded.as_ref(),
                        audit_path: audit_path.as_deref(),
                        actor: &actor,
                    });
            let out = governor::run_governor_with_ollama(
                &governor::GovernorRunConfig {
                    task: &a[1],
                    hw: &hw,
                    profile: &profile,
                    base_output_tokens: base_output,
                    supports_reasoning_budget: parsed.has("--reasoning-supported"),
                    loaded_model: loaded_model.as_deref(),
                    simulated_hardware: scenario.is_some(),
                    vex_db: vex_db.as_deref(),
                    verifier: verifier.as_deref(),
                    opencode,
                },
                local_ollama.as_ref(),
            )?;
            let exit_code = if out["status"].as_str() == Some("completed") {
                0
            } else {
                2
            };
            Ok(GovernorCliOutcome {
                output: out,
                exit_code,
            })
        }
        "governor-hybrid" => {
            let parsed = parse_cli_flags(
                &a[2..],
                &[
                    "--scenario",
                    "--mode",
                    "--profile",
                    "--max-requests",
                    "--primary-verified",
                    "--primary-url",
                    "--primary-provider",
                    "--primary-model",
                    "--supervisor-url",
                    "--supervisor-provider",
                    "--supervisor-model",
                    "--wait-ms",
                    "--timeout-ms",
                    "--policy",
                    "--audit",
                    "--actor",
                ],
                &["--cloud-authorized"],
            )?;
            let hw = match parsed.get("--scenario") {
                Some(name) => resource::simulation_profile(&name)
                    .ok_or_else(|| format!("unknown simulation profile: {name}"))?,
                None => hw_profile_from_telemetry(&platform::hardware()),
            };
            let mode_raw = parsed.get("--mode").unwrap_or_else(|| "local-first".into());
            let mode = governor::HybridMode::parse(&mode_raw).ok_or_else(|| {
                "unknown --mode; use local-only, cloud-only, local-first, cloud-supervised-local, quality-first, or efficiency-first".to_string()
            })?;
            let profile = parsed.get("--profile").unwrap_or_else(|| "balanced".into());
            let max_requests: u64 = match parsed.get("--max-requests") {
                Some(raw) => raw.parse().map_err(|_| {
                    "governor-hybrid --max-requests must be an unsigned integer".to_string()
                })?,
                None => 1,
            };
            let cloud_authorized = parsed.has("--cloud-authorized");
            let primary_verified = match parsed.get("--primary-verified").as_deref() {
                Some("true") => Some(true),
                Some("false") => Some(false),
                Some(_) => {
                    return Err(
                        "governor-hybrid --primary-verified must be true or false".to_string()
                    )
                }
                None => None,
            };
            let primary_url = parsed.get("--primary-url");
            let primary_provider = parsed.get("--primary-provider");
            let primary_model = parsed.get("--primary-model");
            let supervisor_url = parsed.get("--supervisor-url");
            let supervisor_provider = parsed.get("--supervisor-provider");
            let supervisor_model = parsed.get("--supervisor-model");
            let wait_ms: u64 = match parsed.get("--wait-ms") {
                Some(raw) => raw.parse().map_err(|_| {
                    "governor-hybrid --wait-ms must be an unsigned integer".to_string()
                })?,
                None => 15_000,
            };
            let timeout_ms: u64 = match parsed.get("--timeout-ms") {
                Some(raw) => raw.parse().map_err(|_| {
                    "governor-hybrid --timeout-ms must be an unsigned integer".to_string()
                })?,
                None => 30_000,
            };
            let policy_loaded = match parsed.get("--policy") {
                Some(p) => Some(shield::Policy::load(Path::new(&p))?),
                None => None,
            };
            let audit_path = parsed.get("--audit").map(PathBuf::from);
            let actor = parsed
                .get("--actor")
                .unwrap_or_else(|| "governor-hybrid".into());
            let primary = primary_url
                .as_deref()
                .map(|base_url| governor::OpencodeBackend {
                    base_url,
                    provider: primary_provider.as_deref(),
                    model: primary_model.as_deref(),
                    wait_ms,
                    timeout_ms,
                    policy: policy_loaded.as_ref(),
                    audit_path: audit_path.as_deref(),
                    actor: &actor,
                });
            let supervisor = supervisor_url
                .as_deref()
                .map(|base_url| governor::OpencodeBackend {
                    base_url,
                    provider: supervisor_provider.as_deref(),
                    model: supervisor_model.as_deref(),
                    wait_ms,
                    timeout_ms,
                    policy: policy_loaded.as_ref(),
                    audit_path: audit_path.as_deref(),
                    actor: &actor,
                });
            let out = governor::run_hybrid_supervision(&governor::HybridRunConfig {
                task: &a[1],
                hw: &hw,
                mode,
                profile: &profile,
                max_requests,
                cloud_authorized,
                primary_verified,
                primary,
                supervisor,
            })?;
            Ok(GovernorCliOutcome::ok(out))
        }
        other => Err(format!("unknown governor CLI command: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|v| (*v).to_string()).collect()
    }

    #[test]
    fn governor_cli_dispatches_plan_run_hybrid_and_isolates_positional_flags() {
        // Deterministic governor-run succeeds with exit_code 0
        let run = run_governor_cli(&s(&[
            "governor-run",
            "Compute 6 * 7",
            "--scenario",
            "legion-32",
        ]))
        .expect("deterministic governor-run should succeed");
        assert_eq!(run.exit_code, 0);
        assert_eq!(run.output["answer"].as_str(), Some("42"));
        assert_eq!(run.output["simulated_hardware"].as_bool(), Some(true));

        // Positional "--cloud-authorized" task does not authorize cloud
        let hyb = run_governor_cli(&s(&[
            "governor-hybrid",
            "--cloud-authorized",
            "--scenario",
            "legion-32",
            "--mode",
            "cloud-only",
        ]))
        .expect("governor-hybrid should evaluate safely");
        assert_eq!(hyb.output["cloud_authorized"].as_bool(), Some(false));

        // Unknown flags rejected across all governor subcommands
        assert!(run_governor_cli(&s(&["governor-plan", "2+2", "--evil", "1"])).is_err());
        assert!(run_governor_cli(&s(&["governor-run", "2+2", "--evil", "1"])).is_err());
        assert!(run_governor_cli(&s(&["governor-hybrid", "2+2", "--evil", "1"])).is_err());
    }
}
