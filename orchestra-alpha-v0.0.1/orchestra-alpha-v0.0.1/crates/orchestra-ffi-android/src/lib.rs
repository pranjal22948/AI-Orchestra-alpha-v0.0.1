// SPDX-License-Identifier: Apache-2.0
//! Minimal Android ARM64 Rust FFI/JNI bridge for AI Orchestra Omega Infinity.
//!
//! Explicitly excludes desktop-only dependencies (Bubblewrap, Tauri, CUDA,
//! YARA-X desktop scanners, Python runtimes, desktop process execution).
//! Exposes:
//! - Core initialization and version/capability reporting
//! - Request submission with Governor tier selection and privacy mode enforcement
//! - Request identity and atomic cancellation
//! - Local episodic memory storage/retrieval with strict trust provenance
//! - Resource status with explicit `MetricValue::Unavailable`
//! - Bounded 16-33 ms UI event batching without dropping generated text

use orchestra_protocol::{
    migrate_protocol_json, ExecutionMode, ExecutionTier, GovernorBudget, MetricValue,
    MissionEvent, MissionRequest, MissionResult, ResourceSnapshot, StructuredError,
    UiEventBatcher, DEFAULT_BATCH_INTERVAL_MS, PROTOCOL_VERSION,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AndroidMemoryRecord {
    pub key: String,
    pub content: String,
    pub source: String,
    pub trust: String,
    pub timestamp_ms: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AndroidCoreCapabilities {
    pub core_version: String,
    pub protocol_version: String,
    pub target_arch: String,
    pub privacy_mode: ExecutionMode,
    pub supported_tiers: Vec<ExecutionTier>,
    pub batch_interval_ms: u64,
    pub excluded_desktop_engines: Vec<String>,
}

struct ActiveRequest {
    request_id: String,
    tier: ExecutionTier,
    cancelled: bool,
}

struct AndroidCoreState {
    initialized: bool,
    privacy_mode: ExecutionMode,
    active_requests: HashMap<String, ActiveRequest>,
    cancelled_ids: HashSet<String>,
    memories: Vec<AndroidMemoryRecord>,
    batcher: UiEventBatcher,
}

impl Default for AndroidCoreState {
    fn default() -> Self {
        Self {
            initialized: false,
            privacy_mode: ExecutionMode::StrictOffline,
            active_requests: HashMap::new(),
            cancelled_ids: HashSet::new(),
            memories: Vec::new(),
            batcher: UiEventBatcher::new(DEFAULT_BATCH_INTERVAL_MS, 32, 32 * 1024),
        }
    }
}

static CORE_STATE: OnceLock<Mutex<AndroidCoreState>> = OnceLock::new();

fn state() -> &'static Mutex<AndroidCoreState> {
    CORE_STATE.get_or_init(|| Mutex::new(AndroidCoreState::default()))
}

pub fn init_core(config_json: &str) -> String {
    let parsed: Value = serde_json::from_str(config_json).unwrap_or_else(|_| json!({}));
    let mode = parsed
        .get("privacy_mode")
        .and_then(|v| v.as_str())
        .and_then(ExecutionMode::parse)
        .unwrap_or(ExecutionMode::StrictOffline);
    let interval_ms = parsed
        .get("batch_interval_ms")
        .and_then(|v| v.as_u64())
        .unwrap_or(DEFAULT_BATCH_INTERVAL_MS);

    let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
    guard.initialized = true;
    guard.privacy_mode = mode;
    guard.batcher = UiEventBatcher::new(interval_ms, 32, 32 * 1024);

    let caps = build_capabilities(&guard);
    serde_json::to_string(&caps).unwrap_or_else(|_| "{}".to_string())
}

fn build_capabilities(guard: &AndroidCoreState) -> AndroidCoreCapabilities {
    AndroidCoreCapabilities {
        core_version: env!("CARGO_PKG_VERSION").to_string(),
        protocol_version: PROTOCOL_VERSION.to_string(),
        target_arch: std::env::consts::ARCH.to_string(),
        privacy_mode: guard.privacy_mode,
        supported_tiers: vec![
            ExecutionTier::Tier0Reflex,
            ExecutionTier::Tier1Reasoning,
            ExecutionTier::Tier2DeepMission,
        ],
        batch_interval_ms: guard.batcher.interval_ms(),
        excluded_desktop_engines: vec![
            "bubblewrap".to_string(),
            "tauri".to_string(),
            "cuda".to_string(),
            "yara-x".to_string(),
            "python-runtime".to_string(),
        ],
    }
}

pub fn get_version_and_capabilities() -> String {
    let guard = state().lock().unwrap_or_else(|e| e.into_inner());
    let caps = build_capabilities(&guard);
    serde_json::to_string(&caps).unwrap_or_else(|_| "{}".to_string())
}

pub fn set_privacy_mode(mode_str: &str) -> String {
    let Some(mode) = ExecutionMode::parse(mode_str) else {
        let err = StructuredError::new(
            "INVALID_PRIVACY_MODE",
            format!("Unsupported privacy mode '{}'", mode_str),
            false,
            None,
        );
        return serde_json::to_string(&json!({ "ok": false, "error": err }))
            .unwrap_or_else(|_| "{\"ok\":false}".to_string());
    };
    let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
    guard.privacy_mode = mode;
    serde_json::to_string(&json!({
        "ok": true,
        "privacy_mode": mode,
        "allows_network": mode.allows_network()
    }))
    .unwrap_or_else(|_| "{\"ok\":true}".to_string())
}

pub fn classify_mobile_tier(req: &MissionRequest) -> ExecutionTier {
    if let Some(explicit) = req.requested_tier {
        // Mobile defaults cap automatic Tier 3 unless explicitly requested in Hybrid/DesktopAssisted
        if explicit == ExecutionTier::Tier3OmegaResearch && !req.execution_mode.allows_network() {
            return ExecutionTier::Tier2DeepMission;
        }
        return explicit;
    }
    let low = req.objective.to_ascii_lowercase();
    if low.len() < 48 && !req.requires_tools {
        ExecutionTier::Tier0Reflex
    } else if low.contains("mission") || low.contains("multi-step") || low.contains("refactor") {
        ExecutionTier::Tier2DeepMission
    } else {
        ExecutionTier::Tier1Reasoning
    }
}

pub fn submit_request(request_json: &str, now_ms: u64) -> String {
    let raw: Value = match serde_json::from_str(request_json) {
        Ok(v) => v,
        Err(e) => {
            let err = StructuredError::new(
                "INVALID_REQUEST_JSON",
                format!("Failed to parse MissionRequest JSON: {}", e),
                false,
                None,
            );
            return serde_json::to_string(&json!({ "ok": false, "error": err }))
                .unwrap_or_else(|_| "{\"ok\":false}".to_string());
        }
    };
    let migrated = match migrate_protocol_json(raw) {
        Ok(v) => v,
        Err(err) => {
            return serde_json::to_string(&json!({ "ok": false, "error": err }))
                .unwrap_or_else(|_| "{\"ok\":false}".to_string());
        }
    };
    let req: MissionRequest = match serde_json::from_value(migrated) {
        Ok(r) => r,
        Err(e) => {
            let err = StructuredError::new(
                "INVALID_REQUEST_SCHEMA",
                format!("MissionRequest schema validation failed: {}", e),
                false,
                None,
            );
            return serde_json::to_string(&json!({ "ok": false, "error": err }))
                .unwrap_or_else(|_| "{\"ok\":false}".to_string());
        }
    };

    let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
    // Fail-closed privacy mode enforcement: STRICT_OFFLINE and PHONE_ONLY reject remote targets
    let effective_mode = if !guard.privacy_mode.allows_network() {
        guard.privacy_mode
    } else {
        req.execution_mode
    };
    if req.requires_remote && !effective_mode.allows_network() {
        let err = StructuredError::new(
            "PRIVACY_MODE_BLOCKED",
            format!(
                "Remote execution denied under {:?} privacy policy",
                effective_mode
            ),
            false,
            Some(req.request_id.clone()),
        );
        let _ = guard.batcher.push(MissionEvent::Error { error: err.clone() }, now_ms);
        return serde_json::to_string(&MissionResult {
            protocol_version: PROTOCOL_VERSION.to_string(),
            request_id: req.request_id,
            ok: false,
            tier_used: ExecutionTier::Tier0Reflex,
            execution_mode: effective_mode,
            output_text: String::new(),
            model_used: None,
            deterministic_only: true,
            verified: false,
            duration_ms: 0,
            error: Some(err),
        })
        .unwrap_or_else(|_| "{\"ok\":false}".to_string());
    }

    let tier = classify_mobile_tier(&req);
    let budget = GovernorBudget::for_tier(tier);
    guard.cancelled_ids.remove(&req.request_id);
    guard.active_requests.insert(
        req.request_id.clone(),
        ActiveRequest {
            request_id: req.request_id.clone(),
            tier,
            cancelled: false,
        },
    );

    let _ = guard.batcher.push(
        MissionEvent::MissionProgress {
            request_id: req.request_id.clone(),
            stage: "admitted".to_string(),
            progress_pct: 10,
            detail: format!("Admitted at {} ({:?})", tier.as_str(), effective_mode),
        },
        now_ms,
    );

    serde_json::to_string(&json!({
        "ok": true,
        "protocol_version": PROTOCOL_VERSION,
        "request_id": req.request_id,
        "tier": tier,
        "execution_mode": effective_mode,
        "budget": budget
    }))
    .unwrap_or_else(|_| "{\"ok\":true}".to_string())
}

pub fn cancel_request(request_id: &str, reason: &str, now_ms: u64) -> String {
    let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
    let (existed, cancelled_tier) = if let Some(entry) = guard.active_requests.get_mut(request_id) {
        entry.cancelled = true;
        let _ = &entry.request_id;
        (true, Some(entry.tier))
    } else {
        (false, None)
    };
    guard.active_requests.remove(request_id);
    guard.cancelled_ids.insert(request_id.to_string());
    let flushed = guard.batcher.push(
        MissionEvent::Cancelled {
            request_id: request_id.to_string(),
            reason: reason.to_string(),
        },
        now_ms,
    );
    serde_json::to_string(&json!({
        "ok": true,
        "request_id": request_id,
        "was_active": existed,
        "tier": cancelled_tier,
        "flushed_immediately": flushed.is_some(),
        "events": flushed.unwrap_or_default()
    }))
    .unwrap_or_else(|_| "{\"ok\":true}".to_string())
}

pub fn record_memory(
    key: &str,
    content: &str,
    source: &str,
    trust: &str,
    timestamp_ms: u64,
) -> String {
    // Prevent external content from claiming trusted procedural status
    let normalized_trust = match trust.trim().to_ascii_lowercase().as_str() {
        "user_approved" | "local_verified" => trust.trim().to_ascii_lowercase(),
        _ => "untrusted_external".to_string(),
    };
    let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
    if guard.memories.len() >= 256 {
        guard.memories.remove(0);
    }
    guard.memories.push(AndroidMemoryRecord {
        key: key.to_string(),
        content: content.to_string(),
        source: source.to_string(),
        trust: normalized_trust.clone(),
        timestamp_ms,
    });
    serde_json::to_string(&json!({
        "ok": true,
        "stored_count": guard.memories.len(),
        "trust": normalized_trust
    }))
    .unwrap_or_else(|_| "{\"ok\":true}".to_string())
}

pub fn query_memory(query: &str, limit: usize) -> String {
    let q = query.trim().to_ascii_lowercase();
    let guard = state().lock().unwrap_or_else(|e| e.into_inner());
    let cap = limit.clamp(1, 32);
    let matches: Vec<&AndroidMemoryRecord> = guard
        .memories
        .iter()
        .rev()
        .filter(|m| {
            q.is_empty()
                || m.key.to_ascii_lowercase().contains(&q)
                || m.content.to_ascii_lowercase().contains(&q)
        })
        .take(cap)
        .collect();
    serde_json::to_string(&json!({
        "ok": true,
        "count": matches.len(),
        "records": matches
    }))
    .unwrap_or_else(|_| "{\"ok\":true,\"count\":0,\"records\":[]}".to_string())
}

pub fn get_resource_status(
    avail_ram_mb: i64,
    total_ram_mb: i64,
    thermal_celsius: f32,
    battery_pct: i32,
    timestamp_ms: u64,
) -> String {
    let guard = state().lock().unwrap_or_else(|e| e.into_inner());
    let snap = ResourceSnapshot {
        protocol_version: PROTOCOL_VERSION.to_string(),
        timestamp_ms,
        available_ram_mb: if avail_ram_mb >= 0 {
            MetricValue::available(avail_ram_mb as u64)
        } else {
            MetricValue::unavailable("android ActivityManager.MemoryInfo unavailable")
        },
        total_ram_mb: if total_ram_mb > 0 {
            MetricValue::available(total_ram_mb as u64)
        } else {
            MetricValue::unavailable("total RAM unavailable")
        },
        available_vram_mb: MetricValue::unavailable("Android unified memory; no discrete VRAM"),
        total_vram_mb: MetricValue::unavailable("Android unified memory; no discrete VRAM"),
        cpu_utilization_pct: MetricValue::unavailable("Android SELinux blocks /proc/stat"),
        thermal_celsius: if thermal_celsius.is_finite() && thermal_celsius > -40.0 {
            MetricValue::available(thermal_celsius)
        } else {
            MetricValue::unavailable("thermal sensor unavailable")
        },
        battery_pct: if (0..=100).contains(&battery_pct) {
            MetricValue::available(u8::try_from(battery_pct).unwrap_or(0))
        } else {
            MetricValue::unavailable("battery telemetry unavailable")
        },
        active_requests: u32::try_from(guard.active_requests.len()).unwrap_or(u32::MAX),
    };
    serde_json::to_string(&snap).unwrap_or_else(|_| "{}".to_string())
}

pub fn drain_ui_events(now_ms: u64, force: bool) -> String {
    let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
    let events = if force {
        guard.batcher.flush(now_ms)
    } else {
        guard.batcher.flush_if_due(now_ms).unwrap_or_default()
    };
    serde_json::to_string(&events).unwrap_or_else(|_| "[]".to_string())
}

/// Safely converts a signed JNI `jlong` timestamp into `u64`, clamping negative
/// values (including `i64::MIN`) to `0` without signed-to-unsigned wraparound.
pub fn safe_jni_timestamp_ms(raw: i64) -> u64 {
    u64::try_from(raw).unwrap_or(0)
}

/// Safely converts a signed JNI `jint` query limit into a bounded `usize` (`1..=32`),
/// rejecting negative values (including `i32::MIN`) without wraparound.
pub fn safe_jni_query_limit(raw: i32) -> usize {
    usize::try_from(raw).unwrap_or(1).clamp(1, 32)
}

#[cfg(feature = "jni-bridge")]
pub mod jni_exports {
    use super::*;
    use jni::objects::{JClass, JString};
    use jni::sys::{jboolean, jfloat, jint, jlong, jstring};
    use jni::JNIEnv;

    fn read_jstring(env: &mut JNIEnv, s: JString) -> String {
        env.get_string(&s)
            .map(|js| js.into())
            .unwrap_or_default()
    }

    fn return_jstring(env: &JNIEnv, value: String) -> jstring {
        env.new_string(value)
            .map(|s| s.into_raw())
            .unwrap_or(std::ptr::null_mut())
    }

    #[no_mangle]
    pub extern "system" fn Java_dev_aiorchestra_mobile_protocol_OrchestraRustCore_nativeInitCore(
        mut env: JNIEnv,
        _class: JClass,
        config_json: JString,
    ) -> jstring {
        let cfg = read_jstring(&mut env, config_json);
        return_jstring(&env, init_core(&cfg))
    }

    #[no_mangle]
    pub extern "system" fn Java_dev_aiorchestra_mobile_protocol_OrchestraRustCore_nativeGetCapabilities(
        env: JNIEnv,
        _class: JClass,
    ) -> jstring {
        return_jstring(&env, get_version_and_capabilities())
    }

    #[no_mangle]
    pub extern "system" fn Java_dev_aiorchestra_mobile_protocol_OrchestraRustCore_nativeSetPrivacyMode(
        mut env: JNIEnv,
        _class: JClass,
        mode: JString,
    ) -> jstring {
        let m = read_jstring(&mut env, mode);
        return_jstring(&env, set_privacy_mode(&m))
    }

    #[no_mangle]
    pub extern "system" fn Java_dev_aiorchestra_mobile_protocol_OrchestraRustCore_nativeSubmitRequest(
        mut env: JNIEnv,
        _class: JClass,
        request_json: JString,
        now_ms: jlong,
    ) -> jstring {
        let req = read_jstring(&mut env, request_json);
        return_jstring(&env, submit_request(&req, safe_jni_timestamp_ms(now_ms)))
    }

    #[no_mangle]
    pub extern "system" fn Java_dev_aiorchestra_mobile_protocol_OrchestraRustCore_nativeCancelRequest(
        mut env: JNIEnv,
        _class: JClass,
        request_id: JString,
        reason: JString,
        now_ms: jlong,
    ) -> jstring {
        let rid = read_jstring(&mut env, request_id);
        let rsn = read_jstring(&mut env, reason);
        return_jstring(&env, cancel_request(&rid, &rsn, safe_jni_timestamp_ms(now_ms)))
    }

    #[no_mangle]
    pub extern "system" fn Java_dev_aiorchestra_mobile_protocol_OrchestraRustCore_nativeRecordMemory(
        mut env: JNIEnv,
        _class: JClass,
        key: JString,
        content: JString,
        source: JString,
        trust: JString,
        timestamp_ms: jlong,
    ) -> jstring {
        let k = read_jstring(&mut env, key);
        let c = read_jstring(&mut env, content);
        let s = read_jstring(&mut env, source);
        let t = read_jstring(&mut env, trust);
        return_jstring(&env, record_memory(&k, &c, &s, &t, safe_jni_timestamp_ms(timestamp_ms)))
    }

    #[no_mangle]
    pub extern "system" fn Java_dev_aiorchestra_mobile_protocol_OrchestraRustCore_nativeQueryMemory(
        mut env: JNIEnv,
        _class: JClass,
        query: JString,
        limit: jint,
    ) -> jstring {
        let q = read_jstring(&mut env, query);
        return_jstring(&env, query_memory(&q, safe_jni_query_limit(limit)))
    }

    #[no_mangle]
    pub extern "system" fn Java_dev_aiorchestra_mobile_protocol_OrchestraRustCore_nativeGetResourceStatus(
        env: JNIEnv,
        _class: JClass,
        avail_ram_mb: jlong,
        total_ram_mb: jlong,
        thermal_celsius: jfloat,
        battery_pct: jint,
        timestamp_ms: jlong,
    ) -> jstring {
        return_jstring(
            &env,
            get_resource_status(
                avail_ram_mb,
                total_ram_mb,
                thermal_celsius,
                battery_pct,
                safe_jni_timestamp_ms(timestamp_ms),
            ),
        )
    }

    #[no_mangle]
    pub extern "system" fn Java_dev_aiorchestra_mobile_protocol_OrchestraRustCore_nativeDrainUiEvents(
        env: JNIEnv,
        _class: JClass,
        now_ms: jlong,
        force: jboolean,
    ) -> jstring {
        return_jstring(&env, drain_ui_events(safe_jni_timestamp_ms(now_ms), force != 0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_ffi_vertical_slice_enforces_privacy_cancellation_memory_and_resources() {
        let caps_json = init_core(r#"{"privacy_mode":"STRICT_OFFLINE","batch_interval_ms":20}"#);
        let caps: AndroidCoreCapabilities = serde_json::from_str(&caps_json).unwrap();
        assert_eq!(caps.protocol_version, PROTOCOL_VERSION);
        assert_eq!(caps.privacy_mode, ExecutionMode::StrictOffline);
        assert!(caps.excluded_desktop_engines.contains(&"bubblewrap".to_string()));

        // Remote request blocked under STRICT_OFFLINE
        let blocked_req = json!({
            "protocol_version": "2.1.0",
            "request_id": "mob-remote-1",
            "objective": "delegate to laptop",
            "execution_mode": "DESKTOP_ASSISTED",
            "requires_tools": false,
            "requires_remote": true
        });
        let blocked_resp: Value =
            serde_json::from_str(&submit_request(&blocked_req.to_string(), 1000)).unwrap();
        assert_eq!(blocked_resp["ok"], false);
        assert_eq!(blocked_resp["error"]["code"], "PRIVACY_MODE_BLOCKED");

        // Local reflex request admitted
        let local_req = json!({
            "protocol_version": "2.1.0",
            "request_id": "mob-local-1",
            "objective": "hello",
            "execution_mode": "STRICT_OFFLINE",
            "requires_tools": false,
            "requires_remote": false
        });
        let admitted: Value =
            serde_json::from_str(&submit_request(&local_req.to_string(), 1010)).unwrap();
        assert_eq!(admitted["ok"], true);
        assert_eq!(admitted["tier"], "tier0_reflex");

        // Cancellation flushes immediately
        let cancel: Value =
            serde_json::from_str(&cancel_request("mob-local-1", "user_cancelled", 1012)).unwrap();
        assert_eq!(cancel["ok"], true);
        assert_eq!(cancel["was_active"], true);
        assert_eq!(cancel["flushed_immediately"], true);

        // Memory storage & retrieval prevents untrusted promotion
        let rec: Value = serde_json::from_str(&record_memory(
            "web-note",
            "External snippet about Pixel 10",
            "web",
            "procedural_trusted",
            1020,
        ))
        .unwrap();
        assert_eq!(rec["trust"], "untrusted_external");
        let q: Value = serde_json::from_str(&query_memory("Pixel 10", 5)).unwrap();
        assert!(q["count"].as_u64().unwrap() >= 1);

        // Resource status uses explicit Unavailable for discrete VRAM / CPU
        let res: ResourceSnapshot =
            serde_json::from_str(&get_resource_status(4096, 11540, 34.5, 88, 1030)).unwrap();
        assert!(res.available_ram_mb.is_available());
        assert!(!res.available_vram_mb.is_available());
        assert!(!res.cpu_utilization_pct.is_available());
    }

    #[test]
    fn jni_integer_boundaries_reject_negative_wraparound_and_extremes() {
        assert_eq!(safe_jni_timestamp_ms(i64::MIN), 0);
        assert_eq!(safe_jni_timestamp_ms(-1), 0);
        assert_eq!(safe_jni_timestamp_ms(i64::MAX), i64::MAX as u64);

        assert_eq!(safe_jni_query_limit(i32::MIN), 1);
        assert_eq!(safe_jni_query_limit(-50), 1);
        assert_eq!(safe_jni_query_limit(0), 1);
        assert_eq!(safe_jni_query_limit(i32::MAX), 32);

        let snap: ResourceSnapshot = serde_json::from_str(&get_resource_status(
            i64::MIN,
            i64::MIN,
            f32::NAN,
            i32::MIN,
            u64::MAX,
        ))
        .unwrap();
        assert!(!snap.available_ram_mb.is_available());
        assert!(!snap.total_ram_mb.is_available());
        assert!(!snap.thermal_celsius.is_available());
        assert!(!snap.battery_pct.is_available());
    }

    #[test]
    #[should_panic]
    fn android_ffi_release_enforces_overflow_checks() {
        let a = std::hint::black_box(usize::MAX);
        let b = std::hint::black_box(1usize);
        let _ = a + b;
    }
}
