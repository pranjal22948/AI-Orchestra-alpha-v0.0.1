<script lang="ts">
  import { onMount } from 'svelte';
  import {
    OctagonX,
    ShieldCheck,
    Lock,
    FileCheck2,
    AlertTriangle,
    RefreshCw,
    KeyRound,
    ShieldAlert,
    CheckCircle2,
    XCircle
  } from 'lucide-svelte';
  import {
    emergencyStop,
    getAuditLog,
    getSentinelDiagnostics,
    type AuditEntry
  } from '../lib/services/backend';
  import {
    BrowserVaultFallback,
    buildIsolationMatrix,
    isTauriRuntime,
    listShieldApprovals,
    requestShieldApproval,
    resolveShieldApproval,
    revokeShieldApproval,
    triggerShieldEmergencyStop,
    vaultIssueLease,
    vaultListHandles,
    vaultRevokeLease,
    vaultVerifyLease,
    type SentinelDiagnosticsExtended,
    type ShieldApprovalItem,
    type VaultHandleMeta,
    type VaultLeaseRecord
  } from '../lib/types/security';
  import { appStore } from '../lib/stores/app.svelte';

  let activeTab = $state<'overview' | 'sentinel' | 'vault' | 'policies' | 'audit' | 'approvals'>('overview');
  let auditEntries = $state<AuditEntry[]>([]);
  let sentinel = $state<SentinelDiagnosticsExtended | null>(null);
  let loadingAudit = $state(false);

  // Synthetic Vault: uses trusted Rust Tauri IPC when available, with graceful browser-preview fallback.
  const browserVault = new BrowserVaultFallback();
  let vaultSource = $state<'tauri' | 'browser-preview'>('browser-preview');
  let vaultHandles = $state<VaultHandleMeta[]>(browserVault.listHandles());
  let activeLeases = $state<VaultLeaseRecord[]>([]);
  let leaseSessionId = $state('ses-local-1');
  let leaseOperation = $state('chat.infer');
  let verifySessionId = $state('ses-local-1');
  let verifyOperation = $state('chat.infer');
  let vaultLog = $state<string>(
    'No leases issued yet. All handles are synthetic references (cred://synthetic/...).'
  );

  // Interactive Shield Approval Preview Queue (default-deny).
  let shieldApprovals = $state<ShieldApprovalItem[]>([]);
  let emergencyStopped = $state(false);
  let approvalError = $state<string | null>(null);

  let isolationMatrix = $derived(sentinel ? buildIsolationMatrix(sentinel) : []);
  let pendingCount = $derived(
    shieldApprovals.filter((a) => a.status === 'pending').length +
      appStore.approvals.filter((a) => a.status === 'pending').length
  );

  async function refreshVault() {
    try {
      const res = await vaultListHandles(browserVault);
      vaultSource = res.source;
      vaultHandles = res.handles;
      activeLeases = res.leases.slice(0, 8);
    } catch {
      vaultSource = 'browser-preview';
      vaultHandles = browserVault.listHandles();
    }
  }

  async function issueSyntheticLease(handle: string, scope: string) {
    try {
      const res = await vaultIssueLease(
        browserVault,
        handle,
        scope,
        leaseSessionId,
        leaseOperation,
        60
      );
      vaultSource = res.source;
      activeLeases = [res.lease, ...activeLeases.filter((l) => l.lease_id !== res.lease.lease_id)].slice(0, 8);
      verifySessionId = res.lease.session_id;
      verifyOperation = res.lease.operation;
      vaultLog = `Issued 60s scoped lease ${res.lease.lease_id} for ${handle} (session=${res.lease.session_id}, op=${res.lease.operation}, nonce=${res.lease.nonce}).`;
    } catch (e) {
      vaultLog = `Lease issuance rejected: ${e instanceof Error ? e.message : String(e)}`;
    }
  }

  async function testLeaseUse(lease: VaultLeaseRecord) {
    const res = await vaultVerifyLease(
      browserVault,
      lease.lease_id,
      lease.scope,
      verifySessionId,
      verifyOperation,
      lease.nonce
    );
    if (res.ok) {
      activeLeases = activeLeases.map((l) =>
        l.lease_id === lease.lease_id ? { ...l, used: true } : l
      );
      vaultLog = `Authorized single-use nonce for ${lease.lease_id} (${lease.scope}, session=${verifySessionId}, op=${verifyOperation}). A second attempt will trigger replay protection.`;
    } else {
      vaultLog = `Rejected ${lease.lease_id}: ${res.reason}.`;
    }
  }

  async function revokeSyntheticLease(leaseId: string) {
    try {
      await vaultRevokeLease(browserVault, leaseId);
      activeLeases = activeLeases.map((l) => (l.lease_id === leaseId ? { ...l, revoked: true } : l));
      vaultLog = `Revoked lease ${leaseId}. Subsequent use is denied.`;
    } catch (e) {
      vaultLog = `Revoke failed: ${e instanceof Error ? e.message : String(e)}`;
    }
  }

  async function refreshSentinel() {
    try {
      sentinel = (await getSentinelDiagnostics()) as SentinelDiagnosticsExtended;
    } catch {
      sentinel = null;
    }
  }

  async function refreshApprovals() {
    approvalError = null;
    try {
      const res = await listShieldApprovals();
      emergencyStopped = res.emergencyStopped;
      if (isTauriRuntime() || res.records.length > 0) {
        shieldApprovals = res.records;
      }
    } catch (e) {
      approvalError = `Failed to load Shield approvals: ${e instanceof Error ? e.message : String(e)}`;
    }
  }

  async function createPreviewApproval() {
    approvalError = null;
    try {
      const item = await requestShieldApproval(
        'fs.write',
        'workspace/notes/summary.md',
        'forge:write',
        'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
        true
      );
      shieldApprovals = [item, ...shieldApprovals.filter((x) => x.approval_id !== item.approval_id)].slice(0, 12);
    } catch (e) {
      approvalError = `Approval request rejected: ${e instanceof Error ? e.message : String(e)}`;
    }
  }

  async function decideApproval(id: string, decision: 'approve' | 'deny') {
    approvalError = null;
    try {
      const res = await resolveShieldApproval(id, decision);
      shieldApprovals = shieldApprovals.map((item) =>
        item.approval_id === id
          ? {
              ...item,
              status: res.status,
              approver_id: 'human-operator',
              reason: decision === 'approve' ? 'Explicitly approved by operator' : 'Denied by default-deny operator review'
            }
          : item
      );
    } catch (e) {
      approvalError = `Approval resolution failed: ${e instanceof Error ? e.message : String(e)}`;
    }
  }

  async function revokeApprovalItem(id: string) {
    approvalError = null;
    try {
      await revokeShieldApproval(id, 'Revoked by operator');
      shieldApprovals = shieldApprovals.map((item) =>
        item.approval_id === id
          ? { ...item, status: 'revoked', reason: 'Revoked by operator' }
          : item
      );
    } catch (e) {
      approvalError = `Approval revocation failed: ${e instanceof Error ? e.message : String(e)}`;
    }
  }

  function decideStoreApproval(id: string, decision: 'approved' | 'denied') {
    const rec = appStore.approvals.find((a) => a.id === id);
    if (rec) rec.status = decision;
  }

  const policies = [
    { id: 'pol-det', scope: 'deterministic_zero_llm', effect: 'allow', note: 'Bounded arithmetic; 512 MiB OOM floor' },
    { id: 'pol-local', scope: 'ollama:loopback', effect: 'allow', note: 'Loopback-only Ollama with Shield audit logging' },
    { id: 'pol-forge', scope: 'fs.write (rel_path + sha256)', effect: 'ask', note: 'Requires single-use human approval bound to exact path and content digest' },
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
    void refreshVault();
    void refreshApprovals();
  });

  async function triggerStop() {
    approvalError = null;
    try {
      const stopRes = await triggerShieldEmergencyStop('user_emergency_stop');
      emergencyStopped = Boolean(stopRes.emergency_stopped);
      await emergencyStop();
      if (isTauriRuntime()) {
        await refreshApprovals();
      } else {
        shieldApprovals = shieldApprovals.map((a) =>
          a.status === 'pending' || a.status === 'approved'
            ? { ...a, status: 'revoked', reason: 'Emergency Stop activated' }
            : a
        );
      }
      appStore.busy = false;
      appStore.statusText = 'Emergency Stop';
      void refreshAudit();
    } catch (e) {
      approvalError = `Emergency Stop error: ${e instanceof Error ? e.message : String(e)}`;
    }
  }
</script>

<div class="flex-1 overflow-y-auto p-6">
  <div class="max-w-[1100px] mx-auto space-y-5">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div>
        <h1 class="text-[22px] font-semibold">Security & Trust Center</h1>
        <p class="text-[13.5px] text-[var(--text-secondary)]">
          Shield authorization, honest isolation boundaries, synthetic Vault leases, and live audit records.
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

    {#if approvalError}
      <div
        data-testid="shield-error-banner"
        class="p-3 rounded-xl border border-[var(--error)]/60 bg-[var(--surface)] text-[12.5px] text-[var(--error)] mono"
      >
        {approvalError}
      </div>
    {/if}

    <div class="flex flex-wrap gap-1 border-b border-[var(--border)]">
      {#each [['overview', 'Overview'], ['sentinel', 'Sentinel & Isolation'], ['vault', 'Synthetic Vault'], ['policies', 'Policy Rules'], ['audit', 'Audit Log'], ['approvals', 'Pending Approvals']] as [id, label]}
        <button
          type="button"
          data-testid={`security-tab-${id}`}
          onclick={() => {
            activeTab = id as typeof activeTab;
            if (id === 'audit') void refreshAudit();
            if (id === 'sentinel') void refreshSentinel();
            if (id === 'vault') void refreshVault();
            if (id === 'approvals') void refreshApprovals();
          }}
          class="px-3.5 h-9 text-[13px] font-medium border-b-2 transition-colors cursor-pointer {activeTab === id
            ? 'border-[var(--accent)] text-[var(--text)]'
            : 'border-transparent text-[var(--text-secondary)] hover:text-[var(--text)]'}"
        >
          {label}
          {#if id === 'audit'}
            <span class="ml-1 mono text-[11px] text-[var(--text-muted)]">({auditEntries.length})</span>
          {:else if id === 'approvals'}
            <span class="ml-1 mono text-[11px] text-[var(--text-muted)]">({pendingCount})</span>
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
          No raw secrets or credentials are exposed to frontend state, Vault handles, or models.
        </p>
      </div>

      <div class="grid grid-cols-1 md:grid-cols-3 gap-3">
        <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
          <div class="flex items-center gap-2 text-[13.5px] font-medium mb-1">
            <ShieldCheck class="w-4 h-4 text-[var(--success)]" />
            Default-Deny Policy
          </div>
          <div class="text-[12.5px] text-[var(--text-secondary)]">
            Ordered allow / ask / deny rules with single-use scoped approvals enforced in Rust <span class="mono">orchestra-core</span>.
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
            Synthetic Vault & Isolation
          </div>
          <div class="text-[12.5px] text-[var(--text-secondary)]">
            Opaque <span class="mono">cred://synthetic/...</span> leases bound to session & operation; real OS keychains stay untouched.
          </div>
        </div>
      </div>
    {:else if activeTab === 'sentinel'}
      <div class="space-y-4">
        <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-3">
          <div class="flex items-center justify-between">
            <div class="flex items-center gap-2 text-[14px] font-semibold">
              <ShieldAlert class="w-4 h-4 text-[var(--accent)]" />
              Sentinel Read-Only Diagnostics & Execution-Path Isolation Matrix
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
              <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)]" data-testid="sentinel-strict-mode">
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
                <div class="text-[var(--text)] mt-0.5">podman: {sentinel.podmanInstalled ? 'detected (unused)' : 'absent'}</div>
              </div>
              <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)]">
                <div class="text-[var(--text-muted)]">Polkit / Audit Chain</div>
                <div class="text-[var(--text)] mt-0.5">pkexec: {sentinel.polkitPresent ? 'present (unused)' : 'absent'} · audit: {sentinel.auditChainPresent ? 'active' : 'empty'}</div>
              </div>
            </div>

            <div class="rounded-lg border border-[var(--border)] overflow-hidden">
              <table class="w-full text-[12px]" data-testid="sentinel-isolation-matrix">
                <thead class="bg-[var(--elevated)] text-[var(--text-muted)] text-[11px] uppercase tracking-wider">
                  <tr>
                    <th class="text-left px-3 py-2">Layer</th>
                    <th class="text-left px-3 py-2">State</th>
                    <th class="text-left px-3 py-2">Enforcement</th>
                    <th class="text-left px-3 py-2">Honest Boundary</th>
                  </tr>
                </thead>
                <tbody class="divide-y divide-[var(--border)]">
                  {#each isolationMatrix as row}
                    <tr>
                      <td class="px-3 py-2 font-medium text-[var(--text)]">{row.layer}</td>
                      <td class="px-3 py-2 mono text-[11.5px] text-[var(--text-secondary)]">{row.state}</td>
                      <td class="px-3 py-2 mono text-[11px]">
                        <span class="px-2 py-0.5 rounded bg-[var(--elevated)] {row.enforced ? 'text-[var(--success)]' : 'text-[var(--warning)]'}">
                          {row.enforced ? 'enforced' : 'not enforced'}
                        </span>
                      </td>
                      <td class="px-3 py-2 text-[var(--text-secondary)]">{row.note}</td>
                    </tr>
                  {/each}
                </tbody>
              </table>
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
          <div class="flex flex-wrap items-center justify-between gap-2">
            <div class="flex items-center gap-2 text-[14px] font-semibold">
              <KeyRound class="w-4 h-4 text-[var(--accent)]" />
              Synthetic Vault Lease Broker (Zero Raw Secrets)
            </div>
            <span class="mono text-[11px] px-2.5 py-0.5 rounded-full border border-[var(--border)] bg-[var(--bg)] text-[var(--text-secondary)]">
              backend: {vaultSource === 'tauri' ? 'Rust Vault IPC ($ORCHESTRA_DATA_ROOT/Vault)' : 'Browser Preview Fallback'}
            </span>
          </div>
          <p class="text-[12.5px] text-[var(--text-secondary)]">
            Issues opaque <span class="mono">cred://synthetic/...</span> handles with TTL expiration, explicit revocation, <span class="mono">session_id</span> + <span class="mono">operation</span> binding, and single-use nonce replay rejection. Real user credentials and OS keychains are never touched.
          </p>

          <div class="grid grid-cols-1 sm:grid-cols-2 gap-2.5 text-[12px]">
            <label class="space-y-1">
              <span class="text-[var(--text-muted)] mono text-[11px]">Issue Session Binding (session_id)</span>
              <input
                type="text"
                bind:value={leaseSessionId}
                data-testid="vault-session-input"
                class="w-full h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[12px] text-[var(--text)]"
              />
            </label>
            <label class="space-y-1">
              <span class="text-[var(--text-muted)] mono text-[11px]">Issue Operation Binding (operation)</span>
              <input
                type="text"
                bind:value={leaseOperation}
                data-testid="vault-operation-input"
                class="w-full h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[12px] text-[var(--text)]"
              />
            </label>
          </div>

          <div class="grid grid-cols-1 md:grid-cols-2 gap-2.5">
            {#each vaultHandles as h}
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

          <div class="grid grid-cols-1 sm:grid-cols-2 gap-2.5 text-[12px]">
            <label class="space-y-1">
              <span class="text-[var(--text-muted)] mono text-[11px]">Verify Against Session</span>
              <input
                type="text"
                bind:value={verifySessionId}
                class="w-full h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[12px] text-[var(--text)]"
              />
            </label>
            <label class="space-y-1">
              <span class="text-[var(--text-muted)] mono text-[11px]">Verify Against Operation</span>
              <input
                type="text"
                bind:value={verifyOperation}
                class="w-full h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[12px] text-[var(--text)]"
              />
            </label>
          </div>

          <div class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[11.5px] text-[var(--text-secondary)]" data-testid="vault-status-log">
            {vaultLog}
          </div>
          {#if activeLeases.length > 0}
            <div class="space-y-1.5">
              {#each activeLeases as l}
                <div class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] flex flex-wrap items-center justify-between gap-2 mono text-[11px]">
                  <div>
                    <span class="text-[var(--text)]">{l.lease_id}</span>
                    <span class="text-[var(--text-muted)]">
                      · {l.scope} · ses={l.session_id} · op={l.operation} · {l.revoked ? 'REVOKED' : l.used ? 'CONSUMED' : 'active'}
                    </span>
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
                      onclick={() => revokeSyntheticLease(l.lease_id)}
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
      <div class="space-y-4">
        <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] flex flex-wrap items-center justify-between gap-3">
          <div>
            <div class="text-[14px] font-semibold">Shield Scoped Approval Preview Queue (Default-Deny)</div>
            <p class="text-[12.5px] text-[var(--text-secondary)]">
              Every side-effecting request displays exact action, target resource, scope, duration, risk, and reversibility before execution.
              {emergencyStopped ? ' · EMERGENCY STOP ACTIVE' : ''}
            </p>
          </div>
          <div class="flex items-center gap-2">
            <button
              type="button"
              onclick={refreshApprovals}
              class="h-8 px-3 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12px] cursor-pointer"
            >
              Refresh
            </button>
            <button
              type="button"
              data-testid="shield-preview-approval-btn"
              onclick={createPreviewApproval}
              class="h-8 px-3 rounded-lg border border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--accent)] text-[12px] cursor-pointer"
            >
              Preview Sample Request
            </button>
          </div>
        </div>

        {#if shieldApprovals.length === 0 && appStore.approvals.length === 0}
          <div class="p-6 rounded-xl border border-[var(--border)] bg-[var(--surface)] text-center space-y-1.5">
            <div class="text-[14px] font-medium text-[var(--text)]">No pending approvals (default-deny active)</div>
            <p class="text-[12.5px] text-[var(--text-secondary)]">
              Elevated or Forge write operations appear here with exact scope, SHA-256 digest binding, duration, risk, and reversibility.
            </p>
          </div>
        {:else}
          <div class="space-y-2.5" data-testid="shield-approval-queue">
            {#each shieldApprovals as item}
              <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-2">
                <div class="flex flex-wrap items-center justify-between gap-2">
                  <div class="flex items-center gap-2 mono text-[12px]">
                    <span class="font-semibold text-[var(--text)]">{item.action}</span>
                    <span class="px-2 py-0.5 rounded bg-[var(--elevated)] text-[11px] {item.risk === 'high' || item.risk === 'critical' ? 'text-[var(--error)]' : item.risk === 'medium' ? 'text-[var(--warning)]' : 'text-[var(--success)]'}">
                      risk: {item.risk}
                    </span>
                    <span class="px-2 py-0.5 rounded bg-[var(--elevated)] text-[11px] text-[var(--text-secondary)]">
                      {item.reversible ? 'reversible' : 'irreversible (no rollback guarantee)'}
                    </span>
                    <span class="px-2 py-0.5 rounded bg-[var(--elevated)] text-[11px] text-[var(--accent)]">
                      {item.status}
                    </span>
                  </div>
                  {#if item.status === 'pending'}
                    <div class="flex items-center gap-1.5">
                      <button
                        type="button"
                        onclick={() => decideApproval(item.approval_id, 'approve')}
                        class="h-7 px-2.5 rounded border border-[var(--success)]/60 text-[var(--success)] hover:bg-[var(--elevated)] text-[11.5px] flex items-center gap-1 cursor-pointer"
                      >
                        <CheckCircle2 class="w-3.5 h-3.5" />
                        Approve
                      </button>
                      <button
                        type="button"
                        onclick={() => decideApproval(item.approval_id, 'deny')}
                        class="h-7 px-2.5 rounded border border-[var(--error)]/60 text-[var(--error)] hover:bg-[var(--elevated)] text-[11.5px] flex items-center gap-1 cursor-pointer"
                      >
                        <XCircle class="w-3.5 h-3.5" />
                        Deny
                      </button>
                    </div>
                  {:else if item.status === 'approved'}
                    <button
                      type="button"
                      onclick={() => revokeApprovalItem(item.approval_id)}
                      class="h-7 px-2.5 rounded border border-[var(--error)]/60 text-[var(--error)] hover:bg-[var(--elevated)] text-[11.5px] cursor-pointer"
                    >
                      Revoke
                    </button>
                  {/if}
                </div>
                <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-2 text-[11.5px] mono text-[var(--text-secondary)]">
                  <div>resource: <span class="text-[var(--text)]">{item.resource}</span></div>
                  <div>scope: <span class="text-[var(--text)]">{item.scope}</span></div>
                  <div>duration: <span class="text-[var(--text)]">{Math.max(0, item.expires_at_unix - item.created_at_unix)}s</span></div>
                  <div>id: <span class="text-[var(--text)]">{item.approval_id}</span></div>
                </div>
                {#if item.content_sha256}
                  <div class="mono text-[11px] text-[var(--text-muted)] truncate">
                    sha256 binding: {item.content_sha256}
                  </div>
                {/if}
                {#if item.reason}
                  <div class="text-[12px] text-[var(--text-secondary)]">note: {item.reason}</div>
                {/if}
              </div>
            {/each}

            {#each appStore.approvals as ap}
              <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-2">
                <div class="flex flex-wrap items-center justify-between gap-2">
                  <div class="mono text-[12px]">
                    <span class="font-semibold text-[var(--text)]">{ap.action}</span>
                    <span class="ml-2 text-[var(--warning)]">risk: {ap.risk}</span>
                    <span class="ml-2 text-[var(--accent)]">[{ap.status}]</span>
                  </div>
                  {#if ap.status === 'pending'}
                    <div class="flex items-center gap-1.5">
                      <button
                        type="button"
                        onclick={() => decideStoreApproval(ap.id, 'approved')}
                        class="h-7 px-2.5 rounded border border-[var(--success)]/60 text-[var(--success)] text-[11.5px] cursor-pointer"
                      >
                        Approve
                      </button>
                      <button
                        type="button"
                        onclick={() => decideStoreApproval(ap.id, 'denied')}
                        class="h-7 px-2.5 rounded border border-[var(--error)]/60 text-[var(--error)] text-[11.5px] cursor-pointer"
                      >
                        Deny
                      </button>
                    </div>
                  {/if}
                </div>
                <div class="mono text-[11.5px] text-[var(--text-secondary)]">
                  target: {ap.target} · scope: {ap.scope} · duration: {ap.duration}
                </div>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    {/if}
  </div>
</div>
