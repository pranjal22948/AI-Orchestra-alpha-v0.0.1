//! Adaptive concurrency scheduler with fail-closed telemetry, hardware-mode
//! classification, pressure states (normal/warning/throttle/pause/emergency),
//! elapsed-time + tick cooldowns, model grouping, and starvation prevention.
#![allow(dead_code)]

use crate::resource::{policy_slots, HardwareProfile};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::time::{Duration, Instant};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutionMode {
    CpuOnly,
    Gpu,
    HybridCpuGpu,
    Unknown,
    Unavailable,
}

impl ExecutionMode {
    pub fn from_name(name: &str) -> Self {
        match name.trim().to_lowercase().as_str() {
            "cpu" | "cpu-only" => Self::CpuOnly,
            "gpu" | "gpu-only" => Self::Gpu,
            "hybrid" | "hybrid-cpu-gpu" => Self::HybridCpuGpu,
            "unavailable" => Self::Unavailable,
            _ => Self::Unknown,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::CpuOnly => "cpu-only",
            Self::Gpu => "gpu",
            Self::HybridCpuGpu => "hybrid-cpu-gpu",
            Self::Unknown => "unknown",
            Self::Unavailable => "unavailable",
        }
    }

    pub fn requires_gpu_telemetry(self) -> bool {
        matches!(self, Self::Gpu | Self::HybridCpuGpu)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HardwareMode {
    CpuOnly,
    GpuActive,
    Unknown,
    Unavailable,
}

impl HardwareMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CpuOnly => "cpu-only",
            Self::GpuActive => "gpu-active",
            Self::Unknown => "unknown",
            Self::Unavailable => "unavailable",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressureState {
    Normal,
    Warning,
    Throttle,
    Pause,
    EmergencyStop,
}

impl PressureState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Warning => "warning",
            Self::Throttle => "throttle",
            Self::Pause => "pause",
            Self::EmergencyStop => "emergency-stop",
        }
    }
}

pub fn classify_hardware_mode(hw: &HardwareProfile) -> HardwareMode {
    if hw.total_ram_mib.is_none() || hw.available_ram_mib.is_none() {
        return HardwareMode::Unavailable;
    }
    if hw.gpu_name.is_some()
        || hw.gpu_total_vram_mib.is_some_and(|v| v > 0)
        || hw.gpu_free_vram_mib.is_some()
    {
        return HardwareMode::GpuActive;
    }
    if hw.os.is_empty() {
        return HardwareMode::Unknown;
    }
    HardwareMode::CpuOnly
}

#[derive(Clone, Debug)]
pub struct SchedulerPolicy {
    pub max_slots: usize,
    pub min_ram_mib: u64,
    pub min_vram_mib: u64,
    pub max_temp_c: u64,
    pub cooldown_ticks: u64,
    pub cooldown_duration: Duration,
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
            cooldown_duration: Duration::from_millis(0),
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
pub struct SchedulerDecision {
    pub tick: u64,
    pub admitted: usize,
    pub raw_target: usize,
    pub paused: bool,
    pub hardware_mode: HardwareMode,
    pub execution_mode: ExecutionMode,
    pub pressure_state: PressureState,
    pub reasons: Vec<String>,
}

impl SchedulerDecision {
    pub fn to_json(&self) -> Value {
        json!({
            "tick": self.tick,
            "admitted_concurrency": self.admitted,
            "raw_target": self.raw_target,
            "paused": self.paused,
            "hardware_mode": self.hardware_mode.as_str(),
            "execution_mode": self.execution_mode.as_str(),
            "pressure_state": self.pressure_state.as_str(),
            "reasons": self.reasons,
            "kv_cache_note": "Reducing request concurrency does not automatically free preallocated engine KV-cache memory."
        })
    }
}

#[derive(Clone, Debug)]
pub struct AdaptiveScheduler {
    pub policy: SchedulerPolicy,
    pub current_concurrency: usize,
    pub tick: u64,
    pub last_change_tick: u64,
    pub last_change_at: Option<Instant>,
    pub stable_headroom_ticks: u64,
}

impl AdaptiveScheduler {
    pub fn new(policy: SchedulerPolicy) -> Self {
        Self {
            policy,
            current_concurrency: 1,
            tick: 0,
            last_change_tick: 0,
            last_change_at: None,
            stable_headroom_ticks: 0,
        }
    }

    pub fn raw_limit_with_mode(
        &self,
        profile: OperatingProfile,
        hw: &HardwareProfile,
        exec_mode: ExecutionMode,
        context_pool_ok: bool,
    ) -> (usize, HardwareMode, PressureState, Vec<String>) {
        let mut reasons = Vec::new();
        let mode = classify_hardware_mode(hw);
        if matches!(
            exec_mode,
            ExecutionMode::Unknown | ExecutionMode::Unavailable
        ) {
            reasons.push("execution_mode_unknown_or_unavailable".into());
            return (0, mode, PressureState::Pause, reasons);
        }
        if profile == OperatingProfile::Gaming {
            reasons.push("gaming_profile".into());
            return (0, mode, PressureState::Pause, reasons);
        }
        if !context_pool_ok {
            reasons.push("context_pool_exceeded".into());
            return (0, mode, PressureState::Pause, reasons);
        }
        // Fail closed on missing, negative, non-finite, or stale telemetry age.
        match hw.telemetry_age_secs {
            None => {
                reasons.push("missing_telemetry_age".into());
                return (0, mode, PressureState::Pause, reasons);
            }
            Some(age) if !age.is_finite() || !(0.0..=60.0).contains(&age) => {
                reasons.push("telemetry_stale_or_invalid".into());
                return (0, mode, PressureState::Pause, reasons);
            }
            Some(_) => {}
        }
        let Some(total) = hw.total_ram_mib.filter(|&t| t > 0) else {
            reasons.push("missing_ram_telemetry".into());
            return (0, HardwareMode::Unavailable, PressureState::Pause, reasons);
        };
        let avail = if hw.os == "wsl" {
            match (hw.available_ram_mib, hw.host_available_mib) {
                (Some(g), Some(h)) => g.min(h),
                _ => {
                    reasons.push("wsl_host_ram_missing".into());
                    return (0, HardwareMode::Unavailable, PressureState::Pause, reasons);
                }
            }
        } else {
            let Some(a) = hw.available_ram_mib else {
                reasons.push("missing_ram_telemetry".into());
                return (0, HardwareMode::Unavailable, PressureState::Pause, reasons);
            };
            a
        };
        if avail > total {
            reasons.push("inconsistent_ram_telemetry".into());
            return (0, HardwareMode::Unknown, PressureState::Pause, reasons);
        }

        // Emergency conditions require immediate termination / abort.
        let mut emergency = false;
        if avail < self.policy.min_ram_mib / 2 {
            reasons.push("critical_ram_exhaustion".into());
            emergency = true;
        }
        if hw
            .gpu_temp_c
            .is_some_and(|t| t >= self.policy.max_temp_c.saturating_add(5))
        {
            reasons.push("critical_gpu_thermal_emergency".into());
            emergency = true;
        }
        if hw.cpu_temp_c.is_some_and(|t| t >= 95) {
            reasons.push("critical_cpu_thermal_emergency".into());
            emergency = true;
        }
        if emergency {
            return (0, mode, PressureState::EmergencyStop, reasons);
        }

        let mut n = self
            .policy
            .max_slots
            .min(profile.max_concurrency())
            .min(policy_slots(total) as usize);

        if avail < self.policy.min_ram_mib {
            reasons.push("ram_below_reserve".into());
        }
        if hw.psi_full.is_some_and(|p| !p.is_finite() || p > 5.0) {
            reasons.push("psi_memory_pressure".into());
        }
        if hw.gpu_temp_c.is_some_and(|t| t >= self.policy.max_temp_c) {
            reasons.push("gpu_thermal_throttle".into());
        }
        if hw.cpu_temp_c.is_some_and(|t| t >= 90) {
            reasons.push("cpu_thermal_throttle".into());
        }
        // When active execution mode requires GPU (Gpu or HybridCpuGpu), missing GPU
        // telemetry MUST fail closed rather than silently downgrading to CPU-only.
        if exec_mode.requires_gpu_telemetry() {
            if mode != HardwareMode::GpuActive {
                reasons.push("gpu_telemetry_missing_for_gpu_workload".into());
            }
            if hw.gpu_temp_c.is_none() {
                reasons.push("gpu_temp_unavailable".into());
            }
            if hw
                .gpu_free_vram_mib
                .is_none_or(|v| v < self.policy.min_vram_mib)
            {
                reasons.push("gpu_vram_below_minimum".into());
            }
        }
        if !reasons.is_empty() {
            return (0, mode, PressureState::Pause, reasons);
        }

        let mut pressure = PressureState::Normal;
        if avail < self.policy.min_ram_mib.saturating_add(2048) {
            reasons.push("ram_headroom_tight_cap_1".into());
            n = n.min(1);
            pressure = PressureState::Throttle;
        }
        if exec_mode == ExecutionMode::CpuOnly {
            reasons.push("cpu_only_execution_mode".into());
            n = n.min(1);
        } else if hw
            .gpu_temp_c
            .is_some_and(|t| t >= self.policy.max_temp_c.saturating_sub(5))
        {
            reasons.push("gpu_thermal_warning".into());
            if pressure == PressureState::Normal {
                pressure = PressureState::Warning;
            }
        }
        (n, mode, pressure, reasons)
    }

    pub fn raw_limit_with_reasons(
        &self,
        profile: OperatingProfile,
        hw: &HardwareProfile,
        context_pool_ok: bool,
    ) -> (usize, HardwareMode, PressureState, Vec<String>) {
        let inferred = match classify_hardware_mode(hw) {
            HardwareMode::GpuActive => ExecutionMode::Gpu,
            HardwareMode::CpuOnly => ExecutionMode::CpuOnly,
            HardwareMode::Unknown => ExecutionMode::Unknown,
            HardwareMode::Unavailable => ExecutionMode::Unavailable,
        };
        self.raw_limit_with_mode(profile, hw, inferred, context_pool_ok)
    }

    pub fn raw_limit(&self, profile: OperatingProfile, hw: &HardwareProfile) -> usize {
        self.raw_limit_with_reasons(profile, hw, true).0
    }

    /// Apply immediate scale-down on pressure and tick + elapsed-time cooldown on scale-up.
    pub fn decide_with_mode(
        &mut self,
        profile: OperatingProfile,
        hw: &HardwareProfile,
        exec_mode: ExecutionMode,
        context_pool_ok: bool,
    ) -> SchedulerDecision {
        self.tick += 1;
        let now = Instant::now();
        let (target, mode, pressure, mut reasons) =
            self.raw_limit_with_mode(profile, hw, exec_mode, context_pool_ok);
        if target <= self.current_concurrency {
            if target < self.current_concurrency {
                self.current_concurrency = target;
                self.last_change_tick = self.tick;
                self.last_change_at = Some(now);
            }
            self.stable_headroom_ticks = 0;
            return SchedulerDecision {
                tick: self.tick,
                admitted: self.current_concurrency,
                raw_target: target,
                paused: self.current_concurrency == 0,
                hardware_mode: mode,
                execution_mode: exec_mode,
                pressure_state: pressure,
                reasons,
            };
        }
        self.stable_headroom_ticks += 1;
        let ticks_cooled =
            self.tick.saturating_sub(self.last_change_tick) >= self.policy.cooldown_ticks;
        let time_cooled = self
            .last_change_at
            .is_none_or(|t| now.duration_since(t) >= self.policy.cooldown_duration);
        if ticks_cooled
            && time_cooled
            && self.stable_headroom_ticks >= self.policy.scale_up_stable_ticks
        {
            self.current_concurrency = (self.current_concurrency + 1).min(target);
            self.last_change_tick = self.tick;
            self.last_change_at = Some(now);
            self.stable_headroom_ticks = 0;
        } else {
            reasons.push("cooldown_holding_scale_up".into());
        }
        SchedulerDecision {
            tick: self.tick,
            admitted: self.current_concurrency,
            raw_target: target,
            paused: self.current_concurrency == 0,
            hardware_mode: mode,
            execution_mode: exec_mode,
            pressure_state: pressure,
            reasons,
        }
    }

    pub fn decide_detailed(
        &mut self,
        profile: OperatingProfile,
        hw: &HardwareProfile,
        context_pool_ok: bool,
    ) -> SchedulerDecision {
        let inferred = match classify_hardware_mode(hw) {
            HardwareMode::GpuActive => ExecutionMode::Gpu,
            HardwareMode::CpuOnly => ExecutionMode::CpuOnly,
            HardwareMode::Unknown => ExecutionMode::Unknown,
            HardwareMode::Unavailable => ExecutionMode::Unavailable,
        };
        self.decide_with_mode(profile, hw, inferred, context_pool_ok)
    }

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
    let mut hw = crate::resource::simulation_profile("legion-32")
        .expect("built-in legion-32 simulation profile");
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
        let dec = sched.decide_detailed(*profile, &hw, true);
        trace.push(json!({
            "step": label,
            "profile": format!("{profile:?}").to_lowercase(),
            "available_ram_mib": ram,
            "gpu_temp_c": temp,
            "admitted_concurrency": dec.admitted,
            "pressure_state": dec.pressure_state.as_str(),
            "hardware_mode": dec.hardware_mode.as_str()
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
        let mut hw = simulation_profile("legion-32").unwrap();
        assert_eq!(sched.decide(OperatingProfile::Performance, &hw), 1);
        assert_eq!(sched.decide(OperatingProfile::Performance, &hw), 2);
        hw.gpu_temp_c = Some(86);
        assert_eq!(sched.decide(OperatingProfile::Performance, &hw), 0);
        hw.gpu_temp_c = Some(65);
        assert_eq!(sched.decide(OperatingProfile::Performance, &hw), 0);
        assert_eq!(sched.decide(OperatingProfile::Performance, &hw), 1);
    }

    #[test]
    fn fail_closed_missing_age_gpu_vram_and_emergency_states() {
        let mut sched = AdaptiveScheduler::new(SchedulerPolicy::default());
        let mut hw = simulation_profile("legion-32").unwrap();

        // Missing telemetry age must fail closed
        hw.telemetry_age_secs = None;
        let d_age = sched.decide_detailed(OperatingProfile::Performance, &hw, true);
        assert_eq!(d_age.admitted, 0);
        assert!(d_age.reasons.contains(&"missing_telemetry_age".to_string()));

        // GPU-active with insufficient VRAM must fail closed (0), NOT cap at 1
        hw.telemetry_age_secs = Some(1.0);
        hw.gpu_free_vram_mib = Some(128);
        let d_vram = sched.decide_detailed(OperatingProfile::Performance, &hw, true);
        assert_eq!(d_vram.admitted, 0);
        assert_eq!(d_vram.hardware_mode, HardwareMode::GpuActive);
        assert!(d_vram
            .reasons
            .contains(&"gpu_vram_below_minimum".to_string()));

        // Emergency thermal spike triggers EmergencyStop
        hw.gpu_free_vram_mib = Some(12000);
        hw.gpu_temp_c = Some(92);
        let d_emg = sched.decide_detailed(OperatingProfile::Performance, &hw, true);
        assert_eq!(d_emg.admitted, 0);
        assert_eq!(d_emg.pressure_state, PressureState::EmergencyStop);

        // CPU-only mode remains independently functional without GPU sensors
        let cpu = simulation_profile("cpu-16").unwrap();
        let mut cpu_sched = AdaptiveScheduler::new(SchedulerPolicy::default());
        let d_cpu =
            cpu_sched.decide_with_mode(OperatingProfile::Eco, &cpu, ExecutionMode::CpuOnly, true);
        assert_eq!(d_cpu.hardware_mode, HardwareMode::CpuOnly);
        assert_eq!(d_cpu.execution_mode, ExecutionMode::CpuOnly);
        assert_eq!(d_cpu.admitted, 1);

        // Active GPU execution mode with missing GPU sensors MUST fail closed (never downgrade to CPU-only)
        let d_gpu_missing =
            cpu_sched.decide_with_mode(OperatingProfile::Eco, &cpu, ExecutionMode::Gpu, true);
        assert_eq!(d_gpu_missing.admitted, 0);
        assert!(d_gpu_missing
            .reasons
            .contains(&"gpu_telemetry_missing_for_gpu_workload".to_string()));
    }

    #[test]
    fn gaming_profile_refuses_all_tasks() {
        let mut sched = AdaptiveScheduler::new(SchedulerPolicy::default());
        let hw = simulation_profile("legion-32").unwrap();
        assert_eq!(sched.decide(OperatingProfile::Gaming, &hw), 0);
    }

    #[test]
    fn model_grouping_and_starvation_promotion() {
        let sched = AdaptiveScheduler::new(SchedulerPolicy::default());
        let done = HashSet::new();
        let mut tasks = vec![
            ScheduledTask {
                role: "backend".into(),
                model: "main".into(),
                deps: vec![],
                priority: 2,
                waiting_ticks: 0,
            },
            ScheduledTask {
                role: "frontend".into(),
                model: "main".into(),
                deps: vec![],
                priority: 2,
                waiting_ticks: 0,
            },
            ScheduledTask {
                role: "security-auditor".into(),
                model: "deep".into(),
                deps: vec![],
                priority: 1,
                waiting_ticks: 4,
            },
        ];
        let batch = sched.select_batch(&mut tasks, &done, 2);
        assert_eq!(batch, vec!["security-auditor"]);
    }

    #[test]
    fn evaluate_operating_profile_covers_gaming_balanced_performance_and_unknown() {
        let gaming_pressured = evaluate_operating_profile("gaming", 3000, 12000, 75);
        assert_eq!(gaming_pressured["admitted_concurrency_slots"], json!(0));
        assert_eq!(gaming_pressured["background_inference_paused"], json!(true));
        assert_eq!(gaming_pressured["terminates_unrelated_apps"], json!(false));

        let balanced = evaluate_operating_profile("balanced", 14000, 20000, 62);
        assert_eq!(balanced["admitted_concurrency_slots"], json!(4));

        let perf = evaluate_operating_profile("performance", 14000, 20000, 62);
        assert_eq!(perf["admitted_concurrency_slots"], json!(6));

        let unknown = evaluate_operating_profile("legacy-custom", 14000, 20000, 62);
        assert_eq!(unknown["admitted_concurrency_slots"], json!(2));
    }
}

/// Operating-profile coexistence evaluator (gaming, eco, balanced, performance, deep, headless).
/// Never terminates unrelated foreground apps or modifies OS power plans.
pub fn evaluate_operating_profile(
    profile: &str,
    avail_vram_mib: u64,
    avail_ram_mib: u64,
    gpu_temp_c: u64,
) -> Value {
    let (vram_reserve_mib, ram_reserve_mib, max_slots, temp_cap_c) = match profile {
        "gaming" => (6144u64, 10240u64, 1u64, 72u64),
        "eco" => (3072, 8192, 1, 74),
        "balanced" => (2048, 6144, 4, 80),
        "performance" => (1536, 4096, 6, 84),
        "deep" => (2048, 6144, 2, 82),
        "headless" => (1536, 4096, 4, 83),
        _ => (2048, 6144, 2, 80),
    };
    let thermal_throttle = gpu_temp_c >= temp_cap_c;
    let mem_pressure = avail_vram_mib < vram_reserve_mib || avail_ram_mib < ram_reserve_mib;
    let admitted_slots = if profile == "gaming" && (mem_pressure || thermal_throttle) {
        0
    } else if mem_pressure || thermal_throttle {
        1.min(max_slots)
    } else {
        max_slots
    };
    json!({
        "profile": profile,
        "vram_reserve_mib": vram_reserve_mib,
        "ram_reserve_mib": ram_reserve_mib,
        "temp_cap_c": temp_cap_c,
        "observed_avail_vram_mib": avail_vram_mib,
        "observed_avail_ram_mib": avail_ram_mib,
        "observed_gpu_temp_c": gpu_temp_c,
        "admitted_concurrency_slots": admitted_slots,
        "background_inference_paused": admitted_slots == 0,
        "terminates_unrelated_apps": false,
        "modifies_os_power_plan": false
    })
}
