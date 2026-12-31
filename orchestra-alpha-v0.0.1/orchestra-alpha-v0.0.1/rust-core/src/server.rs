// SPDX-License-Identifier: Apache-2.0
// Headless Intelligence Service (Section 85)
// Loopback-by-default HTTP/1.1 JSON API with zero external crate dependencies,
// fail-closed non-loopback authentication, bounded request/header limits,
// per-window rate limiting, and TaskLifecycle + Cascade integration.

use crate::{cascade, guardian, kernel, mission, state_machine, storage};
use serde_json::{json, Value};
use std::collections::{BTreeMap, VecDeque};
use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const DEFAULT_BIND_ADDR: &str = "127.0.0.1:8787";
pub const MAX_HEADER_BYTES: usize = 8 * 1024;
pub const MAX_BODY_BYTES: usize = 64 * 1024;
pub const MAX_RETAINED_JOBS: usize = 256;
pub const MAX_REPLAY_NONCES: usize = 512;
pub const MAX_REQUEST_SKEW_SECS: u64 = 300;
pub const MIN_AUTH_TOKEN_LEN: usize = 16;

#[derive(Clone, Debug)]
pub struct ServerConfig {
    pub bind_addr: String,
    pub auth_token: Option<String>,
    pub rate_limit_per_min: usize,
    pub max_requests: Option<u64>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind_addr: DEFAULT_BIND_ADDR.to_string(),
            auth_token: None,
            rate_limit_per_min: 60,
            max_requests: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct JobRecord {
    pub id: String,
    pub task: String,
    pub profile: String,
    pub status: String,
    pub created_unix_ms: u128,
    pub updated_unix_ms: u128,
    pub cascade_stage: String,
    pub deterministic_answer: Option<String>,
    pub kernel_plan: Value,
    pub lifecycle: Value,
    pub cancelled: bool,
}

impl JobRecord {
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "task": self.task,
            "profile": self.profile,
            "status": self.status,
            "created_unix_ms": self.created_unix_ms,
            "updated_unix_ms": self.updated_unix_ms,
            "cascade_stage": self.cascade_stage,
            "deterministic_answer": self.deterministic_answer,
            "kernel_plan": self.kernel_plan,
            "lifecycle": self.lifecycle,
            "cancelled": self.cancelled,
        })
    }
}

struct ServiceState {
    started_at: Instant,
    bind_addr: String,
    auth_token: Option<String>,
    rate_limit_per_min: usize,
    request_timestamps: VecDeque<Instant>,
    seen_nonces: VecDeque<(String, u64)>,
    active_streams: BTreeMap<String, Arc<AtomicBool>>,
    jobs: BTreeMap<String, JobRecord>,
    job_order: VecDeque<String>,
    next_job_seq: u64,
    total_requests: u64,
}

impl ServiceState {
    fn new(cfg: &ServerConfig, actual_bind: String) -> Self {
        Self {
            started_at: Instant::now(),
            bind_addr: actual_bind,
            auth_token: cfg.auth_token.clone(),
            rate_limit_per_min: cfg.rate_limit_per_min.max(1),
            request_timestamps: VecDeque::new(),
            seen_nonces: VecDeque::new(),
            active_streams: BTreeMap::new(),
            jobs: BTreeMap::new(),
            job_order: VecDeque::new(),
            next_job_seq: 1,
            total_requests: 0,
        }
    }

    /// Freshness-bound + session-scoped replay protection (`X-Orchestra-Nonce` + optional
    /// `X-Orchestra-Timestamp`). Stale timestamps are rejected even after FIFO eviction.
    fn record_nonce_if_fresh(&mut self, session_key: &str, nonce: &str, ts_unix: Option<u64>) -> Result<(), &'static str> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        if let Some(ts) = ts_unix {
            let diff = now.abs_diff(ts);
            if diff > MAX_REQUEST_SKEW_SECS {
                return Err("stale_request_timestamp");
            }
        }
        // Evict entries older than the freshness window first.
        let cutoff = now.saturating_sub(MAX_REQUEST_SKEW_SECS);
        while let Some((_, seen_ts)) = self.seen_nonces.front() {
            if *seen_ts < cutoff {
                self.seen_nonces.pop_front();
            } else {
                break;
            }
        }
        let trimmed = nonce.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        let scoped = format!("{session_key}:{trimmed}");
        if self.seen_nonces.iter().any(|(n, _)| n == &scoped) {
            return Err("replay_detected_or_invalid_nonce");
        }
        if self.seen_nonces.len() >= MAX_REPLAY_NONCES {
            self.seen_nonces.pop_front();
        }
        self.seen_nonces.push_back((scoped, now));
        Ok(())
    }

    fn check_rate_limit(&mut self) -> bool {
        let now = Instant::now();
        let cutoff = Duration::from_secs(60);
        while let Some(&front) = self.request_timestamps.front() {
            if now.duration_since(front) > cutoff {
                self.request_timestamps.pop_front();
            } else {
                break;
            }
        }
        if self.request_timestamps.len() >= self.rate_limit_per_min {
            return false;
        }
        self.request_timestamps.push_back(now);
        true
    }

    fn insert_job(&mut self, record: JobRecord) {
        let id = record.id.clone();
        self.jobs.insert(id.clone(), record);
        self.job_order.push_back(id);
        while self.job_order.len() > MAX_RETAINED_JOBS {
            if let Some(old_id) = self.job_order.pop_front() {
                self.jobs.remove(&old_id);
            }
        }
    }
}

pub fn validate_server_config(cfg: &ServerConfig) -> std::result::Result<SocketAddr, String> {
    let addr: SocketAddr = cfg
        .bind_addr
        .parse()
        .map_err(|e| format!("invalid bind address '{}': {e}", cfg.bind_addr))?;
    let is_loopback = match addr.ip() {
        IpAddr::V4(v4) => v4.is_loopback(),
        IpAddr::V6(v6) => v6.is_loopback(),
    };
    if !is_loopback {
        match cfg.auth_token.as_deref() {
            None => {
                return Err(
                    "refusing to bind non-loopback address without --auth-token / ORCHESTRA_API_TOKEN"
                        .to_string(),
                );
            }
            Some(tok) if tok.len() < MIN_AUTH_TOKEN_LEN => {
                return Err(format!(
                    "non-loopback auth token must be at least {MIN_AUTH_TOKEN_LEN} characters"
                ));
            }
            Some(_) => {}
        }
    } else if let Some(tok) = cfg.auth_token.as_deref() {
        if tok.is_empty() {
            return Err("auth token cannot be empty string".to_string());
        }
    }
    Ok(addr)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn now_unix_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

struct HttpRequest {
    method: String,
    path: String,
    headers: BTreeMap<String, String>,
    body: Vec<u8>,
}

enum ParseError {
    BadRequest(&'static str),
    PayloadTooLarge(&'static str),
    Io,
}

fn read_http_request(stream: &mut TcpStream) -> std::result::Result<HttpRequest, ParseError> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    let header_end = loop {
        if buf.len() > MAX_HEADER_BYTES {
            return Err(ParseError::PayloadTooLarge("request headers exceed 8 KiB"));
        }
        let n = stream.read(&mut chunk).map_err(|_| ParseError::Io)?;
        if n == 0 {
            return Err(ParseError::BadRequest("empty request"));
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
    };

    let header_str = std::str::from_utf8(&buf[..header_end - 4])
        .map_err(|_| ParseError::BadRequest("invalid UTF-8 in headers"))?;
    let mut lines = header_str.split("\r\n");
    let req_line = lines
        .next()
        .ok_or(ParseError::BadRequest("missing request line"))?;
    let mut parts = req_line.split_whitespace();
    let method = parts
        .next()
        .ok_or(ParseError::BadRequest("missing HTTP method"))?
        .to_string();
    let raw_path = parts
        .next()
        .ok_or(ParseError::BadRequest("missing HTTP path"))?;
    let path = raw_path.split('?').next().unwrap_or(raw_path).to_string();

    let mut headers = BTreeMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    let content_length: usize = match headers.get("content-length") {
        Some(v) => v
            .parse::<usize>()
            .map_err(|_| ParseError::BadRequest("invalid Content-Length"))?,
        None => 0,
    };
    if content_length > MAX_BODY_BYTES {
        return Err(ParseError::PayloadTooLarge(
            "request body exceeds 64 KiB limit",
        ));
    }

    let mut body = buf[header_end..].to_vec();
    while body.len() < content_length {
        let remaining = content_length - body.len();
        let to_read = remaining.min(chunk.len());
        let n = stream
            .read(&mut chunk[..to_read])
            .map_err(|_| ParseError::Io)?;
        if n == 0 {
            return Err(ParseError::BadRequest("truncated request body"));
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(content_length);

    Ok(HttpRequest {
        method,
        path,
        headers,
        body,
    })
}

fn write_json_response(stream: &mut TcpStream, status: u16, reason: &str, payload: &Value) {
    let body = serde_json::to_vec(payload).unwrap_or_else(|_| b"{}".to_vec());
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\nX-Orchestra-Service: headless-v1\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(&body);
    let _ = stream.flush();
}

fn handle_request(
    req: &HttpRequest,
    state: &Arc<Mutex<ServiceState>>,
    resource_provider: &dyn Fn() -> Value,
) -> (u16, &'static str, Value) {
    let mut guard = match state.lock() {
        Ok(g) => g,
        Err(_) => {
            return (
                500,
                "Internal Server Error",
                json!({"error": "service state poisoned"}),
            );
        }
    };
    guard.total_requests = guard.total_requests.saturating_add(1);

    if !guard.check_rate_limit() {
        return (
            429,
            "Too Many Requests",
            json!({
                "error": "rate_limit_exceeded",
                "limit_per_min": guard.rate_limit_per_min
            }),
        );
    }

    if let Some(expected_token) = guard.auth_token.as_deref() {
        let provided = req
            .headers
            .get("authorization")
            .and_then(|v| v.strip_prefix("Bearer "))
            .unwrap_or("");
        if !constant_time_eq(provided.as_bytes(), expected_token.as_bytes()) {
            return (
                401,
                "Unauthorized",
                json!({"error": "missing or invalid Bearer token"}),
            );
        }
    }

    let session_key = guard
        .auth_token
        .as_deref()
        .map(|t| {
            let mut h = t.len();
            if let Some(b) = t.as_bytes().first() {
                h = h.wrapping_add(*b as usize);
            }
            format!("s{h}")
        })
        .unwrap_or_else(|| "loopback".to_string());
    let req_ts = req
        .headers
        .get("x-orchestra-timestamp")
        .and_then(|s| s.parse::<u64>().ok());
    if let Some(nonce) = req.headers.get("x-orchestra-nonce") {
        if nonce.len() > 128 {
            return (
                409,
                "Conflict",
                json!({"error": "replay_detected_or_invalid_nonce"}),
            );
        }
        if let Err(code) = guard.record_nonce_if_fresh(&session_key, nonce, req_ts) {
            return (409, "Conflict", json!({"error": code}));
        }
    } else if req_ts.is_some() {
        if let Err(code) = guard.record_nonce_if_fresh(&session_key, "", req_ts) {
            return (409, "Conflict", json!({"error": code}));
        }
    }

    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/health") => {
            let active_jobs = guard
                .jobs
                .values()
                .filter(|j| j.status == "queued" || j.status == "running")
                .count();
            (
                200,
                "OK",
                json!({
                    "status": "ok",
                    "service": "ai-orchestra-headless",
                    "version": env!("CARGO_PKG_VERSION"),
                    "first_ideology": "Agents are not models",
                    "uptime_secs": guard.started_at.elapsed().as_secs(),
                    "bind_addr": guard.bind_addr,
                    "auth_required": guard.auth_token.is_some(),
                    "active_jobs": active_jobs,
                    "retained_jobs": guard.jobs.len(),
                    "total_requests": guard.total_requests,
                }),
            )
        }
        ("GET", "/api/resources") => {
            drop(guard);
            let res = resource_provider();
            (200, "OK", res)
        }
        ("GET", "/api/observatory") => {
            let active_jobs = guard
                .jobs
                .values()
                .filter(|j| j.status == "queued" || j.status == "running")
                .count();
            let active_streams = guard.active_streams.len();
            drop(guard);
            let resources = resource_provider();
            let db = storage::StorageConfig::default_platform()
                .data_root
                .join("missions.db");
            let missions_count = mission::open_db(&db)
                .and_then(|c| mission::list_missions(&c, 200))
                .map(|m| m.len())
                .unwrap_or(0);
            let basalt_probe = crate::basalt::probe_basalt(
                &crate::basalt::BasaltConfig::rtx5090_qwen4_nvfp4_target(),
            );
            let sandbox_probe = crate::sandbox::probe_bwrap(std::path::Path::new("bwrap"));
            let hetero = crate::basalt::probe_heterogeneous_devices();
            let mut unavailable = vec![
                "dflash2_acceptance_rate",
                "gpu_wattage_watts",
                "cpu_package_power_watts",
                "npu_utilization_pct",
            ];
            if basalt_probe["telemetry_available"] != true {
                unavailable.push("basalt_kv_cache_consumption");
                unavailable.push("basalt_prefill_decode_tps");
            }
            (
                200,
                "OK",
                json!({
                    "observatory": "orchestra-observatory/2.0",
                    "resources": resources,
                    "active_jobs": active_jobs,
                    "active_streams": active_streams,
                    "missions_count": missions_count,
                    "sandbox": sandbox_probe,
                    "basalt": basalt_probe,
                    "basalt_profiles": crate::basalt::operating_profiles_json(),
                    "heterogeneous": hetero,
                    "unavailable_metrics": unavailable
                }),
            )
        }
        ("POST", "/api/cancel") => {
            let target_stream = serde_json::from_slice::<Value>(&req.body)
                .ok()
                .and_then(|v| v.get("stream_id").and_then(Value::as_str).map(String::from));
            let mut cancelled_streams = 0usize;
            if let Some(ref sid) = target_stream {
                if let Some(flag) = guard.active_streams.remove(sid) {
                    flag.store(true, Ordering::SeqCst);
                    cancelled_streams = 1;
                }
            } else {
                for (_sid, flag) in std::mem::take(&mut guard.active_streams) {
                    flag.store(true, Ordering::SeqCst);
                    cancelled_streams = cancelled_streams.saturating_add(1);
                }
            }
            let mut cancelled_jobs = 0usize;
            if target_stream.is_none() {
                for job in guard.jobs.values_mut() {
                    if job.status == "queued" || job.status == "running" {
                        job.status = "cancelled".to_string();
                        job.cancelled = true;
                        job.updated_unix_ms = now_unix_ms();
                        cancelled_jobs = cancelled_jobs.saturating_add(1);
                    }
                }
            }
            (
                200,
                "OK",
                json!({
                    "stopped": true,
                    "cancelled_stream": cancelled_streams > 0,
                    "cancelled_streams": cancelled_streams,
                    "cancelled_jobs": cancelled_jobs
                }),
            )
        }
        ("GET", "/api/guardian") => {
            drop(guard);
            (200, "OK", guardian::collect_health_snapshot())
        }
        ("GET", "/api/missions") => {
            drop(guard);
            let db = storage::StorageConfig::default_platform()
                .data_root
                .join("missions.db");
            match mission::open_db(&db).and_then(|c| mission::list_missions(&c, 50)) {
                Ok(rows) => (200, "OK", json!({"count": rows.len(), "missions": rows})),
                Err(e) => (500, "Internal Server Error", json!({"error": e})),
            }
        }
        ("POST", "/api/missions") => {
            drop(guard);
            let parsed: Value = match serde_json::from_slice(&req.body) {
                Ok(v) => v,
                Err(e) => return (400, "Bad Request", json!({"error": format!("invalid JSON: {e}")})),
            };
            let id = parsed.get("id").and_then(Value::as_str).unwrap_or("");
            let objective = parsed.get("objective").and_then(Value::as_str).unwrap_or("");
            let scope = parsed.get("project_scope").and_then(Value::as_str).unwrap_or("mobile");
            let priority = parsed.get("priority").and_then(Value::as_str).unwrap_or("normal");
            let db = storage::StorageConfig::default_platform()
                .data_root
                .join("missions.db");
            match mission::open_db(&db).and_then(|c| {
                mission::create_mission(&c, id, "mobile-owner", objective, scope, priority, 20, 8192, "observer", &[])
            }) {
                Ok(m) => (201, "Created", m),
                Err(e) => (400, "Bad Request", json!({"error": e})),
            }
        }
        ("POST", p) if p.starts_with("/api/missions/") && p.ends_with("/transition") => {
            drop(guard);
            let id = &p["/api/missions/".len()..p.len() - "/transition".len()];
            let parsed: Value = match serde_json::from_slice(&req.body) {
                Ok(v) => v,
                Err(e) => return (400, "Bad Request", json!({"error": format!("invalid JSON: {e}")})),
            };
            let state_str = parsed.get("state").and_then(Value::as_str).unwrap_or("");
            let reason = parsed.get("reason").and_then(Value::as_str).unwrap_or("mobile transition");
            let db = storage::StorageConfig::default_platform()
                .data_root
                .join("missions.db");
            match mission::open_db(&db).and_then(|c| mission::transition_mission(&c, id, state_str, reason)) {
                Ok(m) => (200, "OK", m),
                Err(e) => (400, "Bad Request", json!({"error": e})),
            }
        }
        ("POST", p) if p.starts_with("/api/missions/") && p.ends_with("/run-next") => {
            drop(guard);
            let id = &p["/api/missions/".len()..p.len() - "/run-next".len()];
            let db = storage::StorageConfig::default_platform()
                .data_root
                .join("missions.db");
            match mission::open_db(&db).and_then(|c| mission::run_next_ready_task(&c, id)) {
                Ok(out) => (200, "OK", out),
                Err(e) => (400, "Bad Request", json!({"error": e})),
            }
        }
        ("GET", p) if p.starts_with("/api/missions/") && p.ends_with("/tasks") => {
            drop(guard);
            let id = &p["/api/missions/".len()..p.len() - "/tasks".len()];
            let db = storage::StorageConfig::default_platform()
                .data_root
                .join("missions.db");
            match mission::open_db(&db).and_then(|c| mission::list_tasks(&c, id)) {
                Ok(tasks) => (200, "OK", json!({"mission_id": id, "tasks": tasks})),
                Err(e) => (400, "Bad Request", json!({"error": e})),
            }
        }
        ("POST", p) if p.starts_with("/api/missions/") && p.ends_with("/checkpoint") => {
            drop(guard);
            let id = &p["/api/missions/".len()..p.len() - "/checkpoint".len()];
            let parsed: Value = match serde_json::from_slice(&req.body) {
                Ok(v) => v,
                Err(e) => return (400, "Bad Request", json!({"error": format!("invalid JSON: {e}")})),
            };
            let note = parsed.get("note").and_then(Value::as_str).unwrap_or("");
            let db = storage::StorageConfig::default_platform()
                .data_root
                .join("missions.db");
            match mission::open_db(&db).and_then(|c| mission::checkpoint_mission(&c, id, note)) {
                Ok(m) => (200, "OK", m),
                Err(e) => (400, "Bad Request", json!({"error": e})),
            }
        }
        ("POST", p) if p.starts_with("/api/missions/") && p.ends_with("/execute-worktree") => {
            drop(guard);
            let id = &p["/api/missions/".len()..p.len() - "/execute-worktree".len()];
            let parsed: Value = match serde_json::from_slice(&req.body) {
                Ok(v) => v,
                Err(e) => return (400, "Bad Request", json!({"error": format!("invalid JSON: {e}")})),
            };
            let Some(repo_root) = parsed.get("repo_root").and_then(Value::as_str) else {
                return (400, "Bad Request", json!({"error": "missing 'repo_root'"}));
            };
            let Some(objective) = parsed.get("objective").and_then(Value::as_str) else {
                return (400, "Bad Request", json!({"error": "missing 'objective'"}));
            };
            let compile_prog = parsed
                .get("compile_program")
                .and_then(Value::as_str)
                .unwrap_or("/usr/bin/true");
            let compile_args: Vec<String> = parsed
                .get("compile_args")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect())
                .unwrap_or_default();
            let test_prog = parsed
                .get("test_program")
                .and_then(Value::as_str)
                .unwrap_or("/usr/bin/true");
            let test_args: Vec<String> = parsed
                .get("test_args")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect())
                .unwrap_or_default();
            let use_sandbox = parsed
                .get("use_sandbox")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let worktree_dir = parsed
                .get("worktree_dir")
                .and_then(Value::as_str)
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| std::env::temp_dir().join(format!("orch-http-wt-{id}")));
            let db = storage::StorageConfig::default_platform()
                .data_root
                .join("missions.db");
            let spec = crate::singularity::SingularityMissionSpec {
                mission_id: id.to_string(),
                objective: objective.to_string(),
                repo_root: std::path::PathBuf::from(repo_root),
                worktree_dir,
                compile_cmd: (compile_prog.to_string(), compile_args),
                test_cmd: (test_prog.to_string(), test_args),
                immutable_test_files: Vec::new(),
                max_attempts: 1,
                use_sandbox,
            };
            let cancel = std::sync::atomic::AtomicBool::new(false);
            let mut provider = crate::singularity::VerifyOnlyPatchProvider;
            match mission::open_db(&db).and_then(|c| {
                crate::singularity::run_worktree_mission(&c, &spec, &mut provider, Some(&cancel))
            }) {
                Ok(rep) => (
                    200,
                    "OK",
                    json!({
                        "ok": rep.ok,
                        "mission_state": rep.mission_state,
                        "attempts": rep.attempts,
                        "llm_driven": rep.llm_driven,
                        "sandboxed": spec.use_sandbox,
                        "diagnostics": rep.diagnostics,
                        "final_output": rep.final_output,
                        "checkpoint": rep.checkpoint
                    }),
                ),
                Err(e) => (400, "Bad Request", json!({"error": e})),
            }
        }
        ("GET", "/api/chat/models") => {
            drop(guard);
            let ollama_url = std::env::var("ORCHESTRA_OLLAMA_URL")
                .unwrap_or_else(|_| "http://127.0.0.1:11435".into());
            if !is_strict_loopback_http_url(&ollama_url) {
                return (403, "Forbidden", json!({"error": "non-loopback ollama URL rejected"}));
            }
            let base = ollama_url.trim().trim_end_matches('/');
            let client = build_loopback_http_client(Duration::from_secs(3));
            match client.and_then(|c| c.get(format!("{base}/api/tags")).send()) {
                Ok(r) if r.status().is_success() => {
                    let v: Value = r.json().unwrap_or(json!({"models": []}));
                    let models: Vec<Value> = v["models"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default()
                        .into_iter()
                        .map(|m| json!({"name": m["name"], "size": m["size"]}))
                        .collect();
                    (200, "OK", json!({"online": true, "models": models}))
                }
                _ => (200, "OK", json!({"online": false, "models": []})),
            }
        }
        ("POST", "/api/chat") => {
            drop(guard);
            let parsed: Value = match serde_json::from_slice(&req.body) {
                Ok(v) => v,
                Err(e) => return (400, "Bad Request", json!({"error": format!("invalid JSON: {e}")})),
            };
            let prompt = match parsed.get("prompt").and_then(Value::as_str) {
                Some(p) if !p.trim().is_empty() && p.len() <= 8192 => p.trim(),
                _ => return (400, "Bad Request", json!({"error": "prompt must be 1..=8192 bytes"})),
            };
            let mode = parsed.get("mode").and_then(Value::as_str).unwrap_or("automatic");
            let cas = cascade::predict_and_cascade(prompt);
            if let Some(ans) = cas.deterministic_answer {
                return (
                    200,
                    "OK",
                    json!({
                        "status": "completed",
                        "answer": ans,
                        "backend": "deterministic_zero_llm",
                        "mode": mode,
                        "tokens_used": 0,
                        "verification": "verified (deterministic-recompute)",
                    }),
                );
            }
            if mode == "deterministic_only" {
                return (
                    200,
                    "OK",
                    json!({
                        "status": "blocked",
                        "answer": "Not a bounded deterministic task.",
                        "backend": "deterministic_only",
                        "mode": mode,
                        "tokens_used": 0,
                        "verification": "unverified",
                    }),
                );
            }
            // Loopback Ollama call only if configured / running locally.
            let ollama_url = std::env::var("ORCHESTRA_OLLAMA_URL")
                .unwrap_or_else(|_| "http://127.0.0.1:11435".into());
            if !is_strict_loopback_http_url(&ollama_url) {
                return (403, "Forbidden", json!({"error": "non-loopback ollama URL rejected"}));
            }
            let base = ollama_url.trim().trim_end_matches('/');
            let model = parsed.get("model").and_then(Value::as_str).unwrap_or("qwen2.5:0.5b");
            let body = json!({
                "model": model,
                "prompt": prompt,
                "stream": false,
                "options": { "num_predict": 128 }
            });
            let client = build_loopback_http_client(Duration::from_secs(30));
            match client.and_then(|c| c.post(format!("{base}/api/generate")).json(&body).send()) {
                Ok(resp) if resp.status().is_success() => {
                    let v: Value = resp.json().unwrap_or(json!({}));
                    let ans = v.get("response").and_then(Value::as_str).unwrap_or("").trim();
                    let tok = v.get("eval_count").and_then(Value::as_u64).unwrap_or(0);
                    (
                        200,
                        "OK",
                        json!({
                            "status": "completed",
                            "answer": ans,
                            "backend": format!("laptop_ollama:{model}"),
                            "mode": mode,
                            "tokens_used": tok,
                            "verification": "unverified (local-llm-generation)",
                        }),
                    )
                }
                Ok(resp) => (
                    502,
                    "Bad Gateway",
                    json!({"error": format!("ollama HTTP {}", resp.status())}),
                ),
                Err(_) => (
                    503,
                    "Service Unavailable",
                    json!({"error": "laptop ollama daemon offline"}),
                ),
            }
        }
        ("GET", "/api/nano/profiles") => {
            drop(guard);
            (
                200,
                "OK",
                json!({
                    "target_device": "Pixel 10 (frankel, Tensor G5, arm64-v8a, Android 17)",
                    "bundled_in_apk": false,
                    "download_requires_approval": true,
                    "candidates": [
                        {"id": "smollm2-135m", "size_mb": 95, "status": "requires_approval", "runtime": "llama.cpp / LiteRT"},
                        {"id": "qwen2.5-0.5b", "size_mb": 397, "status": "cached_on_laptop_only", "runtime": "llama.cpp / LiteRT"},
                        {"id": "gemma-3-1b", "size_mb": 650, "status": "requires_approval", "runtime": "LiteRT / MediaPipe"},
                        {"id": "llama-3.2-1b", "size_mb": 720, "status": "requires_approval", "runtime": "ExecuTorch / llama.cpp"},
                        {"id": "qwen3-1.7b", "size_mb": 1100, "status": "requires_approval", "runtime": "llama.cpp Android"},
                    ]
                }),
            )
        }
        ("GET", "/api/jobs") => {
            let list: Vec<Value> = guard
                .job_order
                .iter()
                .rev()
                .filter_map(|id| guard.jobs.get(id).map(JobRecord::to_json))
                .collect();
            (200, "OK", json!({"count": list.len(), "jobs": list}))
        }
        ("POST", "/api/jobs") => {
            let parsed: Value = match serde_json::from_slice(&req.body) {
                Ok(v) => v,
                Err(e) => {
                    return (
                        400,
                        "Bad Request",
                        json!({"error": format!("invalid JSON body: {e}")}),
                    );
                }
            };
            let task = match parsed.get("task").and_then(|v| v.as_str()) {
                Some(t) if !t.trim().is_empty() => t.trim().to_string(),
                _ => {
                    return (
                        400,
                        "Bad Request",
                        json!({"error": "field 'task' must be a non-empty string"}),
                    );
                }
            };
            let profile = parsed
                .get("profile")
                .and_then(|v| v.as_str())
                .unwrap_or("balanced")
                .to_string();

            let seq = guard.next_job_seq;
            guard.next_job_seq = guard.next_job_seq.saturating_add(1);
            let job_id = format!("job-{seq:06}");
            let ts = now_unix_ms();

            let mut lifecycle = state_machine::TaskLifecycle::new(&job_id);
            let _ = lifecycle.transition(state_machine::TaskState::Validated, "api request valid");
            let cascade_est = cascade::predict_and_cascade(&task);
            let _ = lifecycle.transition(
                state_machine::TaskState::Classified,
                cascade_est.initial_stage.as_str(),
            );
            let kplan = kernel::kernel_plan(
                &task,
                kernel::EnergyProfile::parse(&profile),
                None,
                0,
                false,
                None,
            );

            let (status, det_answer) = if let Some(ans) = cascade_est.deterministic_answer.clone() {
                let _ = lifecycle.transition(
                    state_machine::TaskState::Completed,
                    "stage1 deterministic zero-llm solver",
                );
                ("completed".to_string(), Some(ans))
            } else {
                let _ = lifecycle.transition(
                    state_machine::TaskState::Planned,
                    "awaiting inference worker",
                );
                ("queued".to_string(), None)
            };

            let record = JobRecord {
                id: job_id,
                task,
                profile,
                status,
                created_unix_ms: ts,
                updated_unix_ms: ts,
                cascade_stage: cascade_est.initial_stage.as_str().to_string(),
                deterministic_answer: det_answer,
                kernel_plan: kplan,
                lifecycle: lifecycle.to_json(),
                cancelled: false,
            };
            let out = record.to_json();
            guard.insert_job(record);
            (201, "Created", out)
        }
        ("GET", p) if p.starts_with("/api/jobs/") => {
            let id = &p["/api/jobs/".len()..];
            match guard.jobs.get(id) {
                Some(job) => (200, "OK", job.to_json()),
                None => (
                    404,
                    "Not Found",
                    json!({"error": "job not found", "id": id}),
                ),
            }
        }
        ("POST", p) if p.starts_with("/api/jobs/") && p.ends_with("/cancel") => {
            let id = &p["/api/jobs/".len()..p.len() - "/cancel".len()];
            match guard.jobs.get_mut(id) {
                Some(job) => {
                    if job.status == "completed" || job.status == "cancelled" {
                        return (
                            409,
                            "Conflict",
                            json!({
                                "error": "job already in terminal state",
                                "id": id,
                                "status": job.status
                            }),
                        );
                    }
                    job.status = "cancelled".to_string();
                    job.cancelled = true;
                    job.updated_unix_ms = now_unix_ms();
                    (200, "OK", job.to_json())
                }
                None => (
                    404,
                    "Not Found",
                    json!({"error": "job not found", "id": id}),
                ),
            }
        }
        _ => (
            404,
            "Not Found",
            json!({"error": "route not found", "method": req.method, "path": req.path}),
        ),
    }
}

/// Strict structural validation for local-only loopback HTTP base URLs (SEC-02).
/// Rejects embedded credentials (`@`), misleading hostnames (`localhost.evil.com`),
/// non-loopback IPs, query/fragment smuggling, and unexpected schemes.
pub fn is_strict_loopback_http_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.bytes().any(|b| b.is_ascii_control() || b.is_ascii_whitespace()) {
        return false;
    }
    let Some(rest) = trimmed.strip_prefix("http://") else {
        return false;
    };
    if rest.contains('@') || rest.contains('?') || rest.contains('#') || rest.contains('\\') {
        return false;
    }
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, ""),
    };
    if !path.is_empty() && path != "/" {
        return false;
    }
    if authority.is_empty() {
        return false;
    }
    let (host, port_opt) = if let Some(after_bracket) = authority.strip_prefix('[') {
        let Some(end_bracket) = after_bracket.find(']') else {
            return false;
        };
        let ipv6_host = &after_bracket[..end_bracket];
        let tail = &after_bracket[end_bracket + 1..];
        let port = if tail.is_empty() {
            None
        } else if let Some(p) = tail.strip_prefix(':') {
            Some(p)
        } else {
            return false;
        };
        (ipv6_host, port)
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (authority, None),
        }
    };
    if let Some(p) = port_opt {
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        if p.parse::<u16>().map_or(true, |n| n == 0) {
            return false;
        }
    }
    matches!(host.to_ascii_lowercase().as_str(), "127.0.0.1" | "localhost" | "::1")
}

fn build_loopback_http_client(timeout: Duration) -> Result<reqwest::blocking::Client, reqwest::Error> {
    reqwest::blocking::Client::builder()
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .build()
}

pub fn run_server_with_listener<F>(
    listener: TcpListener,
    cfg: ServerConfig,
    shutdown: Arc<AtomicBool>,
    resource_provider: Arc<F>,
) -> io::Result<u64>
where
    F: Fn() -> Value + Send + Sync + 'static,
{
    let actual_bind = listener
        .local_addr()
        .map(|a| a.to_string())
        .unwrap_or_else(|_| cfg.bind_addr.clone());
    let state = Arc::new(Mutex::new(ServiceState::new(&cfg, actual_bind)));
    let handled = Arc::new(AtomicU64::new(0));
    let active_streams = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    const MAX_CONCURRENT_STREAMS: usize = 4;
    listener.set_nonblocking(true)?;

    loop {
        if shutdown.load(Ordering::SeqCst) {
            break;
        }
        if let Some(max) = cfg.max_requests {
            if handled.load(Ordering::SeqCst) >= max {
                break;
            }
        }
        match listener.accept() {
            Ok((mut stream, _peer)) => {
                let _ = stream.set_nonblocking(false);
                match read_http_request(&mut stream) {
                    Ok(req) => {
                        if req.method == "POST" && req.path == "/api/chat/stream" {
                            // Authorize + replay check before opening stream (SEC-08)
                            let auth_err = {
                                let mut g = state.lock().unwrap_or_else(|e| e.into_inner());
                                g.total_requests = g.total_requests.saturating_add(1);
                                if !g.check_rate_limit() {
                                    Some((429, "Too Many Requests", json!({"error": "rate_limit_exceeded"})))
                                } else {
                                    let auth_fail = if let Some(exp) = g.auth_token.as_deref() {
                                        let prov = req
                                            .headers
                                            .get("authorization")
                                            .and_then(|v| v.strip_prefix("Bearer "))
                                            .unwrap_or("");
                                        if !constant_time_eq(prov.as_bytes(), exp.as_bytes()) {
                                            Some((401, "Unauthorized", json!({"error": "missing or invalid Bearer token"})))
                                        } else {
                                            None
                                        }
                                    } else {
                                        None
                                    };
                                    if auth_fail.is_some() {
                                        auth_fail
                                    } else {
                                        let session_key = req
                                            .headers
                                            .get("authorization")
                                            .cloned()
                                            .unwrap_or_else(|| "anon".to_string());
                                        let req_ts = req
                                            .headers
                                            .get("x-orchestra-timestamp")
                                            .and_then(|s| s.parse::<u64>().ok());
                                        if let Some(nonce) = req.headers.get("x-orchestra-nonce") {
                                            if nonce.len() > 128 {
                                                Some((409, "Conflict", json!({"error": "replay_detected_or_invalid_nonce"})))
                                            } else if let Err(code) = g.record_nonce_if_fresh(&session_key, nonce, req_ts) {
                                                Some((409, "Conflict", json!({"error": code})))
                                            } else {
                                                None
                                            }
                                        } else if req_ts.is_some() {
                                            if let Err(code) = g.record_nonce_if_fresh(&session_key, "", req_ts) {
                                                Some((409, "Conflict", json!({"error": code})))
                                            } else {
                                                None
                                            }
                                        } else {
                                            None
                                        }
                                    }
                                }
                            };
                            if let Some((st, rsn, bdy)) = auth_err {
                                write_json_response(&mut stream, st, rsn, &bdy);
                            } else if active_streams.load(Ordering::SeqCst) >= MAX_CONCURRENT_STREAMS {
                                write_json_response(&mut stream, 503, "Service Unavailable", &json!({"error": "too_many_concurrent_streams"}));
                            } else {
                                // RUN-01 / Task 7: Execute streaming on a bounded worker thread with independent
                                // per-stream cancellation ID so cancelling one stream never cancels another.
                                active_streams.fetch_add(1, Ordering::SeqCst);
                                let state_cl = Arc::clone(&state);
                                let active_cl = Arc::clone(&active_streams);
                                let stream_id = crate::enforce::random_hex(12);
                                let cancel_flag = Arc::new(AtomicBool::new(false));
                                if let Ok(mut g) = state_cl.lock() {
                                    g.active_streams.insert(stream_id.clone(), cancel_flag.clone());
                                }
                                std::thread::spawn(move || {
                                    let _guard = scopeguard_decrement(active_cl, Arc::clone(&state_cl), stream_id.clone());
                                    let parsed: Value = serde_json::from_slice(&req.body).unwrap_or(json!({}));
                                    let prompt = parsed.get("prompt").and_then(Value::as_str).unwrap_or("").trim().to_string();
                                    let model = parsed.get("model").and_then(Value::as_str).unwrap_or("qwen2.5:0.5b").to_string();
                                    if prompt.is_empty() || prompt.len() > 8192 {
                                        write_json_response(&mut stream, 400, "Bad Request", &json!({"error": "prompt must be 1..=8192 bytes"}));
                                    } else {
                                        let hdr = "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nTransfer-Encoding: chunked\r\nConnection: close\r\nX-Orchestra-Service: headless-v1\r\n\r\n";
                                        let _ = stream.write_all(hdr.as_bytes());
                                        let send_chunk = |s: &mut TcpStream, v: &Value| -> bool {
                                            let line = format!("{}\n", v);
                                            let bytes = line.as_bytes();
                                            let frame = format!("{:x}\r\n", bytes.len());
                                            s.write_all(frame.as_bytes()).is_ok()
                                                && s.write_all(bytes).is_ok()
                                                && s.write_all(b"\r\n").is_ok()
                                                && s.flush().is_ok()
                                        };
                                        let _ = send_chunk(&mut stream, &json!({"event": "start", "stream_id": stream_id}));
                                        let cas = cascade::predict_and_cascade(&prompt);
                                        if let Some(ans) = cas.deterministic_answer {
                                            let _ = send_chunk(&mut stream, &json!({"event": "token", "text": ans}));
                                            let _ = send_chunk(&mut stream, &json!({"event": "done", "backend": "deterministic_zero_llm", "tokens_used": 0, "verification": "verified (deterministic-recompute)"}));
                                        } else {
                                            let ollama_url = std::env::var("ORCHESTRA_OLLAMA_URL")
                                                .unwrap_or_else(|_| "http://127.0.0.1:11435".into());
                                            if !is_strict_loopback_http_url(&ollama_url) {
                                                let _ = send_chunk(&mut stream, &json!({"event": "error", "error": "non-loopback ollama URL rejected"}));
                                            } else {
                                                let base = ollama_url.trim().trim_end_matches('/');
                                                let client = build_loopback_http_client(Duration::from_secs(60));
                                                let body = json!({
                                                    "model": model,
                                                    "prompt": prompt,
                                                    "stream": true,
                                                    "options": { "num_predict": 160 }
                                                });
                                                match client.and_then(|c| c.post(format!("{base}/api/generate")).json(&body).send()) {
                                                    Ok(resp) if resp.status().is_success() => {
                                                        use std::io::{BufRead, BufReader};
                                                        let reader = BufReader::new(resp);
                                                        let mut eval_count = 0u64;
                                                        let mut was_cancelled = false;
                                                        for line in reader.lines().map_while(Result::ok) {
                                                            if cancel_flag.load(Ordering::SeqCst) {
                                                                was_cancelled = true;
                                                                break;
                                                            }
                                                            if let Ok(v) = serde_json::from_str::<Value>(&line) {
                                                                if let Some(tok) = v.get("response").and_then(Value::as_str) {
                                                                    if !tok.is_empty() && !send_chunk(&mut stream, &json!({"event": "token", "text": tok})) {
                                                                        was_cancelled = true;
                                                                        break;
                                                                    }
                                                                }
                                                                if v.get("done").and_then(Value::as_bool).unwrap_or(false) {
                                                                    eval_count = v.get("eval_count").and_then(Value::as_u64).unwrap_or(0);
                                                                    break;
                                                                }
                                                            }
                                                        }
                                                        let _ = send_chunk(&mut stream, &json!({"event": "done", "cancelled": was_cancelled, "backend": format!("laptop_ollama_stream:{model}"), "tokens_used": eval_count, "verification": if was_cancelled { "cancelled (server-side)" } else { "unverified (local-llm-stream)" }}));
                                                    }
                                                    _ => {
                                                        let _ = send_chunk(&mut stream, &json!({"event": "error", "error": "laptop ollama daemon offline"}));
                                                    }
                                                }
                                            }
                                        }
                                        let _ = stream.write_all(b"0\r\n\r\n");
                                        let _ = stream.flush();
                                    }
                                });
                            }
                        } else {
                            let (status, reason, body) =
                                handle_request(&req, &state, resource_provider.as_ref());
                            write_json_response(&mut stream, status, reason, &body);
                        }
                    }
                    Err(ParseError::PayloadTooLarge(msg)) => {
                        write_json_response(
                            &mut stream,
                            413,
                            "Payload Too Large",
                            &json!({"error": msg}),
                        );
                    }
                    Err(ParseError::BadRequest(msg)) => {
                        write_json_response(
                            &mut stream,
                            400,
                            "Bad Request",
                            &json!({"error": msg}),
                        );
                    }
                    Err(ParseError::Io) => {}
                }
                handled.fetch_add(1, Ordering::SeqCst);
            }
            Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => return Err(e),
        }
    }
    Ok(handled.load(Ordering::SeqCst))
}

pub fn serve<F>(cfg: ServerConfig, resource_provider: F) -> std::result::Result<(), String>
where
    F: Fn() -> Value + Send + Sync + 'static,
{
    let addr = validate_server_config(&cfg)?;
    let listener = TcpListener::bind(addr).map_err(|e| format!("failed to bind {addr}: {e}"))?;
    let actual = listener
        .local_addr()
        .map(|a| a.to_string())
        .unwrap_or_else(|_| addr.to_string());
    println!(
        "{}",
        json!({
            "event": "headless_service_started",
            "bind_addr": actual,
            "auth_required": cfg.auth_token.is_some(),
            "rate_limit_per_min": cfg.rate_limit_per_min
        })
    );
    let shutdown = Arc::new(AtomicBool::new(false));
    let _ = run_server_with_listener(listener, cfg, shutdown, Arc::new(resource_provider))
        .map_err(|e| format!("server error: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw_http_call(addr: SocketAddr, request: &str) -> (u16, Value) {
        let mut s = TcpStream::connect(addr).expect("connect to test server");
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        s.write_all(request.as_bytes()).unwrap();
        s.flush().unwrap();
        let mut resp = String::new();
        s.read_to_string(&mut resp).unwrap();
        let (head, body) = resp.split_once("\r\n\r\n").expect("valid HTTP response");
        let status: u16 = head
            .lines()
            .next()
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse()
            .unwrap();
        let json: Value = serde_json::from_str(body).expect("JSON body");
        (status, json)
    }

    #[test]
    fn non_loopback_bind_requires_strong_auth_token() {
        let no_token = ServerConfig {
            bind_addr: "0.0.0.0:8787".into(),
            auth_token: None,
            ..Default::default()
        };
        assert!(validate_server_config(&no_token).is_err());

        let weak_token = ServerConfig {
            bind_addr: "0.0.0.0:8787".into(),
            auth_token: Some("short".into()),
            ..Default::default()
        };
        assert!(validate_server_config(&weak_token).is_err());

        let strong_token = ServerConfig {
            bind_addr: "0.0.0.0:8787".into(),
            auth_token: Some("orchestra-secret-token-2026".into()),
            ..Default::default()
        };
        assert!(validate_server_config(&strong_token).is_ok());
    }

    #[test]
    fn headless_service_end_to_end_jobs_cancel_auth_and_limits() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_bg = shutdown.clone();
        let cfg = ServerConfig {
            bind_addr: addr.to_string(),
            auth_token: Some("test-token-1234567890".into()),
            rate_limit_per_min: 15,
            max_requests: Some(11),
        };
        let handle = std::thread::spawn(move || {
            run_server_with_listener(
                listener,
                cfg,
                shutdown_bg,
                Arc::new(|| json!({"available_ram_mib": 12000, "vram_free_mib": 14000})),
            )
            .unwrap()
        });

        // 1. Missing token -> 401
        let (st, _) = raw_http_call(addr, "GET /health HTTP/1.1\r\nHost: localhost\r\n\r\n");
        assert_eq!(st, 401);

        // 2. Authorized GET /health -> 200
        let (st, j) = raw_http_call(
            addr,
            "GET /health HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer test-token-1234567890\r\n\r\n",
        );
        assert_eq!(st, 200);
        assert_eq!(j["status"], "ok");
        assert_eq!(j["first_ideology"], "Agents are not models");

        // 3. GET /api/resources -> 200
        let (st, j) = raw_http_call(
            addr,
            "GET /api/resources HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer test-token-1234567890\r\n\r\n",
        );
        assert_eq!(st, 200);
        assert_eq!(j["available_ram_mib"], 12000);

        // 4. POST /api/jobs with deterministic Stage 1 arithmetic -> 201 completed
        let body1 = r#"{"task":"Compute 17 * 23","profile":"balanced"}"#;
        let req1 = format!(
            "POST /api/jobs HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer test-token-1234567890\r\nContent-Length: {}\r\n\r\n{}",
            body1.len(),
            body1
        );
        let (st, j) = raw_http_call(addr, &req1);
        assert_eq!(st, 201);
        assert_eq!(j["status"], "completed");
        assert_eq!(j["deterministic_answer"], "391");

        // 5. POST /api/jobs with complex non-deterministic task -> 201 queued
        let body2 = r#"{"task":"Design a distributed consensus protocol for edge nodes"}"#;
        let req2 = format!(
            "POST /api/jobs HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer test-token-1234567890\r\nContent-Length: {}\r\n\r\n{}",
            body2.len(),
            body2
        );
        let (st, j2) = raw_http_call(addr, &req2);
        assert_eq!(st, 201);
        assert_eq!(j2["status"], "queued");
        let job2_id = j2["id"].as_str().unwrap().to_string();

        // 6. GET /api/jobs/<id> -> 200
        let req3 = format!(
            "GET /api/jobs/{job2_id} HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer test-token-1234567890\r\n\r\n"
        );
        let (st, j3) = raw_http_call(addr, &req3);
        assert_eq!(st, 200);
        assert_eq!(j3["id"], job2_id);

        // 7. POST /api/jobs/<id>/cancel -> 200 cancelled
        let req4 = format!(
            "POST /api/jobs/{job2_id}/cancel HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer test-token-1234567890\r\n\r\n"
        );
        let (st, j4) = raw_http_call(addr, &req4);
        assert_eq!(st, 200);
        assert_eq!(j4["status"], "cancelled");
        assert_eq!(j4["cancelled"], true);

        // 8. Re-cancel terminal job -> 409 Conflict
        let (st, _) = raw_http_call(addr, &req4);
        assert_eq!(st, 409);

        // 9. Oversized Content-Length -> 413 Payload Too Large
        let (st, _) = raw_http_call(
            addr,
            "POST /api/jobs HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer test-token-1234567890\r\nContent-Length: 999999\r\n\r\n{}",
        );
        assert_eq!(st, 413);

        // Replay protection on X-Orchestra-Nonce (GEN-P2-SEC)
        let r1 = "GET /health HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer test-token-1234567890\r\nX-Orchestra-Nonce: once-abc-123\r\n\r\n";
        let (c1, _) = raw_http_call(addr, r1);
        assert_eq!(c1, 200);
        let (c2, v2) = raw_http_call(addr, r1);
        assert_eq!(c2, 409);
        assert_eq!(v2["error"], "replay_detected_or_invalid_nonce");

        shutdown.store(true, Ordering::SeqCst);
        let count = handle.join().unwrap();
        assert_eq!(count, 11);
    }

    #[test]
    fn sec02_strict_loopback_url_rejects_ssrf_bypasses() {
        assert!(is_strict_loopback_http_url("http://127.0.0.1:11435"));
        assert!(is_strict_loopback_http_url("http://localhost:11434"));
        assert!(is_strict_loopback_http_url("http://[::1]:11435"));
        assert!(is_strict_loopback_http_url("http://127.0.0.1:11435/"));
        // SSRF bypasses that starts_with previously allowed:
        assert!(!is_strict_loopback_http_url("http://localhost.evil.com:11435"));
        assert!(!is_strict_loopback_http_url("http://127.0.0.1.evil.com"));
        assert!(!is_strict_loopback_http_url("http://127.0.0.1@evil.com:11435"));
        assert!(!is_strict_loopback_http_url("http://localhost:11435@evil.com"));
        assert!(!is_strict_loopback_http_url("http://127.0.0.1:11435?next=http://evil"));
        assert!(!is_strict_loopback_http_url("http://127.0.0.2:11435"));
        assert!(!is_strict_loopback_http_url("http://169.254.169.254/latest/meta-data"));
        assert!(!is_strict_loopback_http_url("https://127.0.0.1:11435"));
        assert!(!is_strict_loopback_http_url("http://127.0.0.1:0"));
    }

    #[test]
    fn sec08_chat_stream_enforces_replay_nonce_protection() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_cl = Arc::clone(&shutdown);
        let cfg = ServerConfig {
            bind_addr: addr.to_string(),
            auth_token: Some("stream-token-987654321".into()),
            max_requests: Some(2),
            rate_limit_per_min: 100,
        };
        let handle = std::thread::spawn(move || {
            run_server_with_listener(
                listener,
                cfg,
                shutdown_cl,
                Arc::new(|| json!({"ram_avail_gib": 8.0})),
            )
            .unwrap()
        });
        let body = r#"{"prompt":"Compute 6 * 7"}"#;
        let req = format!(
            "POST /api/chat/stream HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer stream-token-987654321\r\nX-Orchestra-Nonce: stream-nonce-1\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            body
        );
        // First request succeeds (200 OK chunked NDJSON)
        let mut s1 = TcpStream::connect(addr).unwrap();
        s1.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        s1.write_all(req.as_bytes()).unwrap();
        let mut out1 = String::new();
        let _ = std::io::Read::read_to_string(&mut s1, &mut out1);
        assert!(out1.starts_with("HTTP/1.1 200 OK"));
        assert!(out1.contains("42"));
        // Replay with same nonce is rejected (409 Conflict)
        let (st2, v2) = raw_http_call(addr, &req);
        assert_eq!(st2, 409);
        assert_eq!(v2["error"], "replay_detected_or_invalid_nonce");

        shutdown.store(true, Ordering::SeqCst);
        let _ = handle.join().unwrap();
    }

    #[test]
    fn task7_independent_stream_cancellation_does_not_cancel_sibling() {
        let cfg = ServerConfig {
            bind_addr: "127.0.0.1:0".into(),
            auth_token: Some("tok-123".into()),
            max_requests: None,
            rate_limit_per_min: 100,
        };
        let state = Arc::new(Mutex::new(ServiceState::new(&cfg, "127.0.0.1:0".into())));
        let flag_a = Arc::new(AtomicBool::new(false));
        let flag_b = Arc::new(AtomicBool::new(false));
        {
            let mut g = state.lock().unwrap();
            g.active_streams.insert("stream-a".into(), Arc::clone(&flag_a));
            g.active_streams.insert("stream-b".into(), Arc::clone(&flag_b));
        }
        let mut hdrs = BTreeMap::new();
        hdrs.insert("authorization".into(), "Bearer tok-123".into());
        let req_a = HttpRequest {
            method: "POST".into(),
            path: "/api/cancel".into(),
            headers: hdrs.clone(),
            body: br#"{"stream_id":"stream-a"}"#.to_vec(),
        };
        let (st, _, v) = handle_request(&req_a, &state, &|| json!({}));
        assert_eq!(st, 200);
        assert_eq!(v["cancelled_streams"], 1);
        assert!(flag_a.load(Ordering::SeqCst));
        assert!(!flag_b.load(Ordering::SeqCst), "sibling stream must remain uncancelled");

        // Broadcast cancel without stream_id cancels remaining stream_b
        let req_all = HttpRequest {
            method: "POST".into(),
            path: "/api/cancel".into(),
            headers: hdrs,
            body: Vec::new(),
        };
        let (st2, _, v2) = handle_request(&req_all, &state, &|| json!({}));
        assert_eq!(st2, 200);
        assert_eq!(v2["cancelled_streams"], 1);
        assert!(flag_b.load(Ordering::SeqCst));
    }
}

struct ActiveStreamGuard {
    counter: Arc<std::sync::atomic::AtomicUsize>,
    state: Arc<Mutex<ServiceState>>,
    stream_id: String,
}
impl Drop for ActiveStreamGuard {
    fn drop(&mut self) {
        if let Ok(mut g) = self.state.lock() {
            g.active_streams.remove(&self.stream_id);
        }
        self.counter.fetch_sub(1, Ordering::SeqCst);
    }
}
fn scopeguard_decrement(
    counter: Arc<std::sync::atomic::AtomicUsize>,
    state: Arc<Mutex<ServiceState>>,
    stream_id: String,
) -> ActiveStreamGuard {
    ActiveStreamGuard {
        counter,
        state,
        stream_id,
    }
}
