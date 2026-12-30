// SPDX-License-Identifier: Apache-2.0
// Mission Control board view & presentation-order model selectively adapted from
// carlosrudriguez/threadwall (commit fb70da84eb9b00ae581be75581faa68226c979d1, MIT, Copyright 2026 Carlos Rodríguez).
// Pure TypeScript for Svelte 5 / Tauri (zero React or T3 Code dependency).
// Drag-and-drop changes presentation order ONLY and NEVER bypasses dependencies,
// permissions, or independent acceptance criteria.

export const MISSION_LANES = [
  'queued',
  'working',
  'blocked',
  'awaiting_review',
  'failed',
  'cancelled',
  'completed',
] as const;

export type MissionLane = (typeof MISSION_LANES)[number];

export interface MissionBoardCard {
  task_id: string;
  mission_id: string;
  title: string;
  owner_agent: string | null;
  lane: MissionLane;
  dependencies: string[];
  discoveries_count: number;
  pending_approvals: number;
  verified: boolean;
  worktree_diff_summary: string | null;
  updated_ms: number;
  urgent: boolean;
}

export interface MissionBoardView {
  filter_mission: string;
  manual_order: string[];
  compact: boolean;
}

export const DEFAULT_BOARD_VIEW: MissionBoardView = {
  filter_mission: '',
  manual_order: [],
  compact: false,
};

/**
 * Maps an authoritative Rust task/mission status string into one of the 7
 * Mission Control lanes. Unknown states fail closed to `blocked`.
 */
export function deriveAuthoritativeLane(
  rustStatus: string,
  pendingApprovals: number,
  verified: boolean,
): MissionLane {
  const s = rustStatus.trim().toLowerCase();
  if (s === 'cancelled' || s === 'canceled') return 'cancelled';
  if (s === 'failed' || s === 'error') return 'failed';
  if (s === 'blocked') return 'blocked';
  if (s === 'completed' || s === 'done') {
    return verified ? 'completed' : 'awaiting_review';
  }
  if (pendingApprovals > 0 || s === 'awaiting_review' || s === 'verifying') {
    return 'awaiting_review';
  }
  if (s === 'in_progress' || s === 'running' || s === 'working') return 'working';
  if (s === 'pending' || s === 'queued') return 'queued';
  return 'blocked';
}

/**
 * Reorders presentation display ONLY within the board view.
 * Explicitly refuses any lane transition (authoritative Rust events alone
 * control lane state, dependencies, permissions, and verification).
 */
export function reorderCardPresentation(
  view: MissionBoardView,
  taskId: string,
  beforeTaskId: string | null,
): MissionBoardView {
  const next = view.manual_order.filter((id) => id !== taskId);
  if (beforeTaskId === null) {
    next.push(taskId);
  } else {
    const idx = next.indexOf(beforeTaskId);
    if (idx === -1) {
      next.push(taskId);
    } else {
      next.splice(idx, 0, taskId);
    }
  }
  return { ...view, manual_order: next };
}

/**
 * Groups authoritative cards into the 7 lanes, respecting manual presentation
 * order while keeping urgent / pending-approval items visible at the top.
 */
export function groupBoardLanes(
  cards: readonly MissionBoardCard[],
  view: MissionBoardView,
): Record<MissionLane, MissionBoardCard[]> {
  const grouped: Record<MissionLane, MissionBoardCard[]> = {
    queued: [],
    working: [],
    blocked: [],
    awaiting_review: [],
    failed: [],
    cancelled: [],
    completed: [],
  };
  const filtered = view.filter_mission
    ? cards.filter((c) => c.mission_id === view.filter_mission)
    : [...cards];

  const rankIndex = new Map<string, number>();
  view.manual_order.forEach((id, idx) => rankIndex.set(id, idx));

  filtered.sort((a, b) => {
    if (a.urgent !== b.urgent) return a.urgent ? -1 : 1;
    const ra = rankIndex.get(a.task_id);
    const rb = rankIndex.get(b.task_id);
    if (ra !== undefined && rb !== undefined) return ra - rb;
    if (ra !== undefined) return -1;
    if (rb !== undefined) return 1;
    return b.updated_ms - a.updated_ms;
  });

  for (const card of filtered) {
    grouped[card.lane].push(card);
  }
  return grouped;
}
