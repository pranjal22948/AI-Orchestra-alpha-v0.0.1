// SPDX-License-Identifier: Apache-2.0
//! Process supervision, scoped request tracking, and PID-reuse-safe cancellation
//! for Tauri native commands (RUN-06).

use serde::Serialize;
use std::collections::HashMap;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

static NEXT_REQUEST_SEQ: AtomicU64 = AtomicU64::new(1);

/// Identity-bound tracked subprocess entry.
/// On Linux, `start_ticks` captures field 22 (`starttime`) from `/proc/<pid>/stat`
/// at registration time so a recycled PID belonging to an unrelated process is
/// never signaled.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TrackedProcess {
    pub(crate) pid: u32,
    pub(crate) start_ticks: Option<u64>,
}

impl TrackedProcess {
    pub(crate) fn capture(pid: u32) -> Self {
        Self {
            pid,
            start_ticks: read_proc_start_ticks(pid),
        }
    }
}

pub(crate) struct ActiveRequests(pub(crate) Arc<Mutex<HashMap<String, TrackedProcess>>>);

impl ActiveRequests {
    pub(crate) fn new() -> Self {
        Self(Arc::new(Mutex::new(HashMap::new())))
    }
}

pub(crate) fn normalize_request_id(request_id: Option<String>, prefix: &str) -> String {
    match request_id {
        Some(id) if !id.trim().is_empty() => id.trim().chars().take(128).collect(),
        _ => {
            let seq = NEXT_REQUEST_SEQ.fetch_add(1, Ordering::Relaxed);
            format!("{prefix}-{seq}")
        }
    }
}

pub(crate) struct ActiveRequestGuard<'a> {
    requests: &'a Mutex<HashMap<String, TrackedProcess>>,
    request_id: String,
    active: bool,
}

impl<'a> ActiveRequestGuard<'a> {
    pub(crate) fn register(
        requests: &'a Mutex<HashMap<String, TrackedProcess>>,
        request_id: String,
        pid: u32,
    ) -> Self {
        let tracked = TrackedProcess::capture(pid);
        if let Ok(mut guard) = requests.lock() {
            guard.insert(request_id.clone(), tracked);
        }
        Self {
            requests,
            request_id,
            active: true,
        }
    }

    /// Removes the request from the active map and returns `true` if it was still registered
    /// (i.e. not already claimed by `cancel_request`).
    pub(crate) fn disarm(mut self) -> bool {
        self.active = false;
        if let Ok(mut guard) = self.requests.lock() {
            guard.remove(&self.request_id).is_some()
        } else {
            true
        }
    }
}

impl Drop for ActiveRequestGuard<'_> {
    fn drop(&mut self) {
        if self.active {
            if let Ok(mut guard) = self.requests.lock() {
                guard.remove(&self.request_id);
            }
        }
    }
}

/// Reads immutable process start time (`starttime`, field 22 in `proc(5)`) from
/// `/proc/<pid>/stat` on Linux. Returns `None` on non-Linux or if the process exited.
pub(crate) fn read_proc_start_ticks(pid: u32) -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let rparen = stat.rfind(')')?;
        // Fields after `)` start at field 3 (`state` = index 0), so field 22 (`starttime`) is index 19.
        stat[rparen + 1..]
            .split_whitespace()
            .nth(19)
            .and_then(|s| s.parse::<u64>().ok())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = pid;
        None
    }
}

pub(crate) fn is_pid_alive_non_zombie(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    {
        let stat_path = format!("/proc/{pid}/stat");
        let Ok(stat) = std::fs::read_to_string(&stat_path) else {
            return false;
        };
        if let Some(rparen) = stat.rfind(')') {
            let after = stat[rparen + 1..].trim_start();
            if let Some(state_ch) = after.chars().next() {
                return !matches!(state_ch, 'Z' | 'X');
            }
        }
        false
    }
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        Command::new("kill")
            .args(["-0", &pid.to_string()])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
        false
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProcessIdentityState {
    AliveMatched,
    Exited,
    IdentityMismatch,
}

fn check_process_identity(tp: TrackedProcess) -> ProcessIdentityState {
    if !is_pid_alive_non_zombie(tp.pid) {
        return ProcessIdentityState::Exited;
    }
    if let Some(expected_ticks) = tp.start_ticks {
        if read_proc_start_ticks(tp.pid) != Some(expected_ticks) {
            return ProcessIdentityState::IdentityMismatch;
        }
    }
    ProcessIdentityState::AliveMatched
}

fn process_matches_identity(tp: TrackedProcess) -> bool {
    check_process_identity(tp) == ProcessIdentityState::AliveMatched
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TerminationSummary {
    pub(crate) supported: bool,
    pub(crate) stopped: bool,
    pub(crate) terminated: Vec<u32>,
    pub(crate) already_exited: Vec<u32>,
    pub(crate) identity_mismatch: Vec<u32>,
    pub(crate) failed: Vec<u32>,
    pub(crate) unsupported: Vec<u32>,
}

/// RUN-06: Terminates identity-verified tracked processes and reports honest per-PID outcomes.
/// Never signals a recycled PID whose Linux `starttime` no longer matches, and never reports
/// `stopped = true` on unsupported platforms when PIDs remain un-terminated.
pub(crate) fn terminate_tracked_processes(procs: &[TrackedProcess]) -> TerminationSummary {
    #[cfg(unix)]
    {
        let mut summary = TerminationSummary {
            supported: true,
            stopped: true,
            ..Default::default()
        };
        if procs.is_empty() {
            return summary;
        }
        let mut live = Vec::new();
        for &tp in procs {
            match check_process_identity(tp) {
                ProcessIdentityState::AliveMatched => live.push(tp),
                ProcessIdentityState::Exited => summary.already_exited.push(tp.pid),
                ProcessIdentityState::IdentityMismatch => summary.identity_mismatch.push(tp.pid),
            }
        }
        for &tp in &live {
            if process_matches_identity(tp) {
                let _ = Command::new("kill")
                    .args(["-TERM", &tp.pid.to_string()])
                    .status();
            }
        }
        let deadline = Instant::now() + Duration::from_millis(350);
        while Instant::now() < deadline {
            if !live.iter().any(|&tp| process_matches_identity(tp)) {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let mut needed_kill = false;
        for &tp in &live {
            if process_matches_identity(tp) {
                needed_kill = true;
                let _ = Command::new("kill")
                    .args(["-KILL", &tp.pid.to_string()])
                    .status();
            }
        }
        if needed_kill {
            std::thread::sleep(Duration::from_millis(25));
        }
        for &tp in &live {
            if process_matches_identity(tp) {
                summary.failed.push(tp.pid);
            } else {
                summary.terminated.push(tp.pid);
            }
        }
        summary.stopped = summary.failed.is_empty() && summary.unsupported.is_empty();
        summary
    }
    #[cfg(not(unix))]
    {
        TerminationSummary {
            supported: false,
            stopped: procs.is_empty(),
            terminated: Vec::new(),
            already_exited: Vec::new(),
            identity_mismatch: Vec::new(),
            failed: Vec::new(),
            unsupported: procs.iter().map(|tp| tp.pid).collect(),
        }
    }
}

#[cfg(test)]
pub(crate) fn terminate_pids(pids: &[u32]) -> TerminationSummary {
    let tracked: Vec<TrackedProcess> = pids
        .iter()
        .map(|&pid| TrackedProcess {
            pid,
            start_ticks: None,
        })
        .collect();
    terminate_tracked_processes(&tracked)
}

pub(crate) fn cancel_requests_in_map(
    requests: &Mutex<HashMap<String, TrackedProcess>>,
    request_id: Option<&str>,
) -> serde_json::Value {
    let target_id = request_id.map(str::trim).filter(|s| !s.is_empty());
    let (tracked, remaining_active) = if let Ok(mut guard) = requests.lock() {
        let mut removed = Vec::new();
        if let Some(id) = target_id {
            if let Some(tp) = guard.remove(id) {
                removed.push(tp);
            }
        } else {
            for (_, tp) in guard.drain() {
                removed.push(tp);
            }
        }
        (removed, guard.len())
    } else {
        (Vec::new(), 0)
    };

    let pids: Vec<u32> = tracked.iter().map(|tp| tp.pid).collect();
    let summary = terminate_tracked_processes(&tracked);

    serde_json::json!({
        "stopped": summary.stopped,
        "supported": summary.supported,
        "terminatedPid": summary.terminated.first().copied().or_else(|| pids.first().copied()),
        "terminatedPids": pids,
        "termination": summary,
        "remainingActive": remaining_active
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pid_reuse_guard_refuses_to_kill_process_with_mismatched_start_ticks() {
        #[cfg(target_os = "linux")]
        {
            let mut child = Command::new("sleep")
                .arg("10")
                .spawn()
                .expect("spawn disposable sleep");
            let pid = child.id();
            let real_tp = TrackedProcess::capture(pid);
            assert!(
                real_tp.start_ticks.is_some(),
                "Linux /proc/<pid>/stat starttime must be readable"
            );

            // Simulate a recycled PID by passing a mismatched starttime
            let mismatched = TrackedProcess {
                pid,
                start_ticks: Some(real_tp.start_ticks.unwrap().wrapping_add(999_999)),
            };
            let res = terminate_tracked_processes(&[mismatched]);
            assert!(res.stopped);
            assert_eq!(res.identity_mismatch, vec![pid]);
            assert!(res.already_exited.is_empty());
            assert!(res.terminated.is_empty());
            assert!(
                is_pid_alive_non_zombie(pid),
                "process with mismatched starttime must NOT be signaled"
            );

            // Now terminate cleanly using the genuine tracked identity
            let real_res = terminate_tracked_processes(&[real_tp]);
            let _ = child.wait();
            assert!(real_res.stopped);
            assert_eq!(real_res.terminated, vec![pid]);
        }
    }
}
