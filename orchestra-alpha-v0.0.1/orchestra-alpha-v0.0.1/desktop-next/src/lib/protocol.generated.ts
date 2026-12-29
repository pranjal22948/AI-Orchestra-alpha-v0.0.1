// SPDX-License-Identifier: Apache-2.0
// Single-source protocol schema mirror generated from `crates/orchestra-protocol/src/lib.rs` (v2.1.0).
// Keep in exact parity with Rust `orchestra_protocol` and Kotlin `OrchestraProtocol.kt`.

export const PROTOCOL_VERSION = '2.1.0' as const;
export const SUPPORTED_MIN_PROTOCOL_VERSION = '2.0.0' as const;
export const MIN_BATCH_INTERVAL_MS = 16 as const;
export const DEFAULT_BATCH_INTERVAL_MS = 20 as const;
export const MAX_BATCH_INTERVAL_MS = 33 as const;

export type MetricValue<T> =
  | { status: 'available'; value: T }
  | { status: 'unavailable'; reason: string };

export type ExecutionMode =
  | 'STRICT_OFFLINE'
  | 'PHONE_ONLY'
  | 'DESKTOP_ASSISTED'
  | 'HYBRID';

export type ExecutionTier =
  | 'tier0_reflex'
  | 'tier1_reasoning'
  | 'tier2_deep_mission'
  | 'tier3_omega_research';

export interface GovernorBudget {
  max_wall_clock_ms: number;
  max_cumulative_tokens: number;
  max_reasoning_iterations: number;
  max_harness_probes: number;
  max_model_recurrence_depth: number;
  max_concurrent_agents: number;
  min_available_ram_mb: number;
  thermal_cutoff_celsius: number | null;
}

export interface StructuredError {
  code: string;
  message: string;
  retryable: boolean;
  request_id: string | null;
  detail: string | null;
}

export interface DeviceIdentity {
  device_id: string;
  display_name: string;
  platform: string;
  public_key_hex: string;
  capabilities: string[];
  revoked: boolean;
}

export interface MissionRequest {
  protocol_version: string;
  request_id: string;
  objective: string;
  execution_mode: ExecutionMode;
  requested_tier: ExecutionTier | null;
  preferred_model: string | null;
  requires_tools: boolean;
  requires_remote: boolean;
  workspace_root: string | null;
}

export type AgentLifecycleState =
  | 'idle'
  | 'planning'
  | 'executing'
  | 'awaiting_approval'
  | 'verifying'
  | 'completed'
  | 'cancelled'
  | 'failed';

export interface AgentStatus {
  agent_id: string;
  role: string;
  state: AgentLifecycleState;
  active_request_id: string | null;
  tier: ExecutionTier;
}

export interface ToolRequest {
  call_id: string;
  request_id: string;
  server_id: string;
  tool_name: string;
  arguments: unknown;
  requires_approval: boolean;
}

export interface ToolResult {
  call_id: string;
  request_id: string;
  server_id: string;
  tool_name: string;
  ok: boolean;
  output: unknown;
  error: StructuredError | null;
  duration_ms: number;
}

export interface ApprovalRequest {
  approval_id: string;
  request_id: string;
  action: string;
  target_resource: string;
  reason: string;
  risk_level: string;
  expires_at_ms: number;
}

export interface CancellationRequest {
  protocol_version: string;
  request_id: string;
  reason: string;
  emergency_stop: boolean;
}

export interface ResourceSnapshot {
  protocol_version: string;
  timestamp_ms: number;
  available_ram_mb: MetricValue<number>;
  total_ram_mb: MetricValue<number>;
  available_vram_mb: MetricValue<number>;
  total_vram_mb: MetricValue<number>;
  cpu_utilization_pct: MetricValue<number>;
  thermal_celsius: MetricValue<number>;
  battery_pct: MetricValue<number>;
  active_requests: number;
}

export interface ObservatorySnapshot {
  protocol_version: string;
  timestamp_ms: number;
  execution_mode: ExecutionMode;
  active_tier: ExecutionTier;
  resources: ResourceSnapshot;
  agents: AgentStatus[];
  connected_peers: DeviceIdentity[];
  pending_approvals: number;
}

export interface MissionResult {
  protocol_version: string;
  request_id: string;
  ok: boolean;
  tier_used: ExecutionTier;
  execution_mode: ExecutionMode;
  output_text: string;
  model_used: string | null;
  deterministic_only: boolean;
  verified: boolean;
  duration_ms: number;
  error: StructuredError | null;
}

export type MissionEvent =
  | { kind: 'text_delta'; request_id: string; sequence: number; text: string }
  | { kind: 'mission_progress'; request_id: string; stage: string; progress_pct: number; detail: string }
  | { kind: 'agent_status_update'; request_id: string; status: AgentStatus }
  | { kind: 'tool_status'; request_id: string; call_id: string; tool_name: string; state: string }
  | { kind: 'telemetry'; snapshot: ResourceSnapshot }
  | { kind: 'approval_required'; approval: ApprovalRequest }
  | { kind: 'completed'; result: MissionResult }
  | { kind: 'error'; error: StructuredError }
  | { kind: 'cancelled'; request_id: string; reason: string };

export function formatMetric<T>(metric: MetricValue<T>, unit = ''): string {
  if (metric.status === 'unavailable') {
    return `Unavailable (${metric.reason})`;
  }
  return unit ? `${metric.value} ${unit}` : `${metric.value}`;
}
