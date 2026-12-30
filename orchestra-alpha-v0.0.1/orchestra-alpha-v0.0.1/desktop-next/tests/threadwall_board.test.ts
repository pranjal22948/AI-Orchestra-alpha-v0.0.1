// SPDX-License-Identifier: Apache-2.0
import { describe, expect, it } from 'vitest';
import {
  DEFAULT_BOARD_VIEW,
  deriveAuthoritativeLane,
  groupBoardLanes,
  reorderCardPresentation,
  type MissionBoardCard,
} from '../src/lib/threadwall_board';

describe('Threadwall Mission Control board model', () => {
  it('derives authoritative lanes from Rust status without allowing unverified completion', () => {
    expect(deriveAuthoritativeLane('completed', 0, false)).toBe('awaiting_review');
    expect(deriveAuthoritativeLane('completed', 0, true)).toBe('completed');
    expect(deriveAuthoritativeLane('in_progress', 1, false)).toBe('awaiting_review');
    expect(deriveAuthoritativeLane('in_progress', 0, false)).toBe('working');
    expect(deriveAuthoritativeLane('pending', 0, false)).toBe('queued');
    expect(deriveAuthoritativeLane('cancelled', 0, false)).toBe('cancelled');
    expect(deriveAuthoritativeLane('unknown_state', 0, false)).toBe('blocked');
  });

  it('reorders presentation only while keeping urgent items pinned and lanes authoritative', () => {
    const cards: MissionBoardCard[] = [
      {
        task_id: 't1',
        mission_id: 'm1',
        title: 'Inspect protocol',
        owner_agent: 'spec-a',
        lane: 'working',
        dependencies: [],
        discoveries_count: 1,
        pending_approvals: 0,
        verified: false,
        worktree_diff_summary: '+12 -2',
        updated_ms: 1000,
        urgent: false,
      },
      {
        task_id: 't2',
        mission_id: 'm1',
        title: 'Review approval',
        owner_agent: 'verifier',
        lane: 'working',
        dependencies: ['t1'],
        discoveries_count: 0,
        pending_approvals: 1,
        verified: false,
        worktree_diff_summary: null,
        updated_ms: 900,
        urgent: true,
      },
    ];
    const view = reorderCardPresentation(DEFAULT_BOARD_VIEW, 't1', 't2');
    const lanes = groupBoardLanes(cards, view);
    // Urgent card stays at top even if presentation reordered t1 before t2
    expect(lanes.working[0].task_id).toBe('t2');
    expect(lanes.working[1].task_id).toBe('t1');
  });
});
