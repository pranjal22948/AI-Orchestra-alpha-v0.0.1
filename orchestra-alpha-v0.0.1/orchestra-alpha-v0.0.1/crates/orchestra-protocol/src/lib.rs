// SPDX-License-Identifier: Apache-2.0
//! Single-source versioned protocol schemas and bounded UI event delivery shared
//! between Orchestra Desktop (Rust Core / Tauri / TypeScript) and Orchestra Mobile
//! (Android ARM64 Rust FFI / Kotlin).
//!
//! Guarantees:
//! - Protocol versioning with explicit backward-compatible migration (`2.0.0` -> `2.1.0`).
//! - Explicit `MetricValue::Unavailable { reason }` for unsupported hardware telemetry
//!   (never represents unavailable metrics as zero).
//! - Bounded UI event batching (`16..=33 ms`) that coalesces text deltas without ever
//!   silently dropping generated response text, and immediately flushes critical
//!   approval, cancellation, error, and completion events.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::VecDeque;

pub const PROTOCOL_VERSION: &str = "2.1.0";
pub const SUPPORTED_MIN_PROTOCOL_VERSION: &str = "2.0.0";
pub const MIN_BATCH_INTERVAL_MS: u64 = 16;
pub const DEFAULT_BATCH_INTERVAL_MS: u64 = 20;
pub const MAX_BATCH_INTERVAL_MS: u64 = 33;

/// Explicit representation for hardware or runtime telemetry.
/// Unsupported metrics MUST use `Unavailable`, never `0`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum MetricValue<T> {
    Available { value: T },
    Unavailable { reason: String },
}

impl<T> MetricValue<T> {
    pub fn available(value: T) -> Self {
        Self::Available { value }
    }

    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self::Unavailable {
            reason: reason.into(),
        }
    }

    pub fn is_available(&self) -> bool {
        matches!(self, Self::Available { .. })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExecutionMode {
    StrictOffline,
    PhoneOnly,
    DesktopAssisted,
    Hybrid,
}

impl ExecutionMode {
    pub fn allows_network(self) -> bool {
        matches!(self, Self::DesktopAssisted | Self::Hybrid)
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_uppercase().as_str() {
            "STRICT_OFFLINE" => Some(Self::StrictOffline),
            "PHONE_ONLY" => Some(Self::PhoneOnly),
            "DESKTOP_ASSISTED" => Some(Self::DesktopAssisted),
            "HYBRID" => Some(Self::Hybrid),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionTier {
    Tier0Reflex,
    Tier1Reasoning,
    Tier2DeepMission,
    Tier3OmegaResearch,
}

impl ExecutionTier {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tier0Reflex => "tier0_reflex",
            Self::Tier1Reasoning => "tier1_reasoning",
            Self::Tier2DeepMission => "tier2_deep_mission",
            Self::Tier3OmegaResearch => "tier3_omega_research",
        }
    }
}

/// Cumulative, non-overridable resource budget enforced outside agent execution.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GovernorBudget {
    pub max_wall_clock_ms: u64,
    pub max_cumulative_tokens: u64,
    pub max_reasoning_iterations: u32,
    pub max_harness_probes: u32,
    pub max_model_recurrence_depth: u32,
    pub max_concurrent_agents: u32,
    pub min_available_ram_mb: u64,
    pub thermal_cutoff_celsius: Option<u32>,
}

impl GovernorBudget {
    pub fn for_tier(tier: ExecutionTier) -> Self {
        match tier {
            ExecutionTier::Tier0Reflex => Self {
                max_wall_clock_ms: 8_000,
                max_cumulative_tokens: 1_024,
                max_reasoning_iterations: 1,
                max_harness_probes: 0,
                max_model_recurrence_depth: 1,
                max_concurrent_agents: 1,
                min_available_ram_mb: 512,
                thermal_cutoff_celsius: Some(85),
            },
            ExecutionTier::Tier1Reasoning => Self {
                max_wall_clock_ms: 60_000,
                max_cumulative_tokens: 8_192,
                max_reasoning_iterations: 3,
                max_harness_probes: 0,
                max_model_recurrence_depth: 2,
                max_concurrent_agents: 1,
                min_available_ram_mb: 1_024,
                thermal_cutoff_celsius: Some(85),
            },
            ExecutionTier::Tier2DeepMission => Self {
                max_wall_clock_ms: 300_000,
                max_cumulative_tokens: 32_768,
                max_reasoning_iterations: 6,
                max_harness_probes: 4,
                max_model_recurrence_depth: 4,
                max_concurrent_agents: 3,
                min_available_ram_mb: 2_048,
                thermal_cutoff_celsius: Some(82),
            },
            ExecutionTier::Tier3OmegaResearch => Self {
                max_wall_clock_ms: 900_000,
                max_cumulative_tokens: 96_000,
                max_reasoning_iterations: 12,
                max_harness_probes: 8,
                max_model_recurrence_depth: 8,
                max_concurrent_agents: 4,
                min_available_ram_mb: 4_096,
                thermal_cutoff_celsius: Some(80),
            },
        }
    }

    /// Clamps a requested budget so callers/agents can tighten limits, never exceed them.
    pub fn clamp_non_overridable(&self, requested: &GovernorBudget) -> GovernorBudget {
        GovernorBudget {
            max_wall_clock_ms: requested.max_wall_clock_ms.min(self.max_wall_clock_ms),
            max_cumulative_tokens: requested
                .max_cumulative_tokens
                .min(self.max_cumulative_tokens),
            max_reasoning_iterations: requested
                .max_reasoning_iterations
                .min(self.max_reasoning_iterations),
            max_harness_probes: requested.max_harness_probes.min(self.max_harness_probes),
            max_model_recurrence_depth: requested
                .max_model_recurrence_depth
                .min(self.max_model_recurrence_depth),
            max_concurrent_agents: requested
                .max_concurrent_agents
                .min(self.max_concurrent_agents),
            min_available_ram_mb: requested
                .min_available_ram_mb
                .max(self.min_available_ram_mb),
            thermal_cutoff_celsius: match (
                self.thermal_cutoff_celsius,
                requested.thermal_cutoff_celsius,
            ) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => None,
            },
        }
    }

    /// Checked cumulative token and wall-clock budget admission.
    /// Fails closed with a structured error on integer overflow or budget exhaustion.
    pub fn checked_admit_usage(
        &self,
        used_tokens: u64,
        additional_tokens: u64,
        used_wall_ms: u64,
        additional_wall_ms: u64,
    ) -> Result<(u64, u64), StructuredError> {
        let next_tokens = used_tokens
            .checked_add(additional_tokens)
            .ok_or_else(|| {
                StructuredError::new(
                    "BUDGET_TOKEN_OVERFLOW",
                    "Cumulative token budget addition overflowed u64",
                    false,
                    None,
                )
            })?;
        if next_tokens > self.max_cumulative_tokens {
            return Err(StructuredError::new(
                "BUDGET_TOKENS_EXCEEDED",
                format!(
                    "Cumulative tokens {} exceed budget {}",
                    next_tokens, self.max_cumulative_tokens
                ),
                false,
                None,
            ));
        }
        let next_wall = used_wall_ms
            .checked_add(additional_wall_ms)
            .ok_or_else(|| {
                StructuredError::new(
                    "BUDGET_WALL_OVERFLOW",
                    "Cumulative wall-clock budget addition overflowed u64",
                    false,
                    None,
                )
            })?;
        if next_wall > self.max_wall_clock_ms {
            return Err(StructuredError::new(
                "BUDGET_WALL_EXCEEDED",
                format!(
                    "Cumulative wall time {} ms exceeds budget {} ms",
                    next_wall, self.max_wall_clock_ms
                ),
                false,
                None,
            ));
        }
        Ok((next_tokens, next_wall))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StructuredError {
    pub code: String,
    pub message: String,
    pub retryable: bool,
    pub request_id: Option<String>,
    pub detail: Option<String>,
}

impl StructuredError {
    pub fn new(
        code: impl Into<String>,
        message: impl Into<String>,
        retryable: bool,
        request_id: Option<String>,
    ) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            retryable,
            request_id,
            detail: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceIdentity {
    pub device_id: String,
    pub display_name: String,
    pub platform: String,
    pub public_key_hex: String,
    pub capabilities: Vec<String>,
    pub revoked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissionRequest {
    pub protocol_version: String,
    pub request_id: String,
    pub objective: String,
    pub execution_mode: ExecutionMode,
    pub requested_tier: Option<ExecutionTier>,
    pub preferred_model: Option<String>,
    pub requires_tools: bool,
    pub requires_remote: bool,
    pub workspace_root: Option<String>,
}

impl MissionRequest {
    pub fn new(
        request_id: impl Into<String>,
        objective: impl Into<String>,
        execution_mode: ExecutionMode,
    ) -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION.to_string(),
            request_id: request_id.into(),
            objective: objective.into(),
            execution_mode,
            requested_tier: None,
            preferred_model: None,
            requires_tools: false,
            requires_remote: false,
            workspace_root: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentLifecycleState {
    Idle,
    Planning,
    Executing,
    AwaitingApproval,
    Verifying,
    Completed,
    Cancelled,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentStatus {
    pub agent_id: String,
    pub role: String,
    pub state: AgentLifecycleState,
    pub active_request_id: Option<String>,
    pub tier: ExecutionTier,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolRequest {
    pub call_id: String,
    pub request_id: String,
    pub server_id: String,
    pub tool_name: String,
    pub arguments: Value,
    pub requires_approval: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolResult {
    pub call_id: String,
    pub request_id: String,
    pub server_id: String,
    pub tool_name: String,
    pub ok: bool,
    pub output: Value,
    pub error: Option<StructuredError>,
    pub duration_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalRequest {
    pub approval_id: String,
    pub request_id: String,
    pub action: String,
    pub target_resource: String,
    pub reason: String,
    pub risk_level: String,
    pub expires_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CancellationRequest {
    pub protocol_version: String,
    pub request_id: String,
    pub reason: String,
    pub emergency_stop: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResourceSnapshot {
    pub protocol_version: String,
    pub timestamp_ms: u64,
    pub available_ram_mb: MetricValue<u64>,
    pub total_ram_mb: MetricValue<u64>,
    pub available_vram_mb: MetricValue<u64>,
    pub total_vram_mb: MetricValue<u64>,
    pub cpu_utilization_pct: MetricValue<f32>,
    pub thermal_celsius: MetricValue<f32>,
    pub battery_pct: MetricValue<u8>,
    pub active_requests: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObservatorySnapshot {
    pub protocol_version: String,
    pub timestamp_ms: u64,
    pub execution_mode: ExecutionMode,
    pub active_tier: ExecutionTier,
    pub resources: ResourceSnapshot,
    pub agents: Vec<AgentStatus>,
    pub connected_peers: Vec<DeviceIdentity>,
    pub pending_approvals: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MissionEvent {
    TextDelta {
        request_id: String,
        sequence: u64,
        text: String,
    },
    MissionProgress {
        request_id: String,
        stage: String,
        progress_pct: u8,
        detail: String,
    },
    AgentStatusUpdate {
        request_id: String,
        status: AgentStatus,
    },
    ToolStatus {
        request_id: String,
        call_id: String,
        tool_name: String,
        state: String,
    },
    Telemetry {
        snapshot: ResourceSnapshot,
    },
    ApprovalRequired {
        approval: ApprovalRequest,
    },
    Completed {
        result: MissionResult,
    },
    Error {
        error: StructuredError,
    },
    Cancelled {
        request_id: String,
        reason: String,
    },
}

impl MissionEvent {
    pub fn is_critical(&self) -> bool {
        matches!(
            self,
            Self::ApprovalRequired { .. }
                | Self::Completed { .. }
                | Self::Error { .. }
                | Self::Cancelled { .. }
        )
    }

    pub fn request_id(&self) -> Option<&str> {
        match self {
            Self::TextDelta { request_id, .. }
            | Self::MissionProgress { request_id, .. }
            | Self::AgentStatusUpdate { request_id, .. }
            | Self::ToolStatus { request_id, .. }
            | Self::Cancelled { request_id, .. } => Some(request_id.as_str()),
            Self::ApprovalRequired { approval } => Some(approval.request_id.as_str()),
            Self::Completed { result } => Some(result.request_id.as_str()),
            Self::Error { error } => error.request_id.as_deref(),
            Self::Telemetry { .. } => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MissionResult {
    pub protocol_version: String,
    pub request_id: String,
    pub ok: bool,
    pub tier_used: ExecutionTier,
    pub execution_mode: ExecutionMode,
    pub output_text: String,
    pub model_used: Option<String>,
    pub deterministic_only: bool,
    pub verified: bool,
    pub duration_ms: u64,
    pub error: Option<StructuredError>,
}

/// All 15 Collective Intelligence Protocol event types shared across desktop and mobile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum CollectiveEventKind {
    TaskAssigned,
    TaskStarted,
    TaskBlocked,
    TaskCompleted,
    TaskCancelled,
    DiscoveryReported,
    FailureReported,
    DecisionRecorded,
    InterfaceContractPublished,
    DependencyChanged,
    ConflictDetected,
    VerificationRequested,
    DiscoveryVerified,
    DiscoveryRejected,
    LearningPromoted,
}

impl CollectiveEventKind {
    pub fn is_critical(self) -> bool {
        matches!(
            self,
            Self::TaskBlocked
                | Self::TaskCompleted
                | Self::TaskCancelled
                | Self::ConflictDetected
                | Self::VerificationRequested
                | Self::DiscoveryRejected
                | Self::LearningPromoted
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollectiveEvent {
    pub protocol_version: String,
    pub event_id: String,
    pub mission_id: String,
    pub task_id: Option<String>,
    pub agent_id: String,
    pub kind: CollectiveEventKind,
    pub timestamp_ms: u64,
    pub sequence: u64,
    pub provenance: String,
    pub evidence: String,
    pub trust: String,
    pub affected_tasks: Vec<String>,
    pub summary: String,
}

/// Compact structured handoff sharing concise findings instead of raw private reasoning.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StructuredHandoff {
    pub mission_id: String,
    pub task_id: String,
    pub agent_id: String,
    pub objective: String,
    pub status: String,
    pub decisions: Vec<String>,
    pub findings: Vec<String>,
    pub failed_approaches: Vec<String>,
    pub changed_files: Vec<String>,
    pub contracts: Vec<String>,
    pub test_evidence: String,
    pub blockers: Vec<String>,
    pub next_actions: Vec<String>,
}

/// Versioned cross-layer interface contract tracked by the Collective Protocol.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterfaceContract {
    pub contract_id: String,
    pub layer: String,
    pub version: String,
    pub owner_task: String,
    pub consumers: Vec<String>,
    pub schema_hash: String,
    pub breaking: bool,
    pub verified: bool,
}

/// Backward-compatible protocol migration for `2.0.0` -> `2.1.0` JSON envelopes.
pub fn migrate_protocol_json(mut value: Value) -> Result<Value, StructuredError> {
    let Some(obj) = value.as_object_mut() else {
        return Err(StructuredError::new(
            "PROTOCOL_INVALID_ENVELOPE",
            "Protocol envelope must be a JSON object",
            false,
            None,
        ));
    };
    let ver = obj
        .get("protocol_version")
        .and_then(|v| v.as_str())
        .unwrap_or("2.0.0")
        .to_string();
    match ver.as_str() {
        "2.1.0" => Ok(value),
        "2.0.0" => {
            obj.insert("protocol_version".to_string(), json!(PROTOCOL_VERSION));
            if !obj.contains_key("execution_mode") {
                obj.insert("execution_mode".to_string(), json!("STRICT_OFFLINE"));
            }
            if !obj.contains_key("requires_tools") {
                obj.insert("requires_tools".to_string(), json!(false));
            }
            if !obj.contains_key("requires_remote") {
                obj.insert("requires_remote".to_string(), json!(false));
            }
            Ok(value)
        }
        other => Err(StructuredError::new(
            "PROTOCOL_UNSUPPORTED_VERSION",
            format!(
                "Unsupported protocol version '{}'; supported range {}..={}",
                other, SUPPORTED_MIN_PROTOCOL_VERSION, PROTOCOL_VERSION
            ),
            false,
            obj.get("request_id")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
        )),
    }
}

/// Bounded UI event batcher (`16..=33 ms`) between Rust, Kotlin, and TypeScript.
///
/// Guarantees:
/// - Coalesces adjacent `TextDelta` events for the same `request_id` in strict order.
/// - Never silently drops generated text when `max_batch_events` or `max_text_bytes` is hit;
///   instead triggers an early flush.
/// - Immediately flushes critical events (`ApprovalRequired`, `Cancelled`, `Error`, `Completed`).
#[derive(Debug)]
pub struct UiEventBatcher {
    interval_ms: u64,
    max_batch_events: usize,
    max_text_bytes: usize,
    last_flush_ms: u64,
    queue: VecDeque<MissionEvent>,
    pending_text_bytes: usize,
}

impl UiEventBatcher {
    pub fn new(interval_ms: u64, max_batch_events: usize, max_text_bytes: usize) -> Self {
        let clamped_interval = interval_ms.clamp(MIN_BATCH_INTERVAL_MS, MAX_BATCH_INTERVAL_MS);
        Self {
            interval_ms: clamped_interval,
            max_batch_events: max_batch_events.max(4),
            max_text_bytes: max_text_bytes.max(1024),
            last_flush_ms: 0,
            queue: VecDeque::new(),
            pending_text_bytes: 0,
        }
    }

    pub fn interval_ms(&self) -> u64 {
        self.interval_ms
    }

    pub fn pending_len(&self) -> usize {
        self.queue.len()
    }

    /// Push an event. Returns `Some(batch)` immediately if a critical event arrives
    /// or if backpressure limits (`max_batch_events` / `max_text_bytes`) require an
    /// early flush so no text is ever dropped.
    pub fn push(&mut self, event: MissionEvent, now_ms: u64) -> Option<Vec<MissionEvent>> {
        if self.queue.is_empty() {
            self.last_flush_ms = now_ms;
        }
        let critical = event.is_critical();

        match event {
            MissionEvent::TextDelta {
                request_id,
                sequence,
                text,
            } => {
                let added_bytes = text.len();
                let coalesced = match self.queue.back_mut() {
                    Some(MissionEvent::TextDelta {
                        request_id: prev_req,
                        sequence: prev_seq,
                        text: prev_text,
                    }) if *prev_req == request_id
                        && self
                            .pending_text_bytes
                            .checked_add(added_bytes)
                            .is_some_and(|next| next <= self.max_text_bytes) =>
                    {
                        prev_text.push_str(&text);
                        *prev_seq = sequence;
                        self.pending_text_bytes =
                            self.pending_text_bytes.saturating_add(added_bytes);
                        true
                    }
                    _ => false,
                };
                if !coalesced {
                    self.pending_text_bytes = self.pending_text_bytes.saturating_add(added_bytes);
                    self.queue.push_back(MissionEvent::TextDelta {
                        request_id,
                        sequence,
                        text,
                    });
                }
            }
            other => {
                self.queue.push_back(other);
            }
        }

        let due_by_time = now_ms.saturating_sub(self.last_flush_ms) >= self.interval_ms;
        let due_by_capacity = self.queue.len() >= self.max_batch_events
            || self.pending_text_bytes >= self.max_text_bytes;

        if critical || due_by_time || due_by_capacity {
            Some(self.flush(now_ms))
        } else {
            None
        }
    }

    pub fn flush_if_due(&mut self, now_ms: u64) -> Option<Vec<MissionEvent>> {
        if self.queue.is_empty() {
            return None;
        }
        if now_ms.saturating_sub(self.last_flush_ms) >= self.interval_ms {
            Some(self.flush(now_ms))
        } else {
            None
        }
    }

    pub fn flush(&mut self, now_ms: u64) -> Vec<MissionEvent> {
        self.last_flush_ms = now_ms;
        self.pending_text_bytes = 0;
        self.queue.drain(..).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metric_value_never_encodes_unavailable_as_zero() {
        let snap = ResourceSnapshot {
            protocol_version: PROTOCOL_VERSION.to_string(),
            timestamp_ms: 1_700_000_000_000,
            available_ram_mb: MetricValue::available(8192),
            total_ram_mb: MetricValue::available(15360),
            available_vram_mb: MetricValue::unavailable("no discrete GPU"),
            total_vram_mb: MetricValue::unavailable("no discrete GPU"),
            cpu_utilization_pct: MetricValue::available(14.5),
            thermal_celsius: MetricValue::unavailable("sensor permission denied"),
            battery_pct: MetricValue::unavailable("desktop host without battery"),
            active_requests: 1,
        };
        let encoded = serde_json::to_string(&snap).unwrap();
        assert!(encoded.contains("\"status\":\"unavailable\""));
        assert!(encoded.contains("no discrete GPU"));
        let decoded: ResourceSnapshot = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, snap);
        assert!(!decoded.available_vram_mb.is_available());
    }

    #[test]
    fn batcher_coalesces_deltas_never_drops_text_and_flushes_critical_immediately() {
        let mut batcher = UiEventBatcher::new(20, 8, 1024);
        assert!(batcher
            .push(
                MissionEvent::TextDelta {
                    request_id: "req-1".into(),
                    sequence: 1,
                    text: "Hello ".into(),
                },
                1000
            )
            .is_none());
        assert!(batcher
            .push(
                MissionEvent::TextDelta {
                    request_id: "req-1".into(),
                    sequence: 2,
                    text: "Orchestra".into(),
                },
                1005
            )
            .is_none());
        // Coalesced into 1 queued event
        assert_eq!(batcher.pending_len(), 1);

        // Critical cancellation flushes immediately even before 20ms interval
        let flushed = batcher
            .push(
                MissionEvent::Cancelled {
                    request_id: "req-1".into(),
                    reason: "user_stop".into(),
                },
                1008,
            )
            .expect("critical event must flush immediately");
        assert_eq!(flushed.len(), 2);
        match &flushed[0] {
            MissionEvent::TextDelta { text, sequence, .. } => {
                assert_eq!(text, "Hello Orchestra");
                assert_eq!(*sequence, 2);
            }
            other => panic!("expected coalesced TextDelta, got {:?}", other),
        }
        assert!(matches!(flushed[1], MissionEvent::Cancelled { .. }));

        // Backpressure test: exceeding max_text_bytes flushes early without dropping text
        let big_chunk = "A".repeat(700);
        assert!(batcher
            .push(
                MissionEvent::TextDelta {
                    request_id: "req-2".into(),
                    sequence: 1,
                    text: big_chunk.clone(),
                },
                2000
            )
            .is_none());
        let bp_flush = batcher
            .push(
                MissionEvent::TextDelta {
                    request_id: "req-2".into(),
                    sequence: 2,
                    text: big_chunk.clone(),
                },
                2001,
            )
            .expect("backpressure must trigger early flush");
        let combined: String = bp_flush
            .into_iter()
            .filter_map(|e| match e {
                MissionEvent::TextDelta { text, .. } => Some(text),
                _ => None,
            })
            .collect();
        assert_eq!(combined.len(), 1400);
    }

    #[test]
    fn protocol_migration_upgrades_v2_0_0_and_rejects_unknown_version() {
        let legacy = json!({
            "protocol_version": "2.0.0",
            "request_id": "req-legacy",
            "objective": "check status"
        });
        let migrated = migrate_protocol_json(legacy).unwrap();
        let req: MissionRequest = serde_json::from_value(migrated).unwrap();
        assert_eq!(req.protocol_version, PROTOCOL_VERSION);
        assert_eq!(req.execution_mode, ExecutionMode::StrictOffline);

        let bad = json!({ "protocol_version": "9.9.9", "request_id": "req-bad" });
        let err = migrate_protocol_json(bad).unwrap_err();
        assert_eq!(err.code, "PROTOCOL_UNSUPPORTED_VERSION");
    }

    #[test]
    fn governor_budget_clamp_is_non_overridable() {
        let tier1 = GovernorBudget::for_tier(ExecutionTier::Tier1Reasoning);
        let hostile = GovernorBudget {
            max_wall_clock_ms: 99_999_999,
            max_cumulative_tokens: 99_999_999,
            max_reasoning_iterations: 500,
            max_harness_probes: 100,
            max_model_recurrence_depth: 64,
            max_concurrent_agents: 64,
            min_available_ram_mb: 0,
            thermal_cutoff_celsius: Some(120),
        };
        let clamped = tier1.clamp_non_overridable(&hostile);
        assert_eq!(clamped.max_wall_clock_ms, tier1.max_wall_clock_ms);
        assert_eq!(clamped.max_cumulative_tokens, tier1.max_cumulative_tokens);
        assert_eq!(clamped.max_reasoning_iterations, tier1.max_reasoning_iterations);
        assert_eq!(clamped.max_harness_probes, tier1.max_harness_probes);
        assert_eq!(clamped.min_available_ram_mb, tier1.min_available_ram_mb);
        assert_eq!(clamped.thermal_cutoff_celsius, tier1.thermal_cutoff_celsius);
    }

    #[test]
    fn governor_budget_checked_admit_rejects_overflow_and_exhaustion() {
        let b = GovernorBudget::for_tier(ExecutionTier::Tier0Reflex);
        assert_eq!(b.checked_admit_usage(500, 500, 1000, 2000).unwrap(), (1000, 3000));
        let tok_ov = b.checked_admit_usage(u64::MAX, 1, 0, 0).unwrap_err();
        assert_eq!(tok_ov.code, "BUDGET_TOKEN_OVERFLOW");
        let wall_ov = b.checked_admit_usage(0, 1, u64::MAX - 5, 10).unwrap_err();
        assert_eq!(wall_ov.code, "BUDGET_WALL_OVERFLOW");
        let tok_ex = b.checked_admit_usage(1000, 25, 0, 0).unwrap_err();
        assert_eq!(tok_ex.code, "BUDGET_TOKENS_EXCEEDED");
    }

    #[test]
    #[should_panic]
    fn release_and_dev_profiles_enforce_integer_overflow_checks() {
        let a = std::hint::black_box(u64::MAX);
        let b = std::hint::black_box(1u64);
        let _ = a + b;
    }
}
