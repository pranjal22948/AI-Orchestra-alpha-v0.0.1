// SPDX-License-Identifier: Apache-2.0
//! Orchestra Guardian — strictly read-only system health monitor (Project Genesis Wave 4).
//!
//! Security invariants:
//! - Read-only only: never repairs filesystems, never deletes snapshots, never resets
//!   Btrfs corruption counters, never executes privileged maintenance.
#![allow(dead_code)]

use serde_json::{json, Value};
use std::process::Command;

fn read_trimmed(path: &str) -> Option<String> {
    std::fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn read_meminfo_kib(key: &str) -> Option<u64> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix(key) {
            return rest.split_whitespace().next()?.parse::<u64>().ok();
        }
    }
    None
}

fn read_btrfs_corruption_errs() -> Option<u64> {
    let out = Command::new("btrfs")
        .args(["device", "stats", "/"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut total: u64 = 0;
    let mut found = false;
    for line in stdout.lines() {
        if line.contains(".corruption_errs") {
            if let Some(v) = line.split_whitespace().last().and_then(|s| s.parse::<u64>().ok()) {
                total = total.saturating_add(v);
                found = true;
            }
        }
    }
    found.then_some(total)
}

fn read_cpu_temp_c() -> Option<f64> {
    let mut best: Option<f64> = None;
    if let Ok(entries) = std::fs::read_dir("/sys/class/thermal") {
        for entry in entries.flatten().take(16) {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with("thermal_zone") {
                continue;
            }
            let tp = entry.path().join("temp");
            if let Ok(raw) = std::fs::read_to_string(tp) {
                if let Ok(milli) = raw.trim().parse::<f64>() {
                    let c = milli / 1000.0;
                    if (0.0..=130.0).contains(&c) {
                        best = Some(best.map_or(c, |prev| prev.max(c)));
                    }
                }
            }
        }
    }
    best.map(|v| (v * 10.0).round() / 10.0)
}

fn read_battery() -> Value {
    let cap = read_trimmed("/sys/class/power_supply/BAT0/capacity")
        .and_then(|s| s.parse::<u64>().ok());
    let status = read_trimmed("/sys/class/power_supply/BAT0/status");
    json!({
        "present": cap.is_some(),
        "capacity_pct": cap,
        "status": status,
    })
}

fn read_tmp_free_gib() -> Option<f64> {
    let out = Command::new("df")
        .args(["-Pk", "/tmp"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let line = String::from_utf8_lossy(&out.stdout)
        .lines()
        .nth(1)?
        .to_string();
    let avail_kib = line.split_whitespace().nth(3)?.parse::<f64>().ok()?;
    Some(((avail_kib / (1024.0 * 1024.0)) * 100.0).round() / 100.0)
}

pub fn collect_health_snapshot() -> Value {
    let mem_total_kib = read_meminfo_kib("MemTotal:");
    let mem_avail_kib = read_meminfo_kib("MemAvailable:");
    let swap_total_kib = read_meminfo_kib("SwapTotal:");
    let swap_free_kib = read_meminfo_kib("SwapFree:");
    let btrfs_corruption = read_btrfs_corruption_errs();
    let cpu_temp_c = read_cpu_temp_c();
    let tmp_free_gib = read_tmp_free_gib();

    let mut warnings: Vec<&'static str> = Vec::new();
    if let Some(c) = btrfs_corruption {
        if c > 0 {
            warnings.push("btrfs_corruption_errors_present_readonly_evidence_preserved");
        }
    }
    if let Some(avail) = mem_avail_kib {
        if avail < 4 * 1024 * 1024 {
            warnings.push("host_available_ram_below_4gib_floor");
        }
    }
    if let Some(t) = tmp_free_gib {
        if t < 1.0 {
            warnings.push("tmpfs_free_below_1gib");
        }
    }

    json!({
        "mode": "read_only",
        "modifies_filesystem": false,
        "mem_total_mib": mem_total_kib.map(|k| k / 1024),
        "mem_available_mib": mem_avail_kib.map(|k| k / 1024),
        "swap_used_mib": match (swap_total_kib, swap_free_kib) {
            (Some(t), Some(f)) => Some(t.saturating_sub(f) / 1024),
            _ => None,
        },
        "tmp_free_gib": tmp_free_gib,
        "btrfs_corruption_errs": btrfs_corruption,
        "cpu_temp_max_c": cpu_temp_c,
        "battery": read_battery(),
        "warnings": warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guardian_snapshot_is_read_only_and_structured() {
        let snap = collect_health_snapshot();
        assert_eq!(snap["mode"], "read_only");
        assert_eq!(snap["modifies_filesystem"], false);
        assert!(snap["warnings"].is_array());
        assert!(snap["mem_total_mib"].as_u64().unwrap_or(0) > 0);
    }
}
