//! Unified Rust-native resource accounting and simulation hardware profiles.
//! Unknown measurements are never treated as unlimited capacity, and RAM and VRAM
//! are tracked separately.
#![allow(dead_code)]

use serde_json::{json, Value};

#[derive(Clone, Debug)]
pub struct HardwareProfile {
    pub name: String,
    pub os: String,
    pub cpu: Option<String>,
    pub total_ram_mib: Option<u64>,
    pub available_ram_mib: Option<u64>,
    pub disk_free_gib: Option<f64>,
    pub gpu_name: Option<String>,
    pub gpu_total_vram_mib: Option<u64>,
    pub gpu_free_vram_mib: Option<u64>,
    pub gpu_temp_c: Option<u64>,
    pub cpu_temp_c: Option<u64>,
    pub psi_full: Option<f64>,
    pub headless: bool,
    pub host_available_mib: Option<u64>,
    pub telemetry_age_secs: Option<f64>,
    pub simulated: bool,
}

#[derive(Clone, Debug)]
pub struct ResourceBudget {
    pub ram_reserve_mib: u64,
    pub usable_ram_mib: u64,
    pub usable_vram_mib: u64,
    pub max_slots_by_ram: u64,
    pub telemetry_stale: bool,
    pub thermal_blocked: bool,
    pub memory_blocked: bool,
    pub storage_blocked: bool,
}

pub fn policy_slots(total_mib: u64) -> u64 {
    if total_mib < 24000 {
        1
    } else if total_mib < 48000 {
        2
    } else {
        4
    }
}

pub fn policy_reserve(headless: bool) -> u64 {
    if headless {
        5120
    } else {
        6144
    }
}

impl HardwareProfile {
    pub fn identity_json(&self) -> Value {
        json!({
            "os": self.os,
            "cpu": self.cpu,
            "total_mib": self.total_ram_mib,
            "gpu_name": self.gpu_name,
            "gpu_total_mib": self.gpu_total_vram_mib,
            "headless": self.headless
        })
    }

    pub fn to_json(&self) -> Value {
        json!({
            "total_mib": self.total_ram_mib,
            "available_mib": self.available_ram_mib,
            "disk_free_gib": self.disk_free_gib,
            "gpu_name": self.gpu_name,
            "gpu_free_mib": self.gpu_free_vram_mib,
            "gpu_total_mib": self.gpu_total_vram_mib,
            "os": self.os,
            "headless": self.headless,
            "cpu": self.cpu,
            "host_available_mib": self.host_available_mib,
            "simulated": self.simulated
        })
    }
}

pub fn evaluate_budget(
    hw: &HardwareProfile,
    configured_reserve_mib: u64,
    max_temp_c: u64,
    max_telemetry_age_secs: f64,
) -> ResourceBudget {
    let ram_reserve_mib = policy_reserve(hw.headless).max(configured_reserve_mib);
    let effective_avail = if hw.os == "wsl" {
        match (hw.available_ram_mib, hw.host_available_mib) {
            (Some(a), Some(h)) => Some(a.min(h)),
            _ => None,
        }
    } else {
        hw.available_ram_mib
    };
    let usable_ram_mib = match (hw.total_ram_mib, effective_avail) {
        (Some(total), Some(avail)) if total > 0 => avail.min(total).saturating_sub(ram_reserve_mib),
        _ => 0,
    };
    let usable_vram_mib = match (&hw.gpu_name, hw.gpu_free_vram_mib, hw.gpu_total_vram_mib) {
        (Some(_), Some(free), Some(total)) => free.min(total).saturating_sub(3072),
        _ => 0,
    };
    let max_slots_by_ram = hw.total_ram_mib.map_or(1, policy_slots);
    let telemetry_stale = hw
        .telemetry_age_secs
        .is_none_or(|age| !age.is_finite() || !(0.0..=max_telemetry_age_secs).contains(&age));
    let thermal_blocked =
        hw.gpu_temp_c.is_some_and(|t| t >= max_temp_c) || hw.cpu_temp_c.is_some_and(|t| t >= 90);
    let memory_blocked = effective_avail.is_none_or(|a| a < ram_reserve_mib)
        || hw
            .psi_full
            .is_some_and(|p| !p.is_finite() || !(0.0..=5.0).contains(&p));
    let storage_blocked = hw.disk_free_gib.is_none_or(|d| !d.is_finite() || d < 10.0);

    ResourceBudget {
        ram_reserve_mib,
        usable_ram_mib,
        usable_vram_mib,
        max_slots_by_ram,
        telemetry_stale,
        thermal_blocked,
        memory_blocked,
        storage_blocked,
    }
}

/// Clearly labeled simulation profiles for deterministic testing without physical GPUs.
/// Never represents physical benchmark results.
pub fn simulation_profile(name: &str) -> Option<HardwareProfile> {
    match name {
        "cpu-16" => Some(HardwareProfile {
            name: "cpu-16".into(),
            os: "windows".into(),
            cpu: Some("example CPU".into()),
            total_ram_mib: Some(16384),
            available_ram_mib: Some(12288),
            disk_free_gib: Some(69.0),
            gpu_name: None,
            gpu_total_vram_mib: None,
            gpu_free_vram_mib: None,
            gpu_temp_c: None,
            cpu_temp_c: Some(55),
            psi_full: None,
            headless: false,
            host_available_mib: None,
            telemetry_age_secs: Some(0.0),
            simulated: true,
        }),
        "legion-32" | "legion-rtx5080-32gb" => Some(HardwareProfile {
            name: name.into(),
            os: "linux".into(),
            cpu: Some("example Core Ultra 9".into()),
            total_ram_mib: Some(32768),
            available_ram_mib: Some(24576),
            disk_free_gib: Some(100.0),
            gpu_name: Some("NVIDIA GeForce RTX 5080 Laptop GPU".into()),
            gpu_total_vram_mib: Some(16384),
            gpu_free_vram_mib: Some(14336),
            gpu_temp_c: Some(58),
            cpu_temp_c: Some(62),
            psi_full: Some(0.0),
            headless: false,
            host_available_mib: None,
            telemetry_age_secs: Some(0.0),
            simulated: true,
        }),
        "i5-1235u-16gb" => Some(HardwareProfile {
            name: "i5-1235u-16gb".into(),
            os: "windows".into(),
            cpu: Some("Intel Core i5-1235U (simulated)".into()),
            total_ram_mib: Some(16384),
            available_ram_mib: Some(10240),
            disk_free_gib: Some(25.0),
            gpu_name: None,
            gpu_total_vram_mib: None,
            gpu_free_vram_mib: None,
            gpu_temp_c: None,
            cpu_temp_c: Some(58),
            psi_full: None,
            headless: false,
            host_available_mib: None,
            telemetry_age_secs: Some(0.0),
            simulated: true,
        }),
        "cpu-8gb" => Some(HardwareProfile {
            name: "cpu-8gb".into(),
            os: "linux".into(),
            cpu: Some("8GB CPU-only (simulated)".into()),
            total_ram_mib: Some(8192),
            available_ram_mib: Some(4096),
            disk_free_gib: Some(30.0),
            gpu_name: None,
            gpu_total_vram_mib: None,
            gpu_free_vram_mib: None,
            gpu_temp_c: None,
            cpu_temp_c: Some(50),
            psi_full: Some(0.0),
            headless: true,
            host_available_mib: None,
            telemetry_age_secs: Some(0.0),
            simulated: true,
        }),
        "cpu-32gb" => Some(HardwareProfile {
            name: "cpu-32gb".into(),
            os: "linux".into(),
            cpu: Some("32GB CPU-only (simulated)".into()),
            total_ram_mib: Some(32768),
            available_ram_mib: Some(24576),
            disk_free_gib: Some(120.0),
            gpu_name: None,
            gpu_total_vram_mib: None,
            gpu_free_vram_mib: None,
            gpu_temp_c: None,
            cpu_temp_c: Some(52),
            psi_full: Some(0.0),
            headless: true,
            host_available_mib: None,
            telemetry_age_secs: Some(0.0),
            simulated: true,
        }),
        "workstation-64gb" => Some(HardwareProfile {
            name: "workstation-64gb".into(),
            os: "linux".into(),
            cpu: Some("64GB Workstation CPU (simulated)".into()),
            total_ram_mib: Some(65536),
            available_ram_mib: Some(53248),
            disk_free_gib: Some(500.0),
            gpu_name: Some("Simulated 24GB Workstation GPU".into()),
            gpu_total_vram_mib: Some(24576),
            gpu_free_vram_mib: Some(22528),
            gpu_temp_c: Some(54),
            cpu_temp_c: Some(55),
            psi_full: Some(0.0),
            headless: true,
            host_available_mib: None,
            telemetry_age_secs: Some(0.0),
            simulated: true,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_resources_do_not_grant_unlimited_capacity() {
        let hw = HardwareProfile {
            name: "unknown".into(),
            os: "linux".into(),
            cpu: None,
            total_ram_mib: None,
            available_ram_mib: None,
            disk_free_gib: None,
            gpu_name: None,
            gpu_total_vram_mib: None,
            gpu_free_vram_mib: None,
            gpu_temp_c: None,
            cpu_temp_c: None,
            psi_full: None,
            headless: false,
            host_available_mib: None,
            telemetry_age_secs: Some(30.0),
            simulated: true,
        };
        let b = evaluate_budget(&hw, 8192, 85, 10.0);
        assert_eq!(b.usable_ram_mib, 0);
        assert_eq!(b.usable_vram_mib, 0);
        assert!(b.memory_blocked);
        assert!(b.storage_blocked);
        assert!(b.telemetry_stale);
    }

    #[test]
    fn simulation_profiles_all_labeled_simulated() {
        for name in [
            "cpu-16",
            "legion-32",
            "i5-1235u-16gb",
            "cpu-8gb",
            "cpu-32gb",
            "legion-rtx5080-32gb",
            "workstation-64gb",
        ] {
            let p = simulation_profile(name).expect("profile must exist");
            assert!(p.simulated);
        }
    }

    #[test]
    fn wsl_missing_host_ram_blocks_memory_budget() {
        let mut p = simulation_profile("cpu-16").unwrap();
        p.os = "wsl".into();
        p.host_available_mib = None;
        let b = evaluate_budget(&p, 8192, 85, 10.0);
        assert_eq!(b.usable_ram_mib, 0);
        assert!(b.memory_blocked);
    }

    #[test]
    fn missing_or_non_finite_telemetry_fails_closed() {
        let mut p = simulation_profile("cpu-16").unwrap();
        p.telemetry_age_secs = None;
        assert!(evaluate_budget(&p, 6144, 85, 10.0).telemetry_stale);
        p.telemetry_age_secs = Some(f64::NAN);
        assert!(evaluate_budget(&p, 6144, 85, 10.0).telemetry_stale);
        p.telemetry_age_secs = Some(-1.0);
        assert!(evaluate_budget(&p, 6144, 85, 10.0).telemetry_stale);
        p.telemetry_age_secs = Some(0.0);
        p.psi_full = Some(f64::NAN);
        assert!(evaluate_budget(&p, 6144, 85, 10.0).memory_blocked);
        p.psi_full = Some(-0.5);
        assert!(evaluate_budget(&p, 6144, 85, 10.0).memory_blocked);
    }
}
