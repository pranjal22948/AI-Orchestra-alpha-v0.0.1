<script lang="ts">
  import { onMount } from 'svelte';
  import { OctagonX, ShieldCheck, Lock, FileCheck2, AlertTriangle, RefreshCw, KeyRound, ShieldAlert } from 'lucide-svelte';
  import {
    emergencyStop,
    getAuditLog,
    getSentinelDiagnostics,
    type AuditEntry,
    type SentinelDiagnostics
  } from '../lib/services/backend';
  import { SyntheticVaultBroker, type ScopedLease } from '../lib/utils/vault';
  import { appStore } from '../lib/stores/app.svelte';

  let activeTab = $state<'overview' | 'sentinel' | 'vault' | 'policies' | 'audit' | 'approvals'>('overview');
  let auditEntries = $state<AuditEntry[]>([]);
  let sentinel = $state<SentinelDiagnostics | null>(null);
  let loadingAudit = $state(false);

  // Strictly synthetic credential broker (CONT-10 / CONT-26): never holds real user secrets.
  const vaultBroker = new SyntheticVaultBroker();
  const syntheticHandles = [
    vaultBroker.registerSynthetic('Demo Ollama Loopback', 'ollama:loopback', 'api_key'),
    vaultBroker.registerSynthetic('Demo Repo Read-Only', 'forge:read', 'ssh_key')
  ];
  let activeLeases = $state<ScopedLease[]>([]);
  let vaultLog = $state<string>('No leases issued yet. All handles are synthetic references (cred://synthetic/...).');

  function issueSyntheticLease(handle: string, scope: string) {
    const lease = vaultBroker.issueLease(handle, scope, 60_000);
    activeLeases = [lease, ...activeLeases.slice(0, 5)];
    vaultLog = `Issued 60s scoped lease ${lease.leaseId} for ${handle} (nonce ${lease.nonce}).`;
  }

  function testLeaseUse(lease: ScopedLease) {
    const res = vaultBroker.authorizeUse(lease.leaseId, lease.actionScope, lease.nonce);
    vaultLog = res.ok
      ? `Authorized single-use nonce for ${lease.leaseId} (${lease.actionScope}). A second attempt will trigger replay protection.`
      : `Rejected ${lease.leaseId}: ${res.reason}.`;
  }

  function revokeSyntheticLease(leaseId: string) {
    vaultBroker.revokeLease(leaseId);
    activeLeases = activeLeases.map((l) => (l.leaseId === leaseId ? { ...l, revoked: true } : l));
    vaultLog = `Revoked lease ${leaseId}. Subsequent use is denied.`;
  }

  async function refreshSentinel() {
    try {
      sentinel = await getSentinelDiagnostics();
    } catch {
      sentinel = null;
    }
  }

  const policies = [
    { id: 'pol-det', scope: 'deterministic_zero_llm', effect: 'allow', note: 'Bounded arithmetic; 512 MiB OOM floor' },
    { id: 'pol-local', scope: 'ollama:loopback', effect: 'allow', note: 'Loopback-only Ollama with Shield audit logging' },
    { id: 'pol-wf', scope: 'workflow:import', effect: 'deny', note: 'Imported permissions always forced false' },
    { id: 'pol-shell', scope: 'ipc:execute_shell', effect: 'deny', note: 'Command does not exist (narrow typed IPC only)' },
    { id: 'pol-fs', scope: 'ipc:arbitrary_fs', effect: 'deny', note: 'No arbitrary filesystem commands exposed' }
  ];

  async function refreshAudit() {
    loadingAudit = true;
    try {
      auditEntries = await getAuditLog();
    } catch {
      auditEntries = [];
    } finally {
      loadingAudit = false;
    }
  }

  onMount(() => {
    void refreshAudit();
    void refreshSentinel();
  });

  async function triggerStop() {
    await emergencyStop();
    appStore.busy = false;
    appStore.statusText = 'Emergency Stop';
  }
</script>

<div class="flex-1 overflow-y-auto p-6">
  <div class="max-w-[1100px] mx-auto space-y-5">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div>
        <h1 class="text-[22px] font-semibold">Security & Trust Center</h1>
        <p class="text-[13.5px] text-[var(--text-secondary)]">
          Shield authorization, enforced IPC boundaries, and live audit records.
        </p>
      </div>
      <button
        type="button"
        data-testid="security-emergency-stop"
        onclick={triggerStop}
        class="h-9 px-3.5 rounded-lg border border-[var(--error)] text-[var(--error)] hover:bg-[var(--elevated)] flex items-center gap-1.5 text-[13px] font-medium cursor-pointer motion-control"
      >
        <OctagonX class="w-4 h-4" />
        Emergency Stop
      </button>
    </div>

    <div class="flex flex-wrap gap-1 border-b border-[var(--border)]">
      {#each [['overview', 'Overview'], ['sentinel', 'Sentinel & Isolation'], ['vault', 'Synthetic Vault'], ['policies', 'Policy Rules'], ['audit', 'Audit Log'], ['approvals', 'Pending Approvals']] as [id, label]}
        <button
          type="button"
          data-testid={`security-tab-${id}`}
          onclick={() => {
            activeTab = id as typeof activeTab;
            if (id === 'audit') void refreshAudit();
            if (id === 'sentinel') void refreshSentinel();
          }}
          class="px-3.5 h-9 text-[13px] font-medium border-b-2 transition-colors cursor-pointer {activeTab === id
            ? 'border-[var(--accent)] text-[var(--text)]'
            : 'border-transparent text-[var(--text-secondary)] hover:text-[var(--text)]'}"
        >
          {label}
          {#if id === 'audit'}
            <span class="ml-1 mono text-[11px] text-[var(--text-muted)]">({auditEntries.length})</span>
          {:else if id === 'approvals'}
            <span class="ml-1 mono text-[11px] text-[var(--text-muted)]">({appStore.approvals.filter((a) => a.status === 'pending').length})</span>
          {/if}
        </button>
      {/each}
    </div>

    {#if activeTab === 'overview'}
      <div class="p-4 rounded-xl border border-[var(--warning)]/50 bg-[var(--surface)] flex items-start gap-3">
        <Lock class="w-4 h-4 text-[var(--warning)] shrink-0 mt-0.5" />
        <p class="text-[13px] text-[var(--text-secondary)] leading-relaxed">
          Shield is a process authorization mechanism, not a complete operating-system sandbox.
          Strict OS Sandbox Mode remains <strong class="text-[var(--text)]">disabled</strong> until full execution-path isolation is verified.
          No raw secrets or credentials are exposed to frontend state or models.
        </p>
      </div>

      <div class="grid grid-cols-1 md:grid-cols-3 gap-3">
        <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
          <div class="flex items-center gap-2 text-[13.5px] font-medium mb-1">
            <ShieldCheck class="w-4 h-4 text-[var(--success)]" />
            Default-Deny Policy
          </div>
          <div class="text-[12.5px] text-[var(--text-secondary)]">
            Ordered allow / ask / deny rules enforced in Rust <span class="mono">orchestra-core</span>.
          </div>
        </div>
        <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
          <div class="flex items-center gap-2 text-[13.5px] font-medium mb-1">
            <FileCheck2 class="w-4 h-4 text-[var(--accent)]" />
            Typed IPC Surface
          </div>
          <div class="text-[12.5px] text-[var(--text-secondary)]">
            Narrow typed commands only; real PID cancellation; no generic <span class="mono">execute_shell</span> bridge.
          </div>
        </div>
        <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
          <div class="flex items-center gap-2 text-[13.5px] font-medium mb-1">
            <AlertTriangle class="w-4 h-4 text-[var(--warning)]" />
            Vault & Isolation
          </div>
          <div class="text-[12.5px] text-[var(--text-secondary)]">
            Synthetic lease broker ready for testing; real OS keychain / KeePassXC remains disabled until approved.
          </div>
        </div>
      </div>
    {:else if activeTab === 'sentinel'}
      <div class="space-y-4">
        <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-3">
          <div class="flex items-center justify-between">
            <div class="flex items-center gap-2 text-[14px] font-semibold">
              <ShieldAlert class="w-4 h-4 text-[var(--accent)]" />
              Sentinel Read-Only Diagnostics & Bubblewrap Probe
            </div>
            <button
              type="button"
              onclick={refreshSentinel}
              class="h-8 px-3 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12px] flex items-center gap-1.5 cursor-pointer"
            >
              <RefreshCw class="w-3.5 h-3.5" />
              Re-probe
            </button>
          </div>
          {#if sentinel}
            <div class="grid grid-cols-2 md:grid-cols-3 gap-2.5 text-[12px] mono">
              <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)]">
                <div class="text-[var(--text-muted)]">Process Privilege</div>
                <div class="{sentinel.runningAsRoot ? 'text-[var(--error)]' : 'text-[var(--success)]'} font-semibold mt-0.5">
                  {sentinel.runningAsRoot ? 'ROOT (UNSAFE)' : 'Unprivileged User'}
                </div>
              </div>
              <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)]">
                <div class="text-[var(--text-muted)]">Bubblewrap (bwrap)</div>
                <div class="{sentinel.bwrapProbeOk ? 'text-[var(--success)]' : 'text-[var(--warning)]'} font-semibold mt-0.5">
                  {sentinel.bwrapInstalled ? `${sentinel.bwrapVersion ?? 'installed'} · ${sentinel.bwrapProbeOk ? 'probe PASS' : 'probe blocked'}` : 'not found'}
                </div>
              </div>
              <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)]">
                <div class="text-[var(--text-muted)]">Strict OS Sandbox</div>
                <div class="text-[var(--warning)] font-semibold mt-0.5">
                  {sentinel.strictSandboxMode ? 'ENABLED' : 'DISABLED (honest boundary)'}
                </div>
              </div>
              <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)]">
                <div class="text-[var(--text-muted)]">Sentinel Mode</div>
                <div class="text-[var(--accent)] font-semibold mt-0.5">{sentinel.sentinelMode} (read-only)</div>
              </div>
              <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)]">
                <div class="text-[var(--text-muted)]">Rootless Container</div>
                <div class="text-[var(--text)] mt-0.5">podman: {sentinel.podmanInstalled ? 'detected' : 'absent'}</div>
              </div>
              <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)]">
                <div class="text-[var(--text-muted)]">Polkit / Audit Chain</div>
                <div class="text-[var(--text)] mt-0.5">pkexec: {sentinel.polkitPresent ? 'present (unused)' : 'absent'} · audit: {sentinel.auditChainPresent ? 'active' : 'empty'}</div>
              </div>
            </div>
            <p class="text-[12px] text-[var(--text-secondary)]">{sentinel.note}</p>
          {:else}
            <div class="text-[12.5px] text-[var(--text-muted)]">Loading read-only Sentinel diagnostics...</div>
          {/if}
        </div>

        <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-2">
          <div class="text-[13px] font-semibold">Sentinel 5-Tier Permission Matrix (Rust Core Model)</div>
          <div class="grid grid-cols-1 sm:grid-cols-5 gap-2 text-[11.5px]">
            {#each [['Observer', 'Read-only diagnostics (active default)', true], ['Assistant', 'User-level bounded tasks', false], ['Developer', 'Scoped repo & build actions', false], ['Administrator', 'Requires separate human lease', false], ['Recovery', 'Per-action human approval', false]] as [tier, desc, active]}
              <div class="p-2.5 rounded-lg border {active ? 'border-[var(--accent)] bg-[var(--accent-soft)]' : 'border-[var(--border)] bg-[var(--bg)]'}">
                <div class="font-semibold mono text-[var(--text)]">{tier}</div>
                <div class="text-[var(--text-secondary)] mt-0.5 leading-snug">{desc}</div>
              </div>
            {/each}
          </div>
        </div>
      </div>
    {:else if activeTab === 'vault'}
      <div class="space-y-4">
        <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-3">
          <div class="flex items-center gap-2 text-[14px] font-semibold">
            <KeyRound class="w-4 h-4 text-[var(--accent)]" />
            Synthetic Vault Lease Broker (Zero Raw Secrets)
          </div>
          <p class="text-[12.5px] text-[var(--text-secondary)]">
            Demonstrates opaque <span class="mono">cred://synthetic/...</span> handles, 60-second TTL leases, single-use nonce replay protection, and revocation. Real user credentials are never stored here.
          </p>
          <div class="grid grid-cols-1 md:grid-cols-2 gap-2.5">
            {#each syntheticHandles as h}
              <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)] flex items-center justify-between gap-2">
                <div class="min-w-0">
                  <div class="text-[12.5px] font-medium truncate">{h.label}</div>
                  <div class="mono text-[11px] text-[var(--accent)] truncate">{h.handle}</div>
                  <div class="mono text-[10.5px] text-[var(--text-muted)]">scope: {h.scope} · synthetic</div>
                </div>
                <button
                  type="button"
                  data-testid="vault-issue-lease"
                  onclick={() => issueSyntheticLease(h.handle, h.scope)}
                  class="h-8 px-2.5 rounded-lg border border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--accent)] text-[11.5px] shrink-0 cursor-pointer"
                >
                  Issue 60s Lease
                </button>
              </div>
            {/each}
          </div>
          <div class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[11.5px] text-[var(--text-secondary)]" data-testid="vault-status-log">
            {vaultLog}
          </div>
          {#if activeLeases.length > 0}
            <div class="space-y-1.5">
              {#each activeLeases as l}
                <div class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] flex flex-wrap items-center justify-between gap-2 mono text-[11.5px]">
                  <div>
                    <span class="text-[var(--text)]">{l.leaseId}</span>
                    <span class="text-[var(--text-muted)]"> · {l.actionScope} · {l.revoked ? 'REVOKED' : 'active'}</span>
                  </div>
                  <div class="flex items-center gap-1.5">
                    <button
                      type="button"
                      onclick={() => testLeaseUse(l)}
                      class="h-7 px-2 rounded border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[11px] cursor-pointer"
                    >
                      Verify Nonce
                    </button>
                    <button
                      type="button"
                      onclick={() => revokeSyntheticLease(l.leaseId)}
                      disabled={l.revoked}
                      class="h-7 px-2 rounded border border-[var(--error)]/60 text-[var(--error)] hover:bg-[var(--elevated)] text-[11px] cursor-pointer disabled:opacity-40"
                    >
                      Revoke
                    </button>
                  </div>
                </div>
              {/each}
            </div>
          {/if}
        </div>
      </div>
    {:else if activeTab === 'policies'}
      <div class="rounded-xl border border-[var(--border)] bg-[var(--surface)] overflow-hidden">
        <table class="w-full text-[13px]">
          <thead class="bg-[var(--elevated)] text-[var(--text-muted)] text-[11.5px] uppercase tracking-wider">
            <tr>
              <th class="text-left px-4 py-2.5">Rule ID</th>
              <th class="text-left px-4 py-2.5">Scope</th>
              <th class="text-left px-4 py-2.5">Effect</th>
              <th class="text-left px-4 py-2.5">Notes</th>
            </tr>
          </thead>
          <tbody class="divide-y divide-[var(--border)]">
            {#each policies as p}
              <tr>
                <td class="px-4 py-2.5 mono text-[12px] text-[var(--text)]">{p.id}</td>
                <td class="px-4 py-2.5 mono text-[12px] text-[var(--text-secondary)]">{p.scope}</td>
                <td class="px-4 py-2.5">
                  <span class="mono text-[11.5px] px-2 py-0.5 rounded bg-[var(--elevated)] {p.effect === 'allow' ? 'text-[var(--success)]' : p.effect === 'ask' ? 'text-[var(--warning)]' : 'text-[var(--error)]'}">
                    {p.effect}
                  </span>
                </td>
                <td class="px-4 py-2.5 text-[12.5px] text-[var(--text-secondary)]">{p.note}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {:else if activeTab === 'audit'}
      <div class="space-y-3">
        <div class="flex items-center justify-between">
          <div class="text-[12.5px] text-[var(--text-secondary)]">
            Recent entries from <span class="mono">shield-audit.jsonl</span> (read-only bounded view, last 30 events).
          </div>
          <button
            type="button"
            onclick={refreshAudit}
            disabled={loadingAudit}
            class="h-8 px-3 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12px] flex items-center gap-1.5 cursor-pointer motion-control"
          >
            <RefreshCw class="w-3.5 h-3.5" />
            Refresh
          </button>
        </div>
        {#if auditEntries.length === 0}
          <div class="p-6 rounded-xl border border-[var(--border)] bg-[var(--surface)] text-center text-[13px] text-[var(--text-secondary)]">
            No Shield audit events recorded yet in this data root. Run a local model query to generate signed entries.
          </div>
        {:else}
          <div class="rounded-xl border border-[var(--border)] bg-[var(--surface)] overflow-hidden">
            <table class="w-full text-[12.5px]">
              <thead class="bg-[var(--elevated)] text-[var(--text-muted)] text-[11px] uppercase tracking-wider">
                <tr>
                  <th class="text-left px-3.5 py-2">Time</th>
                  <th class="text-left px-3.5 py-2">Action</th>
                  <th class="text-left px-3.5 py-2">Effect</th>
                  <th class="text-left px-3.5 py-2">Resource</th>
                  <th class="text-left px-3.5 py-2">Actor</th>
                </tr>
              </thead>
              <tbody class="divide-y divide-[var(--border)] mono text-[11.5px]">
                {#each auditEntries as ev}
                  <tr>
                    <td class="px-3.5 py-2 text-[var(--text-muted)]">{ev.ts.slice(0, 19)}</td>
                    <td class="px-3.5 py-2 text-[var(--text)]">{ev.action}</td>
                    <td class="px-3.5 py-2 {ev.effect === 'allow' ? 'text-[var(--success)]' : 'text-[var(--warning)]'}">{ev.effect}</td>
                    <td class="px-3.5 py-2 text-[var(--text-secondary)] truncate max-w-[260px]">{ev.resource}</td>
                    <td class="px-3.5 py-2 text-[var(--text-muted)]">{ev.actor}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
      </div>
    {:else}
      <div class="p-6 rounded-xl border border-[var(--border)] bg-[var(--surface)] text-center space-y-1.5">
        <div class="text-[14px] font-medium text-[var(--text)]">No pending approvals</div>
        <p class="text-[12.5px] text-[var(--text-secondary)]">
          Elevated or side-effecting operations appear here with exact scope, target, and risk before execution.
        </p>
      </div>
    {/if}
  </div>
</div>
