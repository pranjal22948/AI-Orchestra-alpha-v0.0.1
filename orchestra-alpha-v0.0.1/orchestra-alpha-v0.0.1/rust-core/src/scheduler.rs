//! Adaptive concurrency scheduler with hysteresis, cooldowns, model grouping,
//! and starvation prevention. Validated via deterministic telemetry simulation.
#![allow(dead_code)]

use crate::resource::{policy_slots, HardwareProfile};
use serde_json::{json, Value};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperatingProfile {
    Gaming,
    Eco,
    Balanced,
    Performance,
    Deep,
    CyberLab,
}

impl OperatingProfile {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "gaming" => Some(Self::Gaming),
            "eco" => Some(Self::Eco),
            "balanced" => Some(Self::Balanced),
            "performance" => Some(Self::Performance),
            "deep" => Some(Self::Deep),
            "cyber-lab" => Some(Self::CyberLab),
            _ => None,
        }
    }

    pub fn max_concurrency(self) -> usize {
        match self {
            Self::Gaming => 0,
            Self::Eco | Self::Deep | Self::CyberLab => 1,
            Self::Balanced => 2,
            Self::Performance => 4,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SchedulerPolicy {
    pub max_slots: usize,
    pub min_ram_mib: u64,
    pub min_vram_mib: u64,
    pub max_temp_c: u64,
    pub cooldown_ticks: u64,
    pub scale_up_stable_ticks: u64,
    pub starvation_age_ticks: u64,
}

impl Default for SchedulerPolicy {
    fn default() -> Self {
        Self {
            max_slots: 4,
            min_ram_mib: 8192,
            min_vram_mib: 512,
            max_temp_c: 85,
            cooldown_ticks: 2,
            scale_up_stable_ticks: 2,
            starvation_age_ticks: 4,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ScheduledTask {
    pub role: String,
    pub model: String,
    pub deps: Vec<String>,
    pub priority: u8,
    pub waiting_ticks: u64,
}

#[derive(Clone, Debug)]
pub struct AdaptiveScheduler {
    pub policy: SchedulerPolicy,
    pub current_concurrency: usize,
    pub tick: u64,
    pub last_change_tick: u64,
    pub stable_headroom_ticks: u64,
}

#[derive(Clone, Debug)]
pub struct SchedulerDecision {
    pub tick: u64,
    pub admitted: usize,
    pub raw_target: usize,
    pub paused: bool,
    pub reasons: Vec<String>,
}

impl SchedulerDecision {
    pub fn to_json(&self) -> Value {
        json!({
            "tick": self.tick,
            "admitted_concurrency": self.admitted,
            "raw_target": self.raw_target,
            "paused": self.paused,
            "reasons": self.reasons,
            "kv_cache_note": "Reducing request concurrency does not automatically free preallocated engine KV-cache memory."
        })
    }
}

impl AdaptiveScheduler {
    pub fn new(policy: SchedulerPolicy) -> Self {
        Self {
            policy,
            current_concurrency: 1,
            tick: 0,
            last_change_tick: 0,
            stable_headroom_ticks: 0,
        }
    }

    pub fn raw_limit_with_reasons(
        &self,
        profile: OperatingProfile,
        hw: &HardwareProfile,
        context_pool_ok: bool,
    ) -> (usize, Vec<String>) {
        let mut reasons = Vec::new();
        if profile == OperatingProfile::Gaming {
            reasons.push("gaming_profile".into());
            return (0, reasons);
        }
        if !context_pool_ok {
            reasons.push("context_pool_exceeded".into());
            return (0, reasons);
        }
        if hw.telemetry_age_secs.is_some_and(|age| age > 60.0) {
            reasons.push("telemetry_stale".into());
            return (0, reasons);
        }
        let Some(total) = hw.total_ram_mib else {
            reasons.push("missing_ram_telemetry".into());
            return (0, reasons);
        };
        let avail = if hw.os == "wsl" {
            match (hw.available_ram_mib, hw.host_available_mib) {
                (Some(g), Some(h)) => g.min(h),
                _ => {
                    reasons.push("wsl_host_ram_missing".into());
                    return (0, reasons);
                }
            }
        } else {
            let Some(a) = hw.available_ram_mib else {
                reasons.push("missing_ram_telemetry".into());
                return (0, reasons);
            };
            a
        };
        let mut n = self
            .policy
            .max_slots
            .min(profile.max_concurrency())
            .min(policy_slots(total) as usize);
        if avail < self.policy.min_ram_mib {
            reasons.push("ram_below_reserve".into());
        }
        if hw.psi_full.is_some_and(|p| p > 5.0) {
            reasons.push("psi_memory_pressure".into());
        }
        if hw.gpu_temp_c.is_some_and(|t| t >= self.policy.max_temp_c) {
            reasons.push("gpu_thermal_throttle".into());
        }
        if hw.cpu_temp_c.is_some_and(|t| t >= 90) {
            reasons.push("cpu_thermal_throttle".into());
        }
        if !reasons.is_empty() {
            return (0, reasons);
        }
        if avail < self.policy.min_ram_mib.saturating_add(2048) {
            reasons.push("ram_headroom_tight_cap_1".into());
            n = n.min(1);
        }
        if hw
            .gpu_free_vram_mib
            .is_none_or(|v| v < self.policy.min_vram_mib)
        {
            reasons.push("vram_headroom_low_cap_1".into());
            n = n.min(1);
        }
        (n, reasons)
    }

    /// Compute instantaneous raw concurrency limit from hardware telemetry.
    pub fn raw_limit(&self, profile: OperatingProfile, hw: &HardwareProfile) -> usize {
        self.raw_limit_with_reasons(profile, hw, true).0
    }

    /// Apply immediate scale-down on pressure and hysteresis + cooldown on scale-up,
    /// returning full decision diagnostics for live DAG traces.
    pub fn decide_detailed(
        &mut self,
        profile: OperatingProfile,
        hw: &HardwareProfile,
        context_pool_ok: bool,
    ) -> SchedulerDecision {
        self.tick += 1;
        let (target, mut reasons) = self.raw_limit_with_reasons(profile, hw, context_pool_ok);
        if target <= self.current_concurrency {
            if target < self.current_concurrency {
                self.current_concurrency = target;
                self.last_change_tick = self.tick;
            }
            self.stable_headroom_ticks = 0;
            return SchedulerDecision {
                tick: self.tick,
                admitted: self.current_concurrency,
                raw_target: target,
                paused: self.current_concurrency == 0,
                reasons,
            };
        }
        self.stable_headroom_ticks += 1;
        let cooled_down =
            self.tick.saturating_sub(self.last_change_tick) >= self.policy.cooldown_ticks;
        if cooled_down && self.stable_headroom_ticks >= self.policy.scale_up_stable_ticks {
            self.current_concurrency = (self.current_concurrency + 1).min(target);
            self.last_change_tick = self.tick;
            self.stable_headroom_ticks = 0;
        } else {
            reasons.push("cooldown_holding_scale_up".into());
        }
        SchedulerDecision {
            tick: self.tick,
            admitted: self.current_concurrency,
            raw_target: target,
            paused: self.current_concurrency == 0,
            reasons,
        }
    }

    /// Apply immediate scale-down on pressure and hysteresis + cooldown on scale-up.
    pub fn decide(&mut self, profile: OperatingProfile, hw: &HardwareProfile) -> usize {
        self.decide_detailed(profile, hw, true).admitted
    }

    /// Select up to `admitted` ready tasks grouped by a single model, with starvation promotion.
    pub fn select_batch(
        &self,
        tasks: &mut [ScheduledTask],
        done: &HashSet<String>,
        admitted: usize,
    ) -> Vec<String> {
        if admitted == 0 {
            return Vec::new();
        }
        let mut ready_indices: Vec<usize> = tasks
            .iter()
            .enumerate()
            .filter(|(_, t)| !done.contains(&t.role) && t.deps.iter().all(|d| done.contains(d)))
            .map(|(i, _)| i)
            .collect();
        if ready_indices.is_empty() {
            return Vec::new();
        }
        ready_indices.sort_by(|&a, &b| {
            let ta = &tasks[a];
            let tb = &tasks[b];
            let a_starved = ta.waiting_ticks >= self.policy.starvation_age_ticks;
            let b_starved = tb.waiting_ticks >= self.policy.starvation_age_ticks;
            b_starved
                .cmp(&a_starved)
                .then(tb.priority.cmp(&ta.priority))
                .then(tb.waiting_ticks.cmp(&ta.waiting_ticks))
                .then(ta.role.cmp(&tb.role))
        });
        let chosen_model = tasks[ready_indices[0]].model.clone();
        let chosen: Vec<usize> = ready_indices
            .iter()
            .copied()
            .filter(|&i| tasks[i].model == chosen_model)
            .take(admitted)
            .collect();
        for &i in &ready_indices {
            if !chosen.contains(&i) {
                tasks[i].waiting_ticks += 1;
            }
        }
        chosen.into_iter().map(|i| tasks[i].role.clone()).collect()
    }
}

/// Deterministic scheduler simulation without GPU hardware (labeled simulated).
pub fn simulate_schedule() -> Value {
    let mut sched = AdaptiveScheduler::new(SchedulerPolicy::default());
    let mut hw = crate::resource::simulation_profile("legion-32").unwrap();
    let mut trace = Vec::new();
    let scenarios: &[(&str, OperatingProfile, Option<u64>, Option<u64>)] = &[
        (
            "normal_1",
            OperatingProfile::Performance,
            Some(24576),
            Some(58),
        ),
        (
            "normal_2",
            OperatingProfile::Performance,
            Some(24576),
            Some(60),
        ),
        (
            "normal_3",
            OperatingProfile::Performance,
            Some(24576),
            Some(62),
        ),
        (
            "thermal_spike",
            OperatingProfile::Performance,
            Some(24576),
            Some(86),
        ),
        (
            "thermal_recover_1",
            OperatingProfile::Performance,
            Some(24576),
            Some(70),
        ),
        (
            "thermal_recover_2",
            OperatingProfile::Performance,
            Some(24576),
            Some(66),
        ),
        (
            "gaming_mode",
            OperatingProfile::Gaming,
            Some(24576),
            Some(55),
        ),
    ];
    for (label, profile, ram, temp) in scenarios {
        hw.available_ram_mib = *ram;
        hw.gpu_temp_c = *temp;
        let admitted = sched.decide(*profile, &hw);
        trace.push(json!({
            "step": label,
            "profile": format!("{profile:?}").to_lowercase(),
            "available_ram_mib": ram,
            "gpu_temp_c": temp,
            "admitted_concurrency": admitted
        }));
    }
    json!({
        "simulated": true,
        "scope": "Deterministic scheduler simulation; no physical GPU or real inference",
        "trace": trace
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resource::simulation_profile;

    #[test]
    fn hysteresis_and_immediate_thermal_throttle() {
        let mut sched = AdaptiveScheduler::new(SchedulerPolicy::default());
        let mut hw = simulation_profile("workstation-64gb").unwrap();
        // Starts at 1, requires 2 stable ticks before stepping up to 2.
        assert_eq!(sched.decide(OperatingProfile::Performance, &hw), 1);
        assert_eq!(sched.decide(OperatingProfile::Performance, &hw), 2);
        // Thermal spike drops immediately to 0 with no cooldown delay.
        hw.gpu_temp_c = Some(86);
        assert_eq!(sched.decide(OperatingProfile::Performance, &hw), 0);
        // Recovery steps up gradually after stability ticks.
        hw.gpu_temp_c = Some(60);
        assert_eq!(sched.decide(OperatingProfile::Performance, &hw), 0);
        assert_eq!(sched.decide(OperatingProfile::Performance, &hw), 1);
    }

    #[test]
    fn gaming_profile_refuses_all_tasks() {
        let mut sched = AdaptiveScheduler::new(SchedulerPolicy::default());
        let hw = simulation_profile("legion-32").unwrap();
        assert_eq!(sched.decide(OperatingProfile::Gaming, &hw), 0);
    }

    #[test]
    fn model_grouping_and_starvation_promotion() {
        let sched = AdaptiveScheduler::new(SchedulerPolicy {
            starvation_age_ticks: 2,
            ..SchedulerPolicy::default()
        });
        let mut tasks = vec![
            ScheduledTask {
                role: "backend".into(),
                model: "local-main".into(),
                deps: vec![],
                priority: 5,
                waiting_ticks: 0,
            },
            ScheduledTask {
                role: "frontend".into(),
                model: "local-main".into(),
                deps: vec![],
                priority: 5,
                waiting_ticks: 0,
            },
            ScheduledTask {
                role: "security-auditor".into(),
                model: "local-deep".into(),
                deps: vec![],
                priority: 1,
                waiting_ticks: 2,
            },
        ];
        let done = HashSet::new();
        // Starved deep task is promoted and runs alone (not mixed with local-main).
        let batch = sched.select_batch(&mut tasks, &done, 2);
        assert_eq!(batch, vec!["security-auditor"]);
    }
}
