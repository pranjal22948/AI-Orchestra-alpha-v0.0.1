<script lang="ts">
  import {
    Play,
    ShieldCheck,
    ShieldAlert,
    BookmarkPlus,
    RotateCcw,
    Terminal,
    Plus,
    CheckCircle2,
    AlertTriangle,
    ListTree
  } from 'lucide-svelte';
  import { missionStore } from '../../stores/mission.svelte';
  import { createSupervisedDryRunExecutor } from '../../utils/mission-controller';
  import type { RunnerTaskRecord } from '../../utils/mission-runner';
  import MissionBoard from '../MissionBoard.svelte';
  import { deriveAuthoritativeLane, type MissionBoardCard } from '../../threadwall_board';

  const dryRunExecutor = createSupervisedDryRunExecutor();

  let newMissionId = $state('');
  let newObjective = $state('');
  let checkpointNote = $state('');
  let approverId = $state('');
  let rollbackApproval = $state(false);
  let slashInput = $state('');
  let slashIsDesktop = $state(true);
  let slashApprovalGranted = $state(false);
  let slashReadOnly = $state(false);
  let slashOnline = $state(false);
  let slashAllowOfflineLocal = $state(true);
  let showSlashRef = $state(false);

  let active = $derived(missionStore.activeMission);
  let canApprove = $derived(approverId.trim().length > 0);
  let snapshotKb = $derived((missionStore.snapshotBytes / 1024).toFixed(1));
  let maxSnapshotMb = $derived((missionStore.maxSnapshotBytes / (1024 * 1024)).toFixed(1));
  let recentEvents = $derived(missionStore.events.slice(-8).reverse());
  let boardCards = $derived<MissionBoardCard[]>(
    missionStore.tasks.map((t) => {
      const pendingApprovals = t.state === 'waiting_approval' ? 1 : 0;
      const lane = deriveAuthoritativeLane(t.state, pendingApprovals, t.verified);
      return {
        task_id: t.id,
        mission_id: active?.id ?? 'default',
        title: t.title,
        owner_agent: t.assigned_agent ?? null,
        lane,
        dependencies: [...t.depends_on],
        discoveries_count: 0,
        pending_approvals: pendingApprovals,
        verified: t.verified,
        worktree_diff_summary: t.output_preview ? t.output_preview.slice(0, 120) : null,
        updated_ms: t.updated_at_unix * 1000,
        urgent: pendingApprovals > 0 || t.state === 'failed'
      };
    })
  );

  function stateBadgeClass(state: string): string {
    switch (state) {
      case 'completed':
        return 'text-[var(--success)]';
      case 'running':
      case 'verifying':
      case 'ready':
        return 'text-[var(--accent)]';
      case 'waiting_approval':
      case 'waiting_dependency':
      case 'paused':
        return 'text-[var(--warning)]';
      case 'failed':
      case 'blocked':
      case 'cancelled':
        return 'text-[var(--danger,#ef4444)]';
      default:
        return 'text-[var(--text-secondary)]';
    }
  }

  function handleCreateMission() {
    const id = newMissionId.trim() || `mission-${missionStore.missions.length + 1}`;
    const objective = newObjective.trim();
    if (!objective) return;
    const res = missionStore.createMission({ id, objective, setActive: true });
    if (res.ok) {
      newMissionId = '';
      newObjective = '';
    }
  }

  function buildSampleDag(): RunnerTaskRecord[] {
    const now = Math.floor(Date.now() / 1000);
    return [
      {
        id: 'inspect',
        title: 'Inspect scoped workspace',
        command_kind: 'read',
        payload: 'dry-run:inspect',
        depends_on: [],
        assigned_agent: 'analyst',
        state: 'pending',
        output_preview: '',
        verified: false,
        updated_at_unix: now
      },
      {
        id: 'apply-change',
        title: 'Prepare privileged patch step',
        command_kind: 'write',
        payload: 'dry-run:patch',
        depends_on: ['inspect'],
        assigned_agent: 'builder',
        state: 'pending',
        output_preview: '',
        verified: false,
        updated_at_unix: now,
        requires_approval: true
      },
      {
        id: 'verify',
        title: 'Verify mission acceptance criteria',
        command_kind: 'verify',
        payload: 'dry-run:verify',
        depends_on: ['apply-change'],
        assigned_agent: 'verifier',
        state: 'pending',
        output_preview: '',
        verified: false,
        updated_at_unix: now
      }
    ];
  }

  function handleLoadSamplePlan() {
    if (!active) return;
    if (active.state === 'draft') {
      missionStore.advanceMission(active.id, 'planning', {
        reason: 'Mission Control UI preparing sample DAG'
      });
    }
    missionStore.loadPlan(active.id, buildSampleDag(), {
      transitionToReady: true,
      reason: 'Loaded bounded 3-task dry-run DAG'
    });
  }

  async function handleRunSupervised() {
    if (!active) return;
    await missionStore.runMission(active.id, {
      executor: dryRunExecutor,
      maxSteps: 16,
      maxDefectRetries: 2,
      approvalGranted: false,
      verifier: () => ({
        passed: true,
        summary: 'Supervised dry-run verification passed'
      })
    });
  }

  async function handleApproveAndResume() {
    if (!active || !canApprove) return;
    await missionStore.approveAndResume(active.id, approverId.trim(), {
      executor: dryRunExecutor,
      maxSteps: 16,
      maxDefectRetries: 2,
      verifier: () => ({
        passed: true,
        summary: 'Supervised dry-run verification passed after approval'
      })
    });
  }

  function handleSaveCheckpoint() {
    if (!active) return;
    const note = checkpointNote.trim() || `checkpoint-${missionStore.checkpoints.length + 1}`;
    const res = missionStore.createCheckpoint(active.id, note);
    if (res.ok) {
      checkpointNote = '';
    }
  }

  function handleRollback(index: number) {
    if (!active) return;
    missionStore.rollback(active.id, {
      checkpointIndex: index,
      approvalGranted: rollbackApproval,
      approverId: approverId.trim() || null,
      reason: 'UI verified rollback'
    });
  }

  function handleSlashSubmit() {
    const raw = slashInput.trim();
    if (!raw) return;
    const res = missionStore.executeSlash(raw, {
      isDesktop: slashIsDesktop,
      approvalGranted: slashApprovalGranted,
      readOnlyMode: slashReadOnly,
      online: slashOnline,
      allowOfflineLocal: slashAllowOfflineLocal
    });
    if (res.ok) {
      slashInput = '';
    }
  }
</script>

<section
  class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-4"
  data-testid="mission-control-panel"
>
  <div class="flex flex-wrap items-center justify-between gap-2">
    <div class="flex items-center gap-2">
      <ListTree class="w-4 h-4 text-[var(--accent)]" />
      <h2 class="text-[14px] font-semibold">Mission Control (Bounded Dry-Run)</h2>
    </div>
    <div class="flex items-center gap-2 mono text-[11px] text-[var(--text-muted)]">
      <span>{missionStore.missions.length} missions</span>
      <span>·</span>
      <span>snapshot {snapshotKb} KiB / {maxSnapshotMb} MiB</span>
    </div>
  </div>

  {#if missionStore.storageWarning}
    <div
      class="flex items-center gap-2 p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[12px] text-[var(--warning)]"
      data-testid="mission-storage-warning"
    >
      <AlertTriangle class="w-4 h-4 shrink-0" />
      <span>{missionStore.storageWarning}</span>
    </div>
  {/if}

  {#if missionStore.lastError}
    <div
      class="flex items-center gap-2 p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[11.5px] text-[var(--warning)]"
      data-testid="mission-last-error"
    >
      <ShieldAlert class="w-4 h-4 shrink-0" />
      <span>[{missionStore.lastError.code}] {missionStore.lastError.reason}</span>
    </div>
  {/if}

  <!-- Mission selector & quick create -->
  <div class="grid grid-cols-1 md:grid-cols-3 gap-2">
    <input
      type="text"
      bind:value={newMissionId}
      placeholder="mission-id (optional)"
      class="px-2.5 py-1.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[12px] text-[var(--text)]"
      data-testid="mission-id-input"
    />
    <input
      type="text"
      bind:value={newObjective}
      placeholder="Mission objective..."
      class="px-2.5 py-1.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[12px] text-[var(--text)]"
      data-testid="mission-objective-input"
      onkeydown={(e) => {
        if (e.key === 'Enter') handleCreateMission();
      }}
    />
    <button
      type="button"
      onclick={handleCreateMission}
      disabled={!newObjective.trim()}
      class="inline-flex items-center justify-center gap-1.5 px-3 py-1.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] text-[12px] font-medium text-[var(--text)] disabled:opacity-50"
      data-testid="mission-create-btn"
    >
      <Plus class="w-3.5 h-3.5" />
      Create Draft Mission
    </button>
  </div>

  {#if missionStore.missions.length > 0}
    <div class="flex flex-wrap items-center gap-2">
      <label class="text-[11.5px] text-[var(--text-muted)]" for="mission-select">Active:</label>
      <select
        id="mission-select"
        class="px-2.5 py-1 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[11.5px] text-[var(--text)]"
        value={missionStore.activeMissionId ?? ''}
        onchange={(e) => {
          const val = (e.currentTarget as HTMLSelectElement).value;
          if (val) missionStore.setActiveMission(val);
        }}
        data-testid="mission-select"
      >
        {#each missionStore.missions as m (m.id)}
          <option value={m.id}>{m.id} ({m.state})</option>
        {/each}
      </select>
      {#if active}
        <span
          class="mono text-[11px] px-2 py-0.5 rounded bg-[var(--elevated)] {stateBadgeClass(active.state)}"
          data-testid="mission-active-state"
        >
          {active.state}
        </span>
        <span class="mono text-[11px] text-[var(--text-muted)]">
          req {active.requests_used}/{active.request_budget} · tok {active.tokens_used}/{active.token_budget}
        </span>
      {/if}
    </div>
  {/if}

  {#if active}
    <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)] space-y-2.5">
      <div class="text-[12.5px] font-medium text-[var(--text)]">{active.objective}</div>

      <div class="flex flex-wrap items-center gap-2">
        <button
          type="button"
          onclick={handleLoadSamplePlan}
          disabled={missionStore.running}
          class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg border border-[var(--border)] bg-[var(--elevated)] text-[11.5px] text-[var(--text)] disabled:opacity-50"
          data-testid="mission-load-plan-btn"
        >
          <ListTree class="w-3.5 h-3.5" />
          Load Sample DAG
        </button>
        <button
          type="button"
          onclick={handleRunSupervised}
          disabled={missionStore.running || missionStore.tasks.length === 0}
          class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg border border-[var(--border)] bg-[var(--accent-soft)] text-[11.5px] text-[var(--accent)] disabled:opacity-50"
          data-testid="mission-run-btn"
        >
          <Play class="w-3.5 h-3.5" />
          {missionStore.running ? 'Running...' : 'Run Supervised Plan'}
        </button>
      </div>

      <!-- Shield fail-closed approval gate -->
      {#if active.state === 'waiting_approval'}
        <div
          class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--surface)] space-y-2"
          data-testid="mission-approval-gate"
        >
          <div class="flex items-center gap-1.5 text-[12px] font-medium text-[var(--warning)]">
            <ShieldAlert class="w-4 h-4" />
            Shield Approval Required (fail-closed)
          </div>
          <div class="flex flex-wrap items-center gap-2">
            <input
              type="text"
              bind:value={approverId}
              placeholder="Approver ID (required)"
              class="px-2.5 py-1 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[11.5px] text-[var(--text)]"
              data-testid="mission-approver-input"
            />
            <button
              type="button"
              onclick={handleApproveAndResume}
              disabled={!canApprove || missionStore.running}
              class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg border border-[var(--border)] bg-[var(--elevated)] text-[11.5px] text-[var(--success)] disabled:opacity-50"
              data-testid="mission-approve-resume-btn"
            >
              <ShieldCheck class="w-3.5 h-3.5" />
              Approve &amp; Resume
            </button>
          </div>
        </div>
      {/if}

      <!-- Tasks list -->
      {#if missionStore.tasks.length > 0}
        <div class="space-y-1">
          {#each missionStore.tasks as task (task.id)}
            <div class="flex items-center justify-between gap-2 px-2 py-1 rounded border border-[var(--border)] bg-[var(--surface)] mono text-[11px]">
              <span class="truncate text-[var(--text)]">
                {task.id}: {task.title}
              </span>
              <span class="shrink-0 flex items-center gap-1.5">
                {#if task.verified}
                  <CheckCircle2 class="w-3.5 h-3.5 text-[var(--success)]" />
                {/if}
                <span class="text-[var(--text-muted)]">{task.state}</span>
              </span>
            </div>
          {/each}
        </div>
      {/if}

      <!-- Checkpoints & verified rollback -->
      <div class="pt-2 border-t border-[var(--border)] space-y-2">
        <div class="flex flex-wrap items-center gap-2">
          <input
            type="text"
            bind:value={checkpointNote}
            placeholder="Checkpoint note..."
            class="flex-1 min-w-[160px] px-2.5 py-1 rounded-lg border border-[var(--border)] bg-[var(--surface)] mono text-[11.5px] text-[var(--text)]"
            data-testid="mission-checkpoint-input"
          />
          <button
            type="button"
            onclick={handleSaveCheckpoint}
            class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg border border-[var(--border)] bg-[var(--elevated)] text-[11.5px] text-[var(--text)]"
            data-testid="mission-checkpoint-btn"
          >
            <BookmarkPlus class="w-3.5 h-3.5" />
            Save Checkpoint
          </button>
          <label class="inline-flex items-center gap-1 text-[11px] text-[var(--text-muted)]">
            <input type="checkbox" bind:checked={rollbackApproval} />
            Approve rollback
          </label>
        </div>
        {#if missionStore.checkpoints.length > 0}
          <div class="space-y-1">
            {#each missionStore.checkpoints as cp, idx (`${cp.created_at_unix}-${idx}`)}
              <div class="flex items-center justify-between gap-2 px-2 py-1 rounded border border-[var(--border)] bg-[var(--surface)] mono text-[11px]">
                <span class="truncate text-[var(--text-secondary)]">
                  #{idx + 1} [{cp.state}] {cp.note}
                </span>
                <button
                  type="button"
                  onclick={() => handleRollback(idx)}
                  class="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-[var(--elevated)] text-[var(--warning)]"
                >
                  <RotateCcw class="w-3 h-3" />
                  Rollback
                </button>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    </div>
  {/if}

  <!-- 16 Singularity Slash Commands bar -->
  <div class="space-y-2 pt-2 border-t border-[var(--border)]" data-testid="mission-slash-bar">
    <div class="flex items-center justify-between gap-2">
      <div class="flex items-center gap-1.5 text-[12px] font-medium text-[var(--text)]">
        <Terminal class="w-3.5 h-3.5 text-[var(--accent)]" />
        Singularity Slash Commands ({missionStore.slashCommands.length})
      </div>
      <button
        type="button"
        onclick={() => (showSlashRef = !showSlashRef)}
        class="mono text-[11px] text-[var(--text-muted)] hover:text-[var(--text)]"
      >
        {showSlashRef ? 'Hide reference' : 'Show all 16'}
      </button>
    </div>

    <div class="flex flex-wrap items-center gap-2">
      <input
        type="text"
        bind:value={slashInput}
        placeholder="/goal, /plan, /audit, /checkpoint, /stop..."
        class="flex-1 min-w-[200px] px-2.5 py-1.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[12px] text-[var(--text)]"
        data-testid="mission-slash-input"
        onkeydown={(e) => {
          if (e.key === 'Enter') handleSlashSubmit();
        }}
      />
      <button
        type="button"
        onclick={handleSlashSubmit}
        class="px-3 py-1.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] mono text-[12px] text-[var(--text)]"
        data-testid="mission-slash-run-btn"
      >
        Dispatch
      </button>
    </div>

    <div class="flex flex-wrap items-center gap-3 text-[11px] text-[var(--text-muted)] mono">
      <label class="inline-flex items-center gap-1">
        <input type="checkbox" bind:checked={slashIsDesktop} />
        isDesktop
      </label>
      <label class="inline-flex items-center gap-1">
        <input type="checkbox" bind:checked={slashApprovalGranted} />
        approvalGranted
      </label>
      <label class="inline-flex items-center gap-1">
        <input type="checkbox" bind:checked={slashReadOnly} />
        readOnlyMode
      </label>
      <label class="inline-flex items-center gap-1">
        <input type="checkbox" bind:checked={slashOnline} />
        online
      </label>
      <label class="inline-flex items-center gap-1">
        <input type="checkbox" bind:checked={slashAllowOfflineLocal} />
        allowOfflineLocal
      </label>
    </div>

    {#if missionStore.lastSlash}
      <div
        class="p-2 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[11px] text-[var(--success)]"
        data-testid="mission-slash-output"
      >
        {missionStore.lastSlash.spec.command}: {missionStore.lastSlash.message}
      </div>
    {/if}

    {#if showSlashRef}
      <div class="grid grid-cols-2 md:grid-cols-4 gap-1.5">
        {#each missionStore.slashCommands as cmd (cmd.name)}
          <button
            type="button"
            onclick={() => {
              slashInput = cmd.requiresArgs ? `${cmd.command} ` : cmd.command;
            }}
            class="text-left p-2 rounded border border-[var(--border)] bg-[var(--bg)] hover:bg-[var(--elevated)] space-y-0.5"
          >
            <div class="mono text-[11px] text-[var(--accent)]">{cmd.command}</div>
            <div class="text-[10.5px] text-[var(--text-muted)] line-clamp-1">{cmd.description}</div>
          </button>
        {/each}
      </div>
    {/if}
  </div>

  {#if boardCards.length > 0}
    <div class="pt-3 border-t border-[var(--border)] space-y-2" data-testid="mission-threadwall-board">
      <div class="text-[11px] text-[var(--text-muted)] mono">
        Threadwall Mission Board (authoritative Rust/Mission state; reordering is presentation-only)
      </div>
      <MissionBoard cards={boardCards} />
    </div>
  {/if}

  {#if recentEvents.length > 0}
    <div class="pt-2 border-t border-[var(--border)] space-y-1">
      <div class="text-[11px] text-[var(--text-muted)] mono">Recent mission events</div>
      <div class="max-h-[120px] overflow-y-auto space-y-1">
        {#each recentEvents as evt (evt.id)}
          <div class="mono text-[10.5px] text-[var(--text-secondary)] truncate">
            #{evt.id} [{evt.from_state ?? '∅'} → {evt.to_state}] {evt.reason}
          </div>
        {/each}
      </div>
    </div>
  {/if}
</section>
