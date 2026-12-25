// SPDX-License-Identifier: Apache-2.0
// Mission Engine 12-state lifecycle types, transition guards, and budget/checkpoint validation.
// Mirrors authoritative rules in rust-core/src/mission.rs.

export const MISSION_STATES = [
  'draft',
  'planning',
  'ready',
  'running',
  'waiting_approval',
  'waiting_dependency',
  'paused',
  'verifying',
  'completed',
  'failed',
  'cancelled',
  'blocked'
] as const;

export type MissionState = (typeof MISSION_STATES)[number];

export const TERMINAL_MISSION_STATES: readonly MissionState[] = ['completed', 'cancelled'] as const;

export const MAX_MISSIONS = 500;
export const MAX_TASKS_PER_MISSION = 64;
export const MAX_REQUEST_BUDGET = 10_000;
export const MAX_TOKEN_BUDGET = 2_000_000;
export const MAX_MISSION_ID_LENGTH = 80;
export const MAX_OBJECTIVE_LENGTH = 2000;
export const MAX_CHECKPOINT_NOTE_LENGTH = 2000;

export type MissionPriority = 'low' | 'normal' | 'high' | 'critical';

/**
 * Authoritative transition table matching rust-core/src/mission.rs::can_transition.
 * Self-transitions and outgoing transitions from terminal states (completed, cancelled)
 * are always disallowed.
 */
export const MISSION_TRANSITIONS: Readonly<Record<MissionState, readonly MissionState[]>> = {
  draft: ['planning', 'ready', 'cancelled', 'blocked'],
  planning: ['ready', 'blocked', 'cancelled', 'paused'],
  ready: ['running', 'waiting_approval', 'waiting_dependency', 'paused', 'blocked', 'cancelled'],
  running: ['waiting_approval', 'waiting_dependency', 'paused', 'verifying', 'failed', 'cancelled', 'blocked'],
  waiting_approval: ['running', 'ready', 'paused', 'cancelled', 'blocked'],
  waiting_dependency: ['ready', 'running', 'paused', 'blocked', 'cancelled'],
  paused: ['ready', 'running', 'cancelled', 'blocked'],
  verifying: ['completed', 'failed', 'running', 'blocked', 'cancelled'],
  blocked: ['ready', 'planning', 'cancelled'],
  failed: ['ready', 'planning', 'cancelled'],
  completed: [],
  cancelled: []
};

const MISSION_STATE_SET: ReadonlySet<string> = new Set(MISSION_STATES);
const TERMINAL_STATE_SET: ReadonlySet<string> = new Set(TERMINAL_MISSION_STATES);
const MISSION_ID_PATTERN = /^[A-Za-z0-9._-]+$/;
const UTF8_ENCODER = new TextEncoder();

export interface MissionBudget {
  request_budget: number;
  requests_used: number;
  token_budget: number;
  tokens_used: number;
}

export interface MissionCheckpoint {
  mission_id: string;
  state: MissionState;
  note: string;
  created_at_unix: number;
}

export interface MissionRecord {
  id: string;
  owner: string;
  objective: string;
  project_scope: string;
  priority: MissionPriority | string;
  state: MissionState;
  request_budget: number;
  requests_used: number;
  token_budget: number;
  tokens_used: number;
  permission_scope: string;
  acceptance_criteria: string[];
  checkpoint_note: string;
  created_at_unix: number;
  updated_at_unix: number;
}

export interface MissionTaskRecord {
  id: string;
  title: string;
  command_kind: string;
  payload: string;
  depends_on: string[];
  assigned_agent: string;
  state: string;
  output_preview: string;
  verified: boolean;
  updated_at_unix: number;
}

export interface MissionEventRecord {
  id: number;
  mission_id: string;
  from_state: MissionState | null;
  to_state: MissionState;
  reason: string;
  ts_unix: number;
}

export interface MissionTransitionContext {
  approvalGranted?: boolean;
  approverId?: string | null;
  reason?: string;
}

export type MissionTransitionCheck =
  | {
      ok: true;
      from: MissionState;
      to: MissionState;
      requiresApproval: boolean;
    }
  | {
      ok: false;
      code: 'INVALID_STATE' | 'SELF_TRANSITION' | 'INVALID_TRANSITION' | 'APPROVAL_REQUIRED';
      reason: string;
    };

export type BudgetCheckResult =
  | {
      ok: true;
      remainingRequests: number;
      remainingTokens: number;
    }
  | {
      ok: false;
      code: 'INVALID_BUDGET' | 'REQUEST_BUDGET_EXCEEDED' | 'TOKEN_BUDGET_EXCEEDED';
      reason: string;
    };

export type CheckpointValidationResult =
  | { ok: true; note: string; byteLength: number }
  | { ok: false; code: 'EMPTY_NOTE' | 'NOTE_TOO_LONG'; reason: string };

export function isMissionState(value: string): value is MissionState {
  return MISSION_STATE_SET.has(value);
}

export function isTerminalMissionState(state: string): boolean {
  return TERMINAL_STATE_SET.has(state);
}

/**
 * Authoritative mission lifecycle guard matching rust-core/src/mission.rs::can_transition.
 */
export function canTransitionMission(from: string, to: string): boolean {
  if (!isMissionState(from) || !isMissionState(to)) {
    return false;
  }
  if (from === to) {
    return false;
  }
  return MISSION_TRANSITIONS[from].includes(to);
}

/**
 * Forward progress out of `waiting_approval` (to `running` or `ready`) is fail-closed
 * and requires explicit approval. Safety transitions (`paused`, `cancelled`, `blocked`)
 * remain allowed without approval.
 */
export function requiresApprovalForTransition(from: string, to: string): boolean {
  return from === 'waiting_approval' && (to === 'running' || to === 'ready');
}

/**
 * Evaluate a mission state transition with fail-closed approval enforcement.
 */
export function evaluateMissionTransition(
  from: string,
  to: string,
  context: MissionTransitionContext = {}
): MissionTransitionCheck {
  if (!isMissionState(from)) {
    return {
      ok: false,
      code: 'INVALID_STATE',
      reason: `Unknown source mission state '${from}'`
    };
  }
  if (!isMissionState(to)) {
    return {
      ok: false,
      code: 'INVALID_STATE',
      reason: `Unknown target mission state '${to}'`
    };
  }
  if (from === to) {
    return {
      ok: false,
      code: 'SELF_TRANSITION',
      reason: `Self-transition '${from}' -> '${to}' is not allowed`
    };
  }
  if (!canTransitionMission(from, to)) {
    return {
      ok: false,
      code: 'INVALID_TRANSITION',
      reason: `Invalid mission transition: '${from}' -> '${to}'`
    };
  }

  const needsApproval = requiresApprovalForTransition(from, to);
  if (needsApproval && context.approvalGranted !== true) {
    return {
      ok: false,
      code: 'APPROVAL_REQUIRED',
      reason: `Transition '${from}' -> '${to}' requires explicit approval`
    };
  }

  return {
    ok: true,
    from,
    to,
    requiresApproval: needsApproval
  };
}

/**
 * Validate a mission identifier using the same character and length constraints
 * as rust-core/src/mission.rs::create_mission.
 */
export function isValidMissionId(id: string): boolean {
  const trimmed = id.trim();
  if (trimmed.length === 0 || trimmed.length > MAX_MISSION_ID_LENGTH) {
    return false;
  }
  return MISSION_ID_PATTERN.test(trimmed);
}

/**
 * Validate mission request and token budgets against numeric and cap boundaries.
 */
export function validateMissionBudget(budget: MissionBudget): BudgetCheckResult {
  const { request_budget, requests_used, token_budget, tokens_used } = budget;

  const allIntegers =
    Number.isSafeInteger(request_budget) &&
    Number.isSafeInteger(requests_used) &&
    Number.isSafeInteger(token_budget) &&
    Number.isSafeInteger(tokens_used);

  if (
    !allIntegers ||
    request_budget < 0 ||
    requests_used < 0 ||
    token_budget < 0 ||
    tokens_used < 0 ||
    request_budget > MAX_REQUEST_BUDGET ||
    token_budget > MAX_TOKEN_BUDGET
  ) {
    return {
      ok: false,
      code: 'INVALID_BUDGET',
      reason: 'Mission budgets must be non-negative safe integers within configured caps'
    };
  }

  if (requests_used > request_budget) {
    return {
      ok: false,
      code: 'REQUEST_BUDGET_EXCEEDED',
      reason: `Request budget exceeded (${requests_used}/${request_budget})`
    };
  }

  if (tokens_used > token_budget) {
    return {
      ok: false,
      code: 'TOKEN_BUDGET_EXCEEDED',
      reason: `Token budget exceeded (${tokens_used}/${token_budget})`
    };
  }

  return {
    ok: true,
    remainingRequests: request_budget - requests_used,
    remainingTokens: token_budget - tokens_used
  };
}

/**
 * Validate a checkpoint note using UTF-8 byte bounds matching rust-core/src/mission.rs.
 */
export function validateCheckpointNote(note: string): CheckpointValidationResult {
  const trimmed = note.trim();
  const byteLength = UTF8_ENCODER.encode(trimmed).length;
  if (byteLength === 0) {
    return {
      ok: false,
      code: 'EMPTY_NOTE',
      reason: 'Checkpoint note must not be empty'
    };
  }
  if (byteLength > MAX_CHECKPOINT_NOTE_LENGTH) {
    return {
      ok: false,
      code: 'NOTE_TOO_LONG',
      reason: `Checkpoint note must be 1..=${MAX_CHECKPOINT_NOTE_LENGTH} bytes`
    };
  }
  return { ok: true, note: trimmed, byteLength };
}
