<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Threadwall-inspired Mission Control Board (Svelte 5, zero React/T3 dependency). -->
<script lang="ts">
  import {
    DEFAULT_BOARD_VIEW,
    MISSION_LANES,
    groupBoardLanes,
    reorderCardPresentation,
    type MissionBoardCard,
    type MissionBoardView,
    type MissionLane,
  } from '../threadwall_board';

  interface Props {
    cards: MissionBoardCard[];
    onCancelTask?: (taskId: string) => void;
    onInspectDiff?: (taskId: string) => void;
  }

  let { cards = [], onCancelTask, onInspectDiff }: Props = $props();
  let view = $state<MissionBoardView>({ ...DEFAULT_BOARD_VIEW });

  const LANE_LABELS: Record<MissionLane, string> = {
    queued: 'Queued',
    working: 'Working',
    blocked: 'Blocked',
    awaiting_review: 'Awaiting Review',
    failed: 'Failed',
    cancelled: 'Cancelled',
    completed: 'Completed',
  };

  let grouped = $derived(groupBoardLanes(cards, view));

  function moveBefore(taskId: string, beforeTaskId: string | null) {
    view = reorderCardPresentation(view, taskId, beforeTaskId);
  }
</script>

<section class="mission-board" aria-label="Mission Control Board">
  <div class="board-lanes">
    {#each MISSION_LANES as lane}
      <div class="board-lane" data-lane={lane}>
        <header class="lane-header">
          <span>{LANE_LABELS[lane]}</span>
          <span class="lane-count">{grouped[lane].length}</span>
        </header>
        <div class="lane-cards">
          {#each grouped[lane] as card, idx (card.task_id)}
            <article class={['mission-card', card.urgent && 'urgent']}>
              <div class="card-title">{card.title}</div>
              <div class="card-meta">
                <span>{card.owner_agent ?? 'unassigned'}</span>
                <span>deps: {card.dependencies.length}</span>
                <span>disc: {card.discoveries_count}</span>
                {#if card.pending_approvals > 0}
                  <span class="badge-approval">approvals: {card.pending_approvals}</span>
                {/if}
              </div>
              {#if card.worktree_diff_summary}
                <div class="card-diff">{card.worktree_diff_summary}</div>
              {/if}
              <div class="card-actions">
                {#if idx > 0}
                  <button
                    type="button"
                    onclick={() => moveBefore(card.task_id, grouped[lane][idx - 1].task_id)}
                  >
                    Move Up
                  </button>
                {/if}
                {#if onInspectDiff && card.worktree_diff_summary}
                  <button type="button" onclick={() => onInspectDiff(card.task_id)}>Diff</button>
                {/if}
                {#if onCancelTask && (lane === 'working' || lane === 'queued')}
                  <button type="button" onclick={() => onCancelTask(card.task_id)}>Cancel</button>
                {/if}
              </div>
            </article>
          {/each}
        </div>
      </div>
    {/each}
  </div>
</section>
