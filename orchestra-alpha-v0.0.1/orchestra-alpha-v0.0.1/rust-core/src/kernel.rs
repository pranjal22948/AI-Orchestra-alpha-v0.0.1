// SPDX-License-Identifier: Apache-2.0
//! Generation II (v0.0.3): Autonomous Intelligence Kernel, Self-Learning
//! SQLite Orchestration Policy, Intelligent Model Selection, and Energy-Aware
//! Operating Profiles.
//!
//! Preserves the First Ideology: agents are not models. Multiple specialists
//! share a single loaded model whenever appropriate.
#![allow(dead_code)]

use crate::intelligence::{self, EffortProfile};
use crate::routing::TaskDifficulty;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffortLevel {
    Instant,
    Fast,
    Balanced,
    Deep,
    Research,
    VerificationIntensive,
}

impl EffortLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Instant => "instant",
            Self::Fast => "fast",
            Self::Balanced => "balanced",
            Self::Deep => "deep",
            Self::Research => "research",
            Self::VerificationIntensive => "verification-intensive",
        }
    }

    pub fn context_budget_tokens(self) -> u64 {
        match self {
            Self::Instant => 2048,
            Self::Fast => 4096,
            Self::Balanced => 4096,
            Self::Deep => 8192,
            Self::Research => 16384,
            Self::VerificationIntensive => 8192,
        }
    }

    pub fn retry_limit(self) -> u32 {
        match self {
            Self::Instant => 0,
            Self::Fast => 1,
            Self::Balanced => 1,
            Self::Deep => 2,
            Self::Research => 2,
            Self::VerificationIntensive => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnergyProfile {
    MaxIntelligence,
    MaxThroughput,
    MinLatency,
    MinEnergy,
    MinMemory,
    Gaming,
    Battery,
    Balanced,
}

impl EnergyProfile {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "max-intelligence" | "quality" => Self::MaxIntelligence,
            "max-throughput" | "performance" => Self::MaxThroughput,
            "min-latency" | "fast" => Self::MinLatency,
            "min-energy" | "eco" => Self::MinEnergy,
            "min-memory" => Self::MinMemory,
            "gaming" => Self::Gaming,
            "battery" => Self::Battery,
            _ => Self::Balanced,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::MaxIntelligence => "max-intelligence",
            Self::MaxThroughput => "max-throughput",
            Self::MinLatency => "min-latency",
            Self::MinEnergy => "min-energy",
            Self::MinMemory => "min-memory",
            Self::Gaming => "gaming",
            Self::Battery => "battery",
            Self::Balanced => "balanced",
        }
    }

    pub fn max_concurrency_cap(self) -> usize {
        match self {
            Self::Gaming => 0,
            Self::Battery | Self::MinMemory | Self::MinEnergy => 1,
            Self::MinLatency | Self::Balanced => 2,
            Self::MaxIntelligence => 3,
            Self::MaxThroughput => 4,
        }
    }

    pub fn to_effort_profile(self) -> EffortProfile {
        match self {
            Self::MaxIntelligence => EffortProfile::Quality,
            Self::MinLatency | Self::MaxThroughput => EffortProfile::Fast,
            Self::MinEnergy | Self::MinMemory | Self::Battery | Self::Gaming => {
                EffortProfile::Conservative
            }
            Self::Balanced => EffortProfile::Balanced,
        }
    }
}

#[derive(Clone, Debug)]
pub struct TaskOutcomeRecord {
    pub domain: String,
    pub difficulty: String,
    pub strategy: String,
    pub model_id: String,
    pub verified_correct: bool,
    pub consumed_tokens: u64,
    pub latency_ms: f64,
    pub energy_joules: Option<f64>,
}

pub fn init_learning_db(db_path: &Path) -> Result<Connection, String> {
    if let Some(parent) = db_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS task_outcomes (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            domain TEXT NOT NULL,
            difficulty TEXT NOT NULL,
            strategy TEXT NOT NULL,
            model_id TEXT NOT NULL,
            verified_correct INTEGER NOT NULL,
            consumed_tokens INTEGER NOT NULL,
            latency_ms REAL NOT NULL,
            energy_joules REAL,
            recorded_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );",
    )
    .map_err(|e| e.to_string())?;
    Ok(conn)
}

pub fn record_task_outcome(db_path: &Path, rec: &TaskOutcomeRecord) -> Result<(), String> {
    let conn = init_learning_db(db_path)?;
    conn.execute(
        "INSERT INTO task_outcomes (domain, difficulty, strategy, model_id, verified_correct, consumed_tokens, latency_ms, energy_joules)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            rec.domain,
            rec.difficulty,
            rec.strategy,
            rec.model_id,
            if rec.verified_correct { 1i64 } else { 0i64 },
            rec.consumed_tokens as i64,
            rec.latency_ms,
            rec.energy_joules
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Returns the best historically verified strategy for `(domain, difficulty)`
/// only when at least 3 verified trials exist and accuracy >= 0.80.
pub fn learned_strategy(db_path: &Path, domain: &str, difficulty: &str) -> Option<(String, f64)> {
    let conn = init_learning_db(db_path).ok()?;
    let mut stmt = conn
        .prepare(
            "SELECT strategy, AVG(verified_correct) AS acc, COUNT(*) AS n, AVG(consumed_tokens) AS avg_tok
             FROM task_outcomes
             WHERE domain = ?1 AND difficulty = ?2
             GROUP BY strategy
             HAVING n >= 3 AND acc >= 0.80
             ORDER BY acc DESC, avg_tok ASC
             LIMIT 1",
        )
        .ok()?;
    let mut rows = stmt.query(params![domain, difficulty]).ok()?;
    if let Ok(Some(row)) = rows.next() {
        let strat: String = row.get(0).ok()?;
        let acc: f64 = row.get(1).ok()?;
        return Some((strat, acc));
    }
    None
}

pub fn kernel_plan(
    task: &str,
    energy: EnergyProfile,
    loaded_model: Option<&str>,
    available_vram_mib: u64,
    supports_reasoning_budget: bool,
    learning_db: Option<&Path>,
) -> Value {
    let effort_prof = energy.to_effort_profile();
    let intel = intelligence::plan_intelligence(task, 512, effort_prof, supports_reasoning_budget);

    let effort_level = match (intel.difficulty, energy) {
        (TaskDifficulty::Trivial, EnergyProfile::MinLatency | EnergyProfile::MinEnergy) => {
            EffortLevel::Instant
        }
        (TaskDifficulty::Trivial, _) => EffortLevel::Fast,
        (TaskDifficulty::Moderate, EnergyProfile::MaxIntelligence) => EffortLevel::Deep,
        (TaskDifficulty::Moderate, _) => EffortLevel::Balanced,
        (TaskDifficulty::Complex, EnergyProfile::MaxIntelligence) => EffortLevel::Research,
        (TaskDifficulty::Complex, _) => EffortLevel::Deep,
        (TaskDifficulty::HighRisk, _) => EffortLevel::VerificationIntensive,
    };

    let primary_domain = intel.domains.first().copied().unwrap_or("general");
    let learned =
        learning_db.and_then(|p| learned_strategy(p, primary_domain, intel.difficulty.as_str()));
    let (selected_strategy, policy_source) = match &learned {
        Some((s, _)) => (s.as_str(), "self-learned-verified-history"),
        None => (intel.strategy, "default-adaptive-policy"),
    };

    // Intelligent model selection: prefer already-loaded shared model (First Ideology)
    let (selected_model, model_reason) = if let Some(loaded) = loaded_model {
        if intel.difficulty == TaskDifficulty::HighRisk
            && energy == EnergyProfile::MaxIntelligence
            && available_vram_mib >= 14336
        {
            (
                "high-capacity-shared-model",
                "escalated_for_high_risk_quality_within_vram_budget",
            )
        } else {
            (loaded, "reused_loaded_shared_model_zero_switch_cost")
        }
    } else if available_vram_mib >= 14336 {
        (
            "balanced-medium-or-moe-shared",
            "selected_for_14gib_plus_vram_budget",
        )
    } else if available_vram_mib >= 6144 {
        ("8b-q4km-shared", "selected_for_6_to_14gib_vram_budget")
    } else {
        (
            "cpu-hybrid-small-shared",
            "selected_for_low_vram_or_cpu_only",
        )
    };

    json!({
        "kernel_version": "0.0.3-gen2",
        "first_ideology_shared_model": true,
        "energy_profile": energy.as_str(),
        "max_concurrency_cap": energy.max_concurrency_cap(),
        "effort_level": effort_level.as_str(),
        "context_budget_tokens": effort_level.context_budget_tokens(),
        "retry_limit": effort_level.retry_limit(),
        "selected_strategy": selected_strategy,
        "policy_source": policy_source,
        "learned_accuracy": learned.as_ref().map(|(_, a)| (*a * 1000.0).round() / 1000.0),
        "selected_model": selected_model,
        "explainability": {
            "why_model": model_reason,
            "why_effort": format!("difficulty={} under energy_profile={}", intel.difficulty.as_str(), energy.as_str()),
            "why_specialists": format!("domains={:?}, verification_required={}", intel.domains, intel.verification_required),
        },
        "intelligence_plan": intel.to_json()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn kernel_prefers_loaded_shared_model_and_gaming_pauses_concurrency() {
        let p = kernel_plan(
            "Update spelling in README",
            EnergyProfile::Gaming,
            Some("qwen3:8b"),
            14336,
            true,
            None,
        );
        assert_eq!(p["max_concurrency_cap"], 0);
        assert_eq!(p["selected_model"], "qwen3:8b");
        assert!(p["first_ideology_shared_model"].as_bool().unwrap());
    }

    #[test]
    fn self_learning_policy_promotes_verified_high_accuracy_strategy() {
        let tmp = std::env::temp_dir().join(format!(
            "orch-learn-{}.db",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        for _ in 0..4 {
            record_task_outcome(
                &tmp,
                &TaskOutcomeRecord {
                    domain: "backend".into(),
                    difficulty: "moderate".into(),
                    strategy: "single_step_by_step".into(),
                    model_id: "qwen3:8b".into(),
                    verified_correct: true,
                    consumed_tokens: 180,
                    latency_ms: 1200.0,
                    energy_joules: Some(72.0),
                },
            )
            .unwrap();
        }
        let learned = learned_strategy(&tmp, "backend", "moderate");
        assert_eq!(learned, Some(("single_step_by_step".into(), 1.0)));
        let _ = std::fs::remove_file(&tmp);
    }
}
