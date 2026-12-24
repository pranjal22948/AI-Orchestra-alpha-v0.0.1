// SPDX-License-Identifier: Apache-2.0
//! Orchestra Automation Engine — lightweight Rust-first persistent workflow scheduler.
//!
//! Design principles:
//! - Deterministic due-checks never consume AI tokens.
//! - Persistent state uses exclusive `fs2` locking + atomic `.tmp`/`.bak` swap.
//! - Idempotency keys prevent duplicate triggers; `MAX_AUTOMATION_DEPTH` prevents
//!   recursive automation loops.
//! - Actions requiring human approval remain `awaiting_approval` until explicitly
//!   approved; AI backends are strictly bounded by `max_requests` and Shield policy.

use crate::storage::{self, StorageConfig};
use fs2::FileExt;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_AUTOMATION_DEPTH: u32 = 3;
pub const MAX_SEEN_EVENT_KEYS: usize = 500;
pub const MAX_HISTORY_ENTRIES: usize = 200;

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn exponential_backoff_secs(base_secs: u64, attempt: u32, cap_secs: u64) -> u64 {
    let shift = attempt.min(10);
    base_secs
        .max(1)
        .saturating_mul(1u64 << shift)
        .min(cap_secs.max(base_secs.max(1)))
}

#[derive(Clone, Debug)]
pub struct WorkflowDef {
    pub id: String,
    pub name: String,
    /// `manual`, `interval`, or `event`.
    pub trigger_kind: String,
    /// Interval seconds (when `trigger_kind == "interval"`).
    pub interval_secs: u64,
    /// Backend: `deterministic`, `opencode`, `openclaw`, `noca`.
    pub backend: String,
    /// Task prompt or deterministic expression.
    pub payload: String,
    pub requires_approval: bool,
    pub paused: bool,
    pub max_retries: u32,
    pub retry_base_secs: u64,
    pub max_requests: u32,
    pub requests_used: u32,
    pub last_run_unix: u64,
    pub created_unix: u64,
}

impl WorkflowDef {
    pub fn validate(&self) -> Result<(), String> {
        if self.id.trim().is_empty()
            || self.id.len() > 64
            || !self
                .id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err("workflow id must be 1..64 alphanumeric/-/_ chars".into());
        }
        if self.name.trim().is_empty() || self.name.len() > 160 {
            return Err("workflow name must be 1..160 chars".into());
        }
        if !matches!(self.trigger_kind.as_str(), "manual" | "interval" | "event") {
            return Err("trigger_kind must be manual, interval, or event".into());
        }
        if !matches!(
            self.backend.as_str(),
            "deterministic" | "opencode" | "openclaw" | "noca"
        ) {
            return Err("backend must be deterministic, opencode, openclaw, or noca".into());
        }
        if self.payload.trim().is_empty() || self.payload.len() > 4096 {
            return Err("workflow payload must be 1..4096 chars".into());
        }
        Ok(())
    }

    pub fn is_due(&self, now: u64) -> bool {
        if self.paused || self.trigger_kind != "interval" || self.interval_secs == 0 {
            return false;
        }
        self.last_run_unix == 0 || now.saturating_sub(self.last_run_unix) >= self.interval_secs
    }

    fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "trigger_kind": self.trigger_kind,
            "interval_secs": self.interval_secs,
            "backend": self.backend,
            "payload": self.payload,
            "requires_approval": self.requires_approval,
            "paused": self.paused,
            "max_retries": self.max_retries,
            "retry_base_secs": self.retry_base_secs,
            "max_requests": self.max_requests,
            "requests_used": self.requests_used,
            "last_run_unix": self.last_run_unix,
            "created_unix": self.created_unix,
        })
    }

    fn from_json(v: &Value) -> Option<Self> {
        Some(Self {
            id: v.get("id")?.as_str()?.to_string(),
            name: v.get("name")?.as_str()?.to_string(),
            trigger_kind: v.get("trigger_kind")?.as_str()?.to_string(),
            interval_secs: v.get("interval_secs").and_then(Value::as_u64).unwrap_or(0),
            backend: v.get("backend")?.as_str()?.to_string(),
            payload: v.get("payload")?.as_str()?.to_string(),
            requires_approval: v
                .get("requires_approval")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            paused: v.get("paused").and_then(Value::as_bool).unwrap_or(false),
            max_retries: v.get("max_retries").and_then(Value::as_u64).unwrap_or(1) as u32,
            retry_base_secs: v
                .get("retry_base_secs")
                .and_then(Value::as_u64)
                .unwrap_or(5),
            max_requests: v.get("max_requests").and_then(Value::as_u64).unwrap_or(0) as u32,
            requests_used: v.get("requests_used").and_then(Value::as_u64).unwrap_or(0) as u32,
            last_run_unix: v.get("last_run_unix").and_then(Value::as_u64).unwrap_or(0),
            created_unix: v.get("created_unix").and_then(Value::as_u64).unwrap_or(0),
        })
    }
}

#[derive(Clone, Debug)]
struct RunRecord {
    run_id: String,
    workflow_id: String,
    event_key: String,
    status: String,
    backend: String,
    detail: String,
    ai_tokens_used: u64,
    ts_unix: u64,
}

impl RunRecord {
    fn to_json(&self) -> Value {
        json!({
            "run_id": self.run_id,
            "workflow_id": self.workflow_id,
            "event_key": self.event_key,
            "status": self.status,
            "backend": self.backend,
            "detail": self.detail,
            "ai_tokens_used": self.ai_tokens_used,
            "ts_unix": self.ts_unix,
        })
    }

    fn from_json(v: &Value) -> Option<Self> {
        Some(Self {
            run_id: v.get("run_id")?.as_str()?.to_string(),
            workflow_id: v.get("workflow_id")?.as_str()?.to_string(),
            event_key: v.get("event_key")?.as_str()?.to_string(),
            status: v.get("status")?.as_str()?.to_string(),
            backend: v.get("backend")?.as_str()?.to_string(),
            detail: v.get("detail")?.as_str()?.to_string(),
            ai_tokens_used: v.get("ai_tokens_used").and_then(Value::as_u64).unwrap_or(0),
            ts_unix: v.get("ts_unix").and_then(Value::as_u64).unwrap_or(0),
        })
    }
}

#[derive(Default)]
struct AutomationState {
    emergency_stopped: bool,
    global_max_requests: Option<u32>,
    global_requests_used: u32,
    workflows: BTreeMap<String, WorkflowDef>,
    seen_event_keys: BTreeSet<String>,
    history: Vec<RunRecord>,
}

impl AutomationState {
    fn push_history(&mut self, rec: RunRecord) {
        self.history.push(rec);
        if self.history.len() > MAX_HISTORY_ENTRIES {
            let drain = self.history.len() - MAX_HISTORY_ENTRIES;
            self.history.drain(0..drain);
        }
    }

    fn record_event_key(&mut self, key: String) -> bool {
        if self.seen_event_keys.contains(&key) {
            return false;
        }
        if self.seen_event_keys.len() >= MAX_SEEN_EVENT_KEYS {
            if let Some(first) = self.seen_event_keys.iter().next().cloned() {
                self.seen_event_keys.remove(&first);
            }
        }
        self.seen_event_keys.insert(key);
        true
    }

    fn to_json(&self) -> Value {
        let mut wf_map = serde_json::Map::new();
        for (k, v) in &self.workflows {
            wf_map.insert(k.clone(), v.to_json());
        }
        json!({
            "schema": "orchestra-automation/2.0",
            "emergency_stopped": self.emergency_stopped,
            "global_max_requests": self.global_max_requests,
            "global_requests_used": self.global_requests_used,
            "workflows": wf_map,
            "seen_event_keys": self.seen_event_keys.iter().collect::<Vec<_>>(),
            "history": self.history.iter().map(RunRecord::to_json).collect::<Vec<_>>(),
        })
    }

    fn from_json(v: &Value) -> Self {
        let mut st = Self {
            emergency_stopped: v
                .get("emergency_stopped")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            global_max_requests: v
                .get("global_max_requests")
                .and_then(Value::as_u64)
                .map(|n| n as u32),
            global_requests_used: v
                .get("global_requests_used")
                .and_then(Value::as_u64)
                .unwrap_or(0) as u32,
            ..Self::default()
        };
        if let Some(obj) = v.get("workflows").and_then(Value::as_object) {
            for (k, wv) in obj {
                if let Some(wf) = WorkflowDef::from_json(wv) {
                    st.workflows.insert(k.clone(), wf);
                }
            }
        }
        if let Some(arr) = v.get("seen_event_keys").and_then(Value::as_array) {
            for ev in arr {
                if let Some(s) = ev.as_str() {
                    st.seen_event_keys.insert(s.to_string());
                }
            }
        }
        if let Some(arr) = v.get("history").and_then(Value::as_array) {
            for hv in arr {
                if let Some(r) = RunRecord::from_json(hv) {
                    st.history.push(r);
                }
            }
        }
        st
    }
}

pub struct AutomationEngine {
    dir: PathBuf,
}

impl AutomationEngine {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    #[allow(dead_code)]
    pub fn from_storage(cfg: &StorageConfig) -> Self {
        Self::new(cfg.sessions_dir.join("automation"))
    }

    fn state_path(&self) -> PathBuf {
        self.dir.join("workflows.json")
    }

    fn lock_path(&self) -> PathBuf {
        self.dir.join("workflows.lock")
    }

    fn with_locked<T, F>(&self, mutate: bool, f: F) -> Result<T, String>
    where
        F: FnOnce(&mut AutomationState) -> Result<T, String>,
    {
        fs::create_dir_all(&self.dir)
            .map_err(|e| format!("failed to create automation dir: {e}"))?;
        let lock_file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(self.lock_path())
            .map_err(|e| format!("failed to open automation lock: {e}"))?;
        lock_file
            .lock_exclusive()
            .map_err(|e| format!("failed to lock automation state: {e}"))?;

        let path = self.state_path();
        let mut st = if path.exists() {
            let mut file =
                File::open(&path).map_err(|e| format!("failed to open workflows.json: {e}"))?;
            let mut raw = String::new();
            let _ = file.seek(SeekFrom::Start(0));
            file.read_to_string(&mut raw)
                .map_err(|e| format!("failed to read workflows.json: {e}"))?;
            serde_json::from_str::<Value>(&raw)
                .map(|v| AutomationState::from_json(&v))
                .unwrap_or_default()
        } else {
            AutomationState::default()
        };

        let out = f(&mut st);
        if mutate {
            let payload = serde_json::to_string_pretty(&st.to_json())
                .map_err(|e| format!("failed to serialize automation state: {e}"))?;
            storage::atomic_write_bytes(&path, payload.as_bytes())?;
        }
        let _ = lock_file.unlock();
        out
    }

    pub fn add_workflow(&self, mut wf: WorkflowDef) -> Result<Value, String> {
        wf.validate()?;
        wf.created_unix = now_secs();
        self.with_locked(true, |st| {
            let id = wf.id.clone();
            let val = wf.to_json();
            st.workflows.insert(id, wf);
            Ok(json!({"saved": true, "workflow": val}))
        })
    }

    pub fn set_paused(&self, id: &str, paused: bool) -> Result<Value, String> {
        self.with_locked(true, |st| {
            let wf = st
                .workflows
                .get_mut(id)
                .ok_or_else(|| format!("unknown workflow: {id}"))?;
            wf.paused = paused;
            Ok(json!({"id": id, "paused": paused}))
        })
    }

    pub fn set_global_budget(&self, max_requests: Option<u32>) -> Result<Value, String> {
        self.with_locked(true, |st| {
            st.global_max_requests = max_requests;
            Ok(json!({
                "global_max_requests": st.global_max_requests,
                "global_requests_used": st.global_requests_used,
            }))
        })
    }

    pub fn reset_global_budget(&self) -> Result<Value, String> {
        self.with_locked(true, |st| {
            st.global_requests_used = 0;
            Ok(json!({
                "global_max_requests": st.global_max_requests,
                "global_requests_used": st.global_requests_used,
            }))
        })
    }

    pub fn emergency_stop(&self, active: bool) -> Result<Value, String> {
        self.with_locked(true, |st| {
            st.emergency_stopped = active;
            Ok(json!({"emergency_stopped": active}))
        })
    }

    pub fn due_check(&self) -> Result<Value, String> {
        let now = now_secs();
        self.with_locked(false, |st| {
            let due: Vec<String> = if st.emergency_stopped {
                Vec::new()
            } else {
                st.workflows
                    .values()
                    .filter(|w| w.is_due(now))
                    .map(|w| w.id.clone())
                    .collect()
            };
            Ok(json!({
                "checked_at_unix": now,
                "emergency_stopped": st.emergency_stopped,
                "global_max_requests": st.global_max_requests,
                "global_requests_used": st.global_requests_used,
                "ai_tokens_used": 0,
                "due_workflow_ids": due,
            }))
        })
    }

    /// Execute a workflow trigger deterministically with idempotency, recursion
    /// depth protection, budget enforcement, and human-approval gating.
    pub fn trigger(
        &self,
        workflow_id: &str,
        event_key: &str,
        approved: bool,
        depth: u32,
    ) -> Result<Value, String> {
        if depth > MAX_AUTOMATION_DEPTH {
            return Err(format!(
                "recursive automation loop blocked (depth {depth} > max {MAX_AUTOMATION_DEPTH})"
            ));
        }
        let now = now_secs();
        let mut h = Sha256::new();
        h.update(format!("{workflow_id}:{event_key}:{now}").as_bytes());
        let run_id = format!("run_{}", &format!("{:x}", h.finalize())[..12]);

        self.with_locked(true, |st| {
            if st.emergency_stopped {
                return Ok(json!({
                    "run_id": run_id,
                    "workflow_id": workflow_id,
                    "status": "blocked_emergency_stop",
                    "ai_tokens_used": 0,
                }));
            }
            let (wf_paused, wf_req_appr, wf_backend, wf_payload, wf_used, wf_max, wf_retry_base) = {
                let wf = st
                    .workflows
                    .get(workflow_id)
                    .ok_or_else(|| format!("unknown workflow: {workflow_id}"))?;
                (
                    wf.paused,
                    wf.requires_approval,
                    wf.backend.clone(),
                    wf.payload.clone(),
                    wf.requests_used,
                    wf.max_requests,
                    wf.retry_base_secs,
                )
            };
            if wf_paused {
                return Ok(json!({
                    "run_id": run_id,
                    "workflow_id": workflow_id,
                    "status": "skipped_paused",
                    "ai_tokens_used": 0,
                }));
            }
            let dedup_key = format!("{workflow_id}:{event_key}");
            if !st.record_event_key(dedup_key) {
                let rec = RunRecord {
                    run_id: run_id.clone(),
                    workflow_id: workflow_id.to_string(),
                    event_key: event_key.to_string(),
                    status: "skipped_duplicate".to_string(),
                    backend: wf_backend,
                    detail: "duplicate event_key rejected (idempotent)".to_string(),
                    ai_tokens_used: 0,
                    ts_unix: now,
                };
                st.push_history(rec);
                return Ok(json!({
                    "run_id": run_id,
                    "workflow_id": workflow_id,
                    "status": "skipped_duplicate",
                    "ai_tokens_used": 0,
                }));
            }
            if wf_req_appr && !approved {
                let rec = RunRecord {
                    run_id: run_id.clone(),
                    workflow_id: workflow_id.to_string(),
                    event_key: event_key.to_string(),
                    status: "awaiting_approval".to_string(),
                    backend: wf_backend,
                    detail: "explicit human approval required before execution".to_string(),
                    ai_tokens_used: 0,
                    ts_unix: now,
                };
                st.push_history(rec);
                return Ok(json!({
                    "run_id": run_id,
                    "workflow_id": workflow_id,
                    "status": "awaiting_approval",
                    "ai_tokens_used": 0,
                }));
            }
            if wf_backend != "deterministic" {
                if let Some(gmax) = st.global_max_requests {
                    if st.global_requests_used >= gmax {
                        let used = st.global_requests_used;
                        let rec = RunRecord {
                            run_id: run_id.clone(),
                            workflow_id: workflow_id.to_string(),
                            event_key: event_key.to_string(),
                            status: "blocked_global_budget".to_string(),
                            backend: wf_backend,
                            detail: format!("global request budget exhausted ({used}/{gmax})"),
                            ai_tokens_used: 0,
                            ts_unix: now,
                        };
                        st.push_history(rec);
                        return Ok(json!({
                            "run_id": run_id,
                            "workflow_id": workflow_id,
                            "status": "blocked_global_budget",
                            "global_requests_used": used,
                            "global_max_requests": gmax,
                            "ai_tokens_used": 0,
                        }));
                    }
                }
            }
            if wf_backend != "deterministic" && wf_used >= wf_max {
                let rec = RunRecord {
                    run_id: run_id.clone(),
                    workflow_id: workflow_id.to_string(),
                    event_key: event_key.to_string(),
                    status: "blocked_budget".to_string(),
                    backend: wf_backend,
                    detail: format!("request budget exhausted ({wf_used}/{wf_max})"),
                    ai_tokens_used: 0,
                    ts_unix: now,
                };
                st.push_history(rec);
                return Ok(json!({
                    "run_id": run_id,
                    "workflow_id": workflow_id,
                    "status": "blocked_budget",
                    "ai_tokens_used": 0,
                }));
            }

            let (status, detail) = if wf_backend == "deterministic" {
                if let Some(wf) = st.workflows.get_mut(workflow_id) {
                    wf.last_run_unix = now;
                }
                let pred = crate::cascade::predict_and_cascade(&wf_payload);
                if let Some(ans) = pred.deterministic_answer {
                    (
                        "completed".to_string(),
                        format!("deterministic answer={ans} (0 AI tokens, stage={:?})", pred.initial_stage),
                    )
                } else {
                    (
                        "completed".to_string(),
                        format!("deterministic plan stage={:?} (0 AI tokens): {wf_payload}", pred.initial_stage),
                    )
                }
            } else {
                let mut used = wf_used;
                st.global_requests_used = st.global_requests_used.saturating_add(1);
                if let Some(wf) = st.workflows.get_mut(workflow_id) {
                    wf.requests_used = wf.requests_used.saturating_add(1);
                    wf.last_run_unix = now;
                    used = wf.requests_used;
                }
                (
                    "dispatched_plan_only".to_string(),
                    format!(
                        "backend '{wf_backend}' reserved budget ({used}/{wf_max}); execute via Governor+Shield"
                    ),
                )
            };

            let rec = RunRecord {
                run_id: run_id.clone(),
                workflow_id: workflow_id.to_string(),
                event_key: event_key.to_string(),
                status: status.clone(),
                backend: wf_backend.clone(),
                detail: detail.clone(),
                ai_tokens_used: 0,
                ts_unix: now,
            };
            st.push_history(rec);
            Ok(json!({
                "run_id": run_id,
                "workflow_id": workflow_id,
                "backend": wf_backend,
                "status": status,
                "detail": detail,
                "ai_tokens_used": 0,
                "retry_backoff_example_secs": exponential_backoff_secs(wf_retry_base, 1, 300),
            }))
        })
    }

    /// Poll all interval workflows due at `now` and execute each once per window.
    /// Deterministic workflows run with 0 AI tokens. OpenCode workflows execute
    /// only when an explicit loopback `OpencodeBackend` is supplied, after passing
    /// idempotency, approval, emergency-stop, budget, and Shield checks.
    pub fn run_due_once(
        &self,
        opencode: Option<&crate::governor::OpencodeBackend<'_>>,
    ) -> Result<Value, String> {
        let now = now_secs();
        let due_meta: Vec<(String, String, u64, String)> = self.with_locked(false, |st| {
            if st.emergency_stopped {
                return Ok(Vec::new());
            }
            Ok(st
                .workflows
                .values()
                .filter(|w| w.is_due(now))
                .map(|w| {
                    let window = now / w.interval_secs.max(1);
                    (w.id.clone(), w.backend.clone(), window, w.payload.clone())
                })
                .collect())
        })?;

        let mut results = Vec::new();
        for (wf_id, backend, window, payload) in due_meta {
            let event_key = format!("due-{window}");
            let mut r = self.trigger(&wf_id, &event_key, false, 0)?;
            if backend == "opencode" && r["status"] == "dispatched_plan_only" {
                if let Some(oc) = opencode {
                    let pol = match oc.policy {
                        Some(p) => p.clone(),
                        None => crate::shield::Policy::default_policy(),
                    };
                    let dec = crate::shield::evaluate(&pol, "net.request", oc.base_url)?;
                    if let Some(ap) = oc.audit_path {
                        let _ = crate::shield::append_audit(ap, oc.actor, &dec);
                    }
                    if dec.effect != crate::shield::Effect::Allow {
                        r["status"] = json!("blocked_shield");
                        r["shield_decision"] = dec.to_json();
                    } else {
                        let auth = crate::adapters::opencode_auth_header();
                        let model_ref = match (oc.provider, oc.model) {
                            (Some(p), Some(m)) => Some((p, m)),
                            _ => None,
                        };
                        match crate::adapters::opencode_create_session(
                            oc.base_url,
                            auth.as_deref(),
                            "orchestra-automation",
                            None,
                            model_ref,
                            oc.timeout_ms,
                        ) {
                            Ok(created) => {
                                let sid = created["data"]["id"].as_str().unwrap_or("").to_string();
                                let turn = crate::adapters::opencode_prompt_and_wait(
                                    oc.base_url,
                                    auth.as_deref(),
                                    &sid,
                                    &payload,
                                    oc.wait_ms,
                                    oc.timeout_ms,
                                );
                                let _ = crate::adapters::opencode_delete_session(
                                    oc.base_url,
                                    auth.as_deref(),
                                    &sid,
                                    oc.timeout_ms,
                                );
                                match turn {
                                    Ok(t) => {
                                        r["status"] = json!(if t["completed"] == true {
                                            "completed"
                                        } else {
                                            "timed_out"
                                        });
                                        r["answer"] = t["assistant_text"].clone();
                                        r["session_id"] = json!(sid);
                                        r["verified"] = json!(false);
                                    }
                                    Err(e) => {
                                        r["status"] = json!("backend_error");
                                        r["error"] = json!(e);
                                    }
                                }
                            }
                            Err(e) => {
                                r["status"] = json!("backend_error");
                                r["error"] = json!(e);
                            }
                        }
                    }
                }
            }
            results.push(r);
        }

        Ok(json!({
            "ran_at_unix": now,
            "due_count": results.len(),
            "results": results,
        }))
    }
    fn scheduler_lock_path(&self) -> PathBuf {
        self.dir.join("scheduler.lock")
    }

    /// Run a continuous scheduler loop guarded by a single-instance lock file.
    /// Uses bounded 100 ms sleep slices for low idle CPU and fast graceful shutdown.
    pub fn serve(
        &self,
        poll_secs: u64,
        max_ticks: Option<u64>,
        stop_flag: &std::sync::atomic::AtomicBool,
        opencode: Option<&crate::governor::OpencodeBackend<'_>>,
    ) -> Result<Value, String> {
        use std::sync::atomic::Ordering;
        use std::time::Duration;

        fs::create_dir_all(&self.dir)
            .map_err(|e| format!("failed to create automation dir: {e}"))?;
        let sched_lock = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(self.scheduler_lock_path())
            .map_err(|e| format!("failed to open scheduler lock: {e}"))?;
        sched_lock
            .try_lock_exclusive()
            .map_err(|_| "another automation scheduler instance is already running".to_string())?;

        let interval = poll_secs.clamp(1, 3600);
        let mut ticks = 0u64;
        let mut total_dispatched = 0u64;
        let mut all_runs = Vec::new();
        let mut stopped_emergency = false;

        loop {
            if stop_flag.load(Ordering::Relaxed) {
                break;
            }
            if let Some(limit) = max_ticks {
                if ticks >= limit {
                    break;
                }
            }
            ticks += 1;
            let tick_out = self.run_due_once(opencode)?;
            let count = tick_out["due_count"].as_u64().unwrap_or(0);
            total_dispatched = total_dispatched.saturating_add(count);
            if count > 0 {
                all_runs.push(tick_out);
            }
            let emerg = self
                .with_locked(false, |st| Ok(st.emergency_stopped))
                .unwrap_or(false);
            if emerg {
                stopped_emergency = true;
                break;
            }
            if let Some(limit) = max_ticks {
                if ticks >= limit {
                    break;
                }
            }
            let mut waited_ms = 0u64;
            let wait_target_ms = interval.saturating_mul(1000);
            while waited_ms < wait_target_ms {
                if stop_flag.load(Ordering::Relaxed) {
                    break;
                }
                let step = (wait_target_ms - waited_ms).min(100);
                std::thread::sleep(Duration::from_millis(step));
                waited_ms += step;
            }
        }

        let _ = sched_lock.unlock();
        Ok(json!({
            "scheduler": "orchestra-automation-serve/2.0",
            "ticks": ticks,
            "total_dispatched": total_dispatched,
            "poll_secs": interval,
            "stopped_by_signal": stop_flag.load(Ordering::Relaxed),
            "stopped_by_emergency_stop": stopped_emergency,
            "ai_tokens_for_scheduling": 0,
            "runs": all_runs,
        }))
    }
    pub fn status(&self) -> Result<Value, String> {
        self.with_locked(false, |st| {
            let mut wf_list = Vec::new();
            for wf in st.workflows.values() {
                wf_list.push(wf.to_json());
            }
            Ok(json!({
                "automation": "orchestra-automation/2.0",
                "dir": self.dir.to_string_lossy(),
                "emergency_stopped": st.emergency_stopped,
                "global_max_requests": st.global_max_requests,
                "global_requests_used": st.global_requests_used,
                "workflow_count": st.workflows.len(),
                "workflows": wf_list,
                "history_count": st.history.len(),
                "recent_history": st.history.iter().rev().take(20).map(RunRecord::to_json).collect::<Vec<_>>(),
                "openclaw_enabled": false,
                "note": "Automation is modular and optional. Deterministic due checks use 0 AI tokens.",
            }))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "orch-auto-{tag}-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    #[test]
    fn automation_dedup_approval_budget_and_emergency_stop() {
        let dir = temp_dir("flow");
        let eng = AutomationEngine::new(dir.clone());
        eng.add_workflow(WorkflowDef {
            id: "nightly-check".into(),
            name: "Nightly Storage Check".into(),
            trigger_kind: "interval".into(),
            interval_secs: 60,
            backend: "deterministic".into(),
            payload: "storage status".into(),
            requires_approval: true,
            paused: false,
            max_retries: 3,
            retry_base_secs: 5,
            max_requests: 0,
            requests_used: 0,
            last_run_unix: 0,
            created_unix: 0,
        })
        .unwrap();

        let due = eng.due_check().unwrap();
        assert_eq!(due["ai_tokens_used"], 0);
        assert_eq!(due["due_workflow_ids"][0], "nightly-check");

        // Approval required blocks unapproved trigger.
        let r1 = eng.trigger("nightly-check", "ev-1", false, 0).unwrap();
        assert_eq!(r1["status"], "awaiting_approval");

        // Duplicate event_key rejected idempotently.
        let r2 = eng.trigger("nightly-check", "ev-1", true, 0).unwrap();
        assert_eq!(r2["status"], "skipped_duplicate");

        // Fresh approved event executes with 0 AI tokens.
        let r3 = eng.trigger("nightly-check", "ev-2", true, 0).unwrap();
        assert_eq!(r3["status"], "completed");
        assert_eq!(r3["ai_tokens_used"], 0);

        // Recursive depth guard rejects loops.
        assert!(eng.trigger("nightly-check", "ev-loop", true, 4).is_err());

        // Emergency stop blocks all triggers.
        eng.emergency_stop(true).unwrap();
        let r4 = eng.trigger("nightly-check", "ev-3", true, 0).unwrap();
        assert_eq!(r4["status"], "blocked_emergency_stop");

        assert_eq!(exponential_backoff_secs(5, 0, 60), 5);
        assert_eq!(exponential_backoff_secs(5, 2, 60), 20);
        assert_eq!(exponential_backoff_secs(5, 8, 60), 60);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn automation_executes_real_deterministic_math_with_zero_tokens() {
        let dir = temp_dir("real-det");
        let eng = AutomationEngine::new(dir.clone());
        eng.add_workflow(WorkflowDef {
            id: "math-check".into(),
            name: "Zero-LLM Math".into(),
            trigger_kind: "manual".into(),
            interval_secs: 0,
            backend: "deterministic".into(),
            payload: "Compute 17 * 23".into(),
            requires_approval: false,
            paused: false,
            max_retries: 1,
            retry_base_secs: 5,
            max_requests: 0,
            requests_used: 0,
            last_run_unix: 0,
            created_unix: 0,
        })
        .unwrap();
        let res = eng.trigger("math-check", "run-1", false, 0).unwrap();
        assert_eq!(res["status"], "completed");
        assert_eq!(res["ai_tokens_used"], 0);
        let detail = res["detail"].as_str().unwrap_or("");
        assert!(
            detail.contains("391"),
            "expected computed 391 in detail, got: {detail}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn automation_scheduled_due_runs_once_per_window_zero_tokens() {
        let dir = temp_dir("sched-once");
        let eng = AutomationEngine::new(dir.clone());
        eng.add_workflow(WorkflowDef {
            id: "sched-math".into(),
            name: "Scheduled Math".into(),
            trigger_kind: "interval".into(),
            interval_secs: 3600,
            backend: "deterministic".into(),
            payload: "Compute 29 * 17".into(),
            requires_approval: false,
            paused: false,
            max_retries: 1,
            retry_base_secs: 5,
            max_requests: 0,
            requests_used: 0,
            last_run_unix: 0,
            created_unix: 0,
        })
        .unwrap();

        let first = eng.run_due_once(None).unwrap();
        assert_eq!(first["due_count"], 1);
        assert_eq!(first["results"][0]["status"], "completed");
        assert_eq!(first["results"][0]["ai_tokens_used"], 0);
        assert!(first["results"][0]["detail"]
            .as_str()
            .unwrap_or("")
            .contains("493"));

        // Second immediate poll inside the same interval window must NOT re-fire.
        let second = eng.run_due_once(None).unwrap();
        assert_eq!(second["due_count"], 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn automation_serve_runs_ticks_and_honors_single_instance_lock() {
        use std::sync::atomic::AtomicBool;

        let dir = temp_dir("serve-lock");
        let eng = AutomationEngine::new(dir.clone());
        eng.add_workflow(WorkflowDef {
            id: "serve-math".into(),
            name: "Served Math".into(),
            trigger_kind: "interval".into(),
            interval_secs: 3600,
            backend: "deterministic".into(),
            payload: "Compute 13 * 19".into(),
            requires_approval: false,
            paused: false,
            max_retries: 1,
            retry_base_secs: 5,
            max_requests: 0,
            requests_used: 0,
            last_run_unix: 0,
            created_unix: 0,
        })
        .unwrap();

        // Hold scheduler.lock to verify a second concurrent instance is rejected.
        let held = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(dir.join("scheduler.lock"))
            .unwrap();
        held.lock_exclusive().unwrap();
        let stop = AtomicBool::new(false);
        assert!(eng.serve(1, Some(1), &stop, None).is_err());
        held.unlock().unwrap();
        drop(held);

        // With lock released, serve executes one tick and dispatches once.
        let out = eng.serve(1, Some(1), &stop, None).unwrap();
        assert_eq!(out["ticks"], 1);
        assert_eq!(out["total_dispatched"], 1);
        assert_eq!(out["ai_tokens_for_scheduling"], 0);
        let detail = out["runs"][0]["results"][0]["detail"]
            .as_str()
            .unwrap_or("");
        assert!(detail.contains("247"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn automation_global_budget_blocks_across_workflows_and_skips_zero_llm() {
        let dir = temp_dir("global-budget");
        let eng = AutomationEngine::new(dir.clone());
        eng.set_global_budget(Some(1)).unwrap();

        for id in ["ai-one", "ai-two"] {
            eng.add_workflow(WorkflowDef {
                id: id.into(),
                name: id.into(),
                trigger_kind: "manual".into(),
                interval_secs: 0,
                backend: "opencode".into(),
                payload: "Say hi".into(),
                requires_approval: false,
                paused: false,
                max_retries: 1,
                retry_base_secs: 5,
                max_requests: 5,
                requests_used: 0,
                last_run_unix: 0,
                created_unix: 0,
            })
            .unwrap();
        }
        eng.add_workflow(WorkflowDef {
            id: "det-free".into(),
            name: "Det".into(),
            trigger_kind: "manual".into(),
            interval_secs: 0,
            backend: "deterministic".into(),
            payload: "Compute 6 * 7".into(),
            requires_approval: false,
            paused: false,
            max_retries: 1,
            retry_base_secs: 5,
            max_requests: 0,
            requests_used: 0,
            last_run_unix: 0,
            created_unix: 0,
        })
        .unwrap();

        let r1 = eng.trigger("ai-one", "e1", false, 0).unwrap();
        assert_eq!(r1["status"], "dispatched_plan_only");
        // Second distinct workflow must be blocked by global budget (1/1).
        let r2 = eng.trigger("ai-two", "e2", false, 0).unwrap();
        assert_eq!(r2["status"], "blocked_global_budget");
        // Deterministic task still runs and consumes 0 global requests.
        let r3 = eng.trigger("det-free", "e3", false, 0).unwrap();
        assert_eq!(r3["status"], "completed");
        assert_eq!(eng.status().unwrap()["global_requests_used"], 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn automation_run_due_sends_opencode_auth_header_and_cleans_session() {
        use std::io::Write;
        use std::net::TcpListener;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        let secret = "dGVzdDppdGVyMTYtc2VjcmV0";
        let prev = std::env::var("ORCHESTRA_OPENCODE_AUTH").ok();
        std::env::set_var("ORCHESTRA_OPENCODE_AUTH", secret);

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let addr = listener.local_addr().unwrap();
        let authed = Arc::new(AtomicUsize::new(0));
        let deleted = Arc::new(AtomicUsize::new(0));
        let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let authed_c = Arc::clone(&authed);
        let deleted_c = Arc::clone(&deleted);
        let done_c = Arc::clone(&done);

        let handle = std::thread::spawn(move || {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while !done_c.load(Ordering::Relaxed) && std::time::Instant::now() < deadline {
                let mut s = match listener.accept() {
                    Ok((stream, _)) => stream,
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(std::time::Duration::from_millis(10));
                        continue;
                    }
                    Err(_) => break,
                };
                let _ = s.set_nonblocking(false);
                let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(2)));
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let has_auth = req
                    .lines()
                    .any(|l| l.eq_ignore_ascii_case(&format!("authorization: Basic {secret}")));
                if !has_auth {
                    let resp = "HTTP/1.1 401 Unauthorized\r\nConnection: close\r\nContent-Length: 2\r\n\r\n{}";
                    let _ = s.write_all(resp.as_bytes());
                    let _ = s.flush();
                    let _ = s.shutdown(std::net::Shutdown::Write);
                    continue;
                }
                authed_c.fetch_add(1, Ordering::SeqCst);
                let (code, body) = if req.starts_with("POST /api/session ") {
                    ("200 OK", r#"{"data":{"id":"ses_qa01test123456"}}"#)
                } else if req.starts_with("POST /api/session/ses_qa01test123456/prompt ") {
                    ("200 OK", r#"{"data":{"id":"msg_1","type":"user"}}"#)
                } else if req.starts_with("GET /api/session/ses_qa01test123456/message ") {
                    (
                        "200 OK",
                        r#"{"data":[{"type":"assistant","content":[{"type":"text","text":"auth-verified"}]}]}"#,
                    )
                } else if req.starts_with("GET /api/session/ses_qa01test123456 ") {
                    (
                        "200 OK",
                        r#"{"data":{"id":"ses_qa01test123456","status":"idle"}}"#,
                    )
                } else if req.starts_with("DELETE /api/session/ses_qa01test123456 ") {
                    deleted_c.fetch_add(1, Ordering::SeqCst);
                    ("204 No Content", "")
                } else {
                    ("404 Not Found", "{}")
                };
                let resp = format!(
                    "HTTP/1.1 {code}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
                let _ = s.write_all(resp.as_bytes());
                let _ = s.flush();
                let _ = s.shutdown(std::net::Shutdown::Write);
            }
        });

        let dir = temp_dir("qa01-auth");
        let eng = AutomationEngine::new(dir.clone());
        eng.add_workflow(WorkflowDef {
            id: "ai-auth".into(),
            name: "Auth Regression".into(),
            trigger_kind: "interval".into(),
            interval_secs: 3600,
            backend: "opencode".into(),
            payload: "Verify auth".into(),
            requires_approval: false,
            paused: false,
            max_retries: 1,
            retry_base_secs: 5,
            max_requests: 1,
            requests_used: 0,
            last_run_unix: 0,
            created_unix: 0,
        })
        .unwrap();

        let url = format!("http://{addr}");
        let oc = crate::governor::OpencodeBackend {
            base_url: &url,
            provider: Some("opencode"),
            model: Some("deepseek-v4.1-flash-free"),
            wait_ms: 3000,
            timeout_ms: 3000,
            policy: None,
            audit_path: None,
            actor: "qa01-test",
        };
        let out = eng.run_due_once(Some(&oc)).unwrap();
        done.store(true, Ordering::Relaxed);
        let _ = handle.join();

        match prev {
            Some(v) => std::env::set_var("ORCHESTRA_OPENCODE_AUTH", v),
            None => std::env::remove_var("ORCHESTRA_OPENCODE_AUTH"),
        }

        let serialized = out.to_string();
        assert!(!serialized.contains(secret));
        assert_eq!(out["results"][0]["status"], "completed", "full out: {out}");
        assert_eq!(out["results"][0]["answer"], "auth-verified");
        assert!(authed.load(Ordering::SeqCst) >= 4);
        assert_eq!(deleted.load(Ordering::SeqCst), 1);
        let _ = fs::remove_dir_all(&dir);
    }
}
