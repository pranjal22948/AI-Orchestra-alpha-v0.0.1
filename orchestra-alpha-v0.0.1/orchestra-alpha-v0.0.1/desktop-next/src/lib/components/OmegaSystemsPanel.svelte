<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Omega Systems Command Panel (V7): Live Tauri IPC controls for Governor & Mission Admission,
     Wasmtime 40.0.4 General-Purpose Code Mode, Multi-Source Technology Scout (GitHub/HF/arXiv),
     and Cryptographic Personal Orchestra Cloud. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import {
    omegaCloudPair,
    omegaCloudRevoke,
    omegaCloudStatus,
    omegaCloudVerifySession,
    omegaCodeModeRun,
    omegaCodeModeWorkflow,
    omegaGovernorAdmit,
    omegaGovernorGet,
    omegaGovernorSet,
    omegaScoutArxiv,
    omegaScoutGithub,
    omegaScoutHuggingface,
    omegaToolSelect,
    omegaToolStats,
    omegaToolValidate,
    type OmegaCloudStatus,
    type PersistedGovernorConfig,
  } from '../services/backend';

  type OmegaTab = 'governor' | 'tools' | 'codemode' | 'scout' | 'cloud';
  let activeTab = $state<OmegaTab>('governor');

  // 1. Live Governor state + live mission admission test
  let govConfig = $state<PersistedGovernorConfig | null>(null);
  let govError = $state<string | null>(null);
  let govBusy = $state(false);
  let reqTier = $state('tier1_reasoning');
  let reqTokens = $state(8192);
  let reqWallMs = $state(60000);
  let reqAgents = $state(1);
  let admitObjective = $state('Refactor Rust core module');
  let admitTokens = $state(4096);
  let admitWallMs = $state(15000);
  let admitAgents = $state(1);
  let admitResult = $state<Record<string, unknown> | null>(null);

  // 2. Live Wasmtime 40.0.4 Code Mode (preset + arbitrary user-submitted JSON workflow)
  let cmScenario = $state<'authorized' | 'denied' | 'fuel-trap'>('authorized');
  let cmWorkflowJson = $state(
    JSON.stringify(
      {
        fuel_limit: 50000,
        steps: [
          {
            step_id: 'step_1_read',
            action: 'Action::"repo_read"',
            resource: 'OrchestraResource::"workspace/src"',
            tool_name: 'read_file',
            arguments: { path: 'src/main.rs' },
          },
          {
            step_id: 'step_2_wiki',
            action: 'Action::"wiki_query"',
            resource: 'OrchestraResource::"wiki/pages"',
            tool_name: 'wiki_search',
            arguments: { q: 'basalt' },
          },
        ],
      },
      null,
      2
    )
  );
  let cmResult = $state<Record<string, unknown> | null>(null);
  let cmError = $state<string | null>(null);
  let cmBusy = $state(false);

  // 3. Live Multi-Source Technology Scout (GitHub, Hugging Face, arXiv)
  let scoutSource = $state<'github' | 'huggingface' | 'arxiv'>('github');
  let scoutQuery = $state('kepano/defuddle');
  let scoutResult = $state<Record<string, unknown> | null>(null);
  let scoutError = $state<string | null>(null);
  let scoutBusy = $state(false);

  // 4. Live Personal Orchestra Cloud (cryptographic challenge-response + active session revocation)
  let cloud = $state<OmegaCloudStatus | null>(null);
  let cloudError = $state<string | null>(null);
  let cloudBusy = $state(false);
  let pairDeviceId = $state('pixel10-frankel');
  let pairDisplayName = $state('Google Pixel 10');
  let sessionCheckId = $state('');
  let sessionCheckResult = $state<Record<string, unknown> | null>(null);

  // 5. Live V13 Nexus Tool Intelligence (Semantic selection, schema validation/coercion, reliability stats)
  let toolIntent = $state('Read src/tool_compiler.rs lines 1 to 60');
  let toolRawCall = $state('{"tool": "fs_read_file", "arguments": {"path": "src/main.rs", "start_line": "10"}}');
  let toolSelectResult = $state<Record<string, unknown> | null>(null);
  let toolValidateResult = $state<Record<string, unknown> | null>(null);
  let toolStatsResult = $state<Record<string, unknown> | null>(null);
  let toolError = $state<string | null>(null);
  let toolBusy = $state(false);

  // Explicitly labeled historical benchmark evidence (not live telemetry)
  const HISTORICAL_BENCHMARKS = [
    { mode: 'wiki_assisted_collective', passed: '4 / 4 (100%)', fails: 1, tokens: 2217, wall: '106.8 s' },
    { mode: 'static_single', passed: '3 / 4 (75%)', fails: 2, tokens: 1805, wall: '107.3 s' },
    { mode: 'structured_handoff', passed: '2 / 4 (50%)', fails: 4, tokens: 2248, wall: '127.1 s' },
    { mode: 'collective_protocol', passed: '2 / 4 (50%)', fails: 4, tokens: 2975, wall: '159.1 s' },
  ] as const;

  async function refreshGovernor() {
    govBusy = true;
    govError = null;
    try {
      const cfg = await omegaGovernorGet();
      govConfig = cfg;
      reqTier = cfg.active_tier;
      reqTokens = cfg.budget.max_cumulative_tokens;
      reqWallMs = cfg.budget.max_wall_clock_ms;
      reqAgents = cfg.budget.max_concurrent_agents;
    } catch (e) {
      govError = String(e);
    } finally {
      govBusy = false;
    }
  }

  async function applyGovernor() {
    govBusy = true;
    govError = null;
    try {
      const cfg = await omegaGovernorSet(reqTier, reqTokens, reqWallMs, reqAgents);
      govConfig = cfg;
      reqTokens = cfg.budget.max_cumulative_tokens;
      reqWallMs = cfg.budget.max_wall_clock_ms;
      reqAgents = cfg.budget.max_concurrent_agents;
    } catch (e) {
      govError = String(e);
    } finally {
      govBusy = false;
    }
  }

  async function testMissionAdmission() {
    govBusy = true;
    govError = null;
    try {
      admitResult = await omegaGovernorAdmit(admitObjective, admitTokens, admitWallMs, admitAgents);
    } catch (e) {
      govError = String(e);
    } finally {
      govBusy = false;
    }
  }

  async function runCodeMode() {
    cmBusy = true;
    cmError = null;
    try {
      cmResult = await omegaCodeModeRun(cmScenario);
    } catch (e) {
      cmError = String(e);
    } finally {
      cmBusy = false;
    }
  }

  async function runCustomWorkflow() {
    cmBusy = true;
    cmError = null;
    try {
      cmResult = await omegaCodeModeWorkflow(cmWorkflowJson);
    } catch (e) {
      cmError = String(e);
    } finally {
      cmBusy = false;
    }
  }

  async function runScout() {
    scoutBusy = true;
    scoutError = null;
    try {
      if (scoutSource === 'github') {
        scoutResult = await omegaScoutGithub(scoutQuery);
      } else if (scoutSource === 'huggingface') {
        scoutResult = await omegaScoutHuggingface(scoutQuery);
      } else {
        scoutResult = await omegaScoutArxiv(scoutQuery);
      }
    } catch (e) {
      scoutError = String(e);
    } finally {
      scoutBusy = false;
    }
  }

  async function refreshCloud() {
    cloudBusy = true;
    cloudError = null;
    try {
      cloud = await omegaCloudStatus();
    } catch (e) {
      cloudError = String(e);
    } finally {
      cloudBusy = false;
    }
  }

  async function handlePair() {
    cloudBusy = true;
    cloudError = null;
    try {
      const res = (await omegaCloudPair(pairDeviceId, pairDisplayName)) as OmegaCloudStatus & {
        issued_session?: { session_id?: string };
      };
      cloud = res;
      if (res.issued_session?.session_id) {
        sessionCheckId = res.issued_session.session_id;
      }
    } catch (e) {
      cloudError = String(e);
    } finally {
      cloudBusy = false;
    }
  }

  async function handleRevoke(deviceId: string) {
    cloudBusy = true;
    cloudError = null;
    try {
      cloud = await omegaCloudRevoke(deviceId);
    } catch (e) {
      cloudError = String(e);
    } finally {
      cloudBusy = false;
    }
  }

  async function handleVerifySession() {
    if (!sessionCheckId.trim()) return;
    cloudBusy = true;
    cloudError = null;
    try {
      sessionCheckResult = await omegaCloudVerifySession(sessionCheckId.trim());
    } catch (e) {
      cloudError = String(e);
    } finally {
      cloudBusy = false;
    }
  }

  async function runToolSelect() {
    toolBusy = true;
    toolError = null;
    try {
      toolSelectResult = await omegaToolSelect(toolIntent, 3);
      toolStatsResult = await omegaToolStats();
    } catch (e) {
      toolError = String(e);
    } finally {
      toolBusy = false;
    }
  }

  async function runToolValidate() {
    toolBusy = true;
    toolError = null;
    try {
      toolValidateResult = await omegaToolValidate(toolRawCall);
      toolStatsResult = await omegaToolStats();
    } catch (e) {
      toolError = String(e);
    } finally {
      toolBusy = false;
    }
  }

  onMount(() => {
    refreshGovernor();
    refreshCloud();
  });
</script>

<section class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-3" data-testid="omega-systems-panel">
  <div class="flex flex-wrap items-center justify-between gap-2">
    <div>
      <h2 class="text-[14.5px] font-semibold">Omega Infinity V13 Live Backend Controls</h2>
      <p class="text-[11.5px] text-[var(--text-secondary)]">
        Authoritative Rust Core IPC · V13 Nexus Tool Intelligence · Governor admission · Dynamic Wasm · Crypto Cloud
      </p>
    </div>
    <div class="flex rounded-lg border border-[var(--border)] bg-[var(--bg)] p-0.5 text-[11.5px] mono">
      {#each [['governor', 'Governor & Admission'], ['tools', 'Nexus Tools (V13)'], ['codemode', 'Wasmtime Code Mode'], ['scout', 'Tech Scout'], ['cloud', 'Orchestra Cloud']] as [id, label]}
        <button
          type="button"
          onclick={() => (activeTab = id as OmegaTab)}
          class="px-2.5 py-1 rounded-md cursor-pointer {activeTab === id ? 'bg-[var(--accent-soft)] text-[var(--accent)]' : 'text-[var(--text-secondary)]'}"
        >
          {label}
        </button>
      {/each}
    </div>
  </div>

  {#if activeTab === 'governor'}
    <div class="space-y-3">
      <div class="grid grid-cols-1 md:grid-cols-4 gap-2 mono text-[11.5px]">
        <label class="space-y-1">
          <span class="text-[var(--text-muted)]">Tier</span>
          <select bind:value={reqTier} class="w-full px-2 py-1 rounded border border-[var(--border)] bg-[var(--bg)]">
            <option value="tier0_reflex">tier0_reflex</option>
            <option value="tier1_reasoning">tier1_reasoning</option>
            <option value="tier2_deep_mission">tier2_deep_mission</option>
            <option value="tier3_omega_research">tier3_omega_research</option>
          </select>
        </label>
        <label class="space-y-1">
          <span class="text-[var(--text-muted)]">Max Tokens</span>
          <input type="number" bind:value={reqTokens} class="w-full px-2 py-1 rounded border border-[var(--border)] bg-[var(--bg)]" />
        </label>
        <label class="space-y-1">
          <span class="text-[var(--text-muted)]">Max Wall (ms)</span>
          <input type="number" bind:value={reqWallMs} class="w-full px-2 py-1 rounded border border-[var(--border)] bg-[var(--bg)]" />
        </label>
        <label class="space-y-1">
          <span class="text-[var(--text-muted)]">Max Agents</span>
          <input type="number" bind:value={reqAgents} class="w-full px-2 py-1 rounded border border-[var(--border)] bg-[var(--bg)]" />
        </label>
      </div>
      <div class="flex flex-wrap items-center gap-2">
        <button type="button" disabled={govBusy} onclick={applyGovernor} class="px-3 py-1 rounded-lg bg-[var(--accent)] text-white text-[12px] cursor-pointer">
          {govBusy ? 'Applying...' : 'Persist & Enforce in Rust Core'}
        </button>
        <button type="button" disabled={govBusy} onclick={refreshGovernor} class="px-3 py-1 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[12px] cursor-pointer">
          Reload from Disk
        </button>
        <button type="button" disabled={govBusy} onclick={testMissionAdmission} class="px-3 py-1 rounded-lg border border-[var(--accent)] text-[var(--accent)] text-[12px] cursor-pointer">
          Test Live Mission Admission ({admitTokens} tok)
        </button>
      </div>
      {#if govError}
        <div class="p-2 rounded border border-[var(--border)] bg-[var(--bg)] mono text-[11px] text-[var(--warning)]">{govError}</div>
      {:else if govConfig}
        <div class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[11px] space-y-1">
          <div>Authoritative Backend State: <span class="text-[var(--success)]">{govConfig.active_tier}</span> (clamped_by_backend: {String(govConfig.clamped_by_backend)})</div>
          <div>tokens={govConfig.budget.max_cumulative_tokens} · wall={govConfig.budget.max_wall_clock_ms}ms · agents={govConfig.budget.max_concurrent_agents} · min_ram={govConfig.budget.min_available_ram_mb} MiB</div>
        </div>
      {/if}
      {#if admitResult}
        <div class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[11px]">
          Admission Decision: <span class={admitResult.admitted ? 'text-[var(--success)]' : 'text-[var(--warning)]'}>{admitResult.admitted ? 'ADMITTED' : 'REJECTED'}</span> ({String(admitResult.reason_code)}) — {String(admitResult.reason)}
        </div>
      {/if}
      <div class="pt-2 border-t border-[var(--border)] space-y-1">
        <div class="mono text-[10.5px] text-[var(--text-muted)]">Historical Evidence Only — 4-Task qwen2.5-coder:3b Benchmark (not live telemetry):</div>
        <div class="grid grid-cols-2 md:grid-cols-4 gap-1.5 mono text-[10.5px]">
          {#each HISTORICAL_BENCHMARKS as row}
            <div class="p-2 rounded border border-[var(--border)] bg-[var(--bg)]">
              <div class="text-[var(--text)] truncate">{row.mode}</div>
              <div class="text-[var(--success)]">{row.passed} · {row.wall}</div>
            </div>
          {/each}
        </div>
      </div>
    </div>
  {:else if activeTab === 'codemode'}
    <div class="space-y-2.5">
      <div class="flex flex-wrap items-center gap-2 mono text-[12px]">
        <select bind:value={cmScenario} class="px-2.5 py-1 rounded border border-[var(--border)] bg-[var(--bg)]">
          <option value="authorized">authorized (2 Cedar-permitted Wasm callbacks)</option>
          <option value="denied">denied (inner vault callback blocked by Cedar)</option>
          <option value="fuel-trap">fuel-trap (infinite Wasm loop trapped by fuel)</option>
        </select>
        <button type="button" disabled={cmBusy} onclick={runCodeMode} class="px-3 py-1 rounded-lg bg-[var(--accent)] text-white cursor-pointer">
          {cmBusy ? 'Executing...' : 'Run Preset'}
        </button>
        <button type="button" disabled={cmBusy} onclick={runCustomWorkflow} class="px-3 py-1 rounded-lg border border-[var(--accent)] text-[var(--accent)] cursor-pointer">
          Synthesize & Run Custom Workflow
        </button>
      </div>
      <textarea
        bind:value={cmWorkflowJson}
        rows="6"
        class="w-full p-2 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[11px]"
      ></textarea>
      {#if cmError}
        <div class="p-2 rounded border border-[var(--border)] bg-[var(--bg)] mono text-[11px] text-[var(--warning)]">{cmError}</div>
      {/if}
      {#if cmResult}
        <pre class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[11px] overflow-x-auto max-h-48">{JSON.stringify(cmResult, null, 2)}</pre>
      {/if}
    </div>
  {:else if activeTab === 'tools'}
    <div class="space-y-2.5 mono text-[11.5px]">
      <div class="flex flex-wrap items-center gap-2">
        <input type="text" bind:value={toolIntent} placeholder="User intent for semantic tool selection" class="flex-1 min-w-[220px] px-2.5 py-1 rounded border border-[var(--border)] bg-[var(--bg)]" />
        <button type="button" disabled={toolBusy} onclick={runToolSelect} class="px-3 py-1 rounded-lg bg-[var(--accent)] text-white cursor-pointer">
          {toolBusy ? 'Selecting...' : 'Select Top-K Tools'}
        </button>
      </div>
      <div class="flex flex-wrap items-center gap-2">
        <input type="text" bind:value={toolRawCall} placeholder="Raw JSON tool call to validate & repair" class="flex-1 min-w-[220px] px-2.5 py-1 rounded border border-[var(--border)] bg-[var(--bg)]" />
        <button type="button" disabled={toolBusy} onclick={runToolValidate} class="px-3 py-1 rounded-lg border border-[var(--accent)] text-[var(--accent)] cursor-pointer">
          Validate & Coerce Call
        </button>
      </div>
      {#if toolError}
        <div class="p-2 rounded border border-[var(--border)] bg-[var(--bg)] text-[var(--warning)]">{toolError}</div>
      {/if}
      {#if toolSelectResult}
        <pre class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[11px] overflow-x-auto max-h-48">{JSON.stringify(toolSelectResult, null, 2)}</pre>
      {/if}
      {#if toolValidateResult}
        <pre class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[11px] overflow-x-auto max-h-48">{JSON.stringify(toolValidateResult, null, 2)}</pre>
      {/if}
      {#if toolStatsResult}
        <pre class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[11px] overflow-x-auto max-h-40">{JSON.stringify(toolStatsResult, null, 2)}</pre>
      {/if}
    </div>
  {:else if activeTab === 'scout'}
    <div class="space-y-2.5">
      <div class="flex flex-wrap items-center gap-2 mono text-[12px]">
        <select bind:value={scoutSource} class="px-2 py-1 rounded border border-[var(--border)] bg-[var(--bg)]">
          <option value="github">GitHub (owner/repo)</option>
          <option value="huggingface">Hugging Face (org/model)</option>
          <option value="arxiv">arXiv (paper id)</option>
        </select>
        <input type="text" bind:value={scoutQuery} placeholder="owner/repo or org/model or 2402.01234" class="flex-1 min-w-[200px] px-2.5 py-1 rounded border border-[var(--border)] bg-[var(--bg)]" />
        <button type="button" disabled={scoutBusy} onclick={runScout} class="px-3 py-1 rounded-lg bg-[var(--accent)] text-white cursor-pointer">
          {scoutBusy ? 'Scouting (DNS-pinned)...' : 'Run Live Scout'}
        </button>
      </div>
      {#if scoutError}
        <div class="p-2 rounded border border-[var(--border)] bg-[var(--bg)] mono text-[11px] text-[var(--warning)]">{scoutError}</div>
      {/if}
      {#if scoutResult}
        <pre class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[11px] overflow-x-auto max-h-56">{JSON.stringify(scoutResult, null, 2)}</pre>
      {/if}
    </div>
  {:else}
    <div class="space-y-2.5 mono text-[11.5px]">
      <div class="flex flex-wrap items-center gap-2">
        <input type="text" bind:value={pairDeviceId} placeholder="device-id" class="px-2 py-1 rounded border border-[var(--border)] bg-[var(--bg)]" />
        <input type="text" bind:value={pairDisplayName} placeholder="Display Name" class="px-2 py-1 rounded border border-[var(--border)] bg-[var(--bg)]" />
        <button type="button" disabled={cloudBusy} onclick={handlePair} class="px-3 py-1 rounded-lg bg-[var(--accent)] text-white cursor-pointer">
          Crypto Pair Device
        </button>
        <button type="button" disabled={cloudBusy} onclick={refreshCloud} class="px-3 py-1 rounded-lg border border-[var(--border)] bg-[var(--bg)] cursor-pointer">
          Refresh
        </button>
      </div>
      <div class="flex flex-wrap items-center gap-2">
        <input type="text" bind:value={sessionCheckId} placeholder="sess-... to verify" class="flex-1 min-w-[200px] px-2 py-1 rounded border border-[var(--border)] bg-[var(--bg)]" />
        <button type="button" disabled={cloudBusy} onclick={handleVerifySession} class="px-3 py-1 rounded-lg border border-[var(--accent)] text-[var(--accent)] cursor-pointer">
          Verify Active Session
        </button>
      </div>
      {#if sessionCheckResult}
        <div class="p-2 rounded border border-[var(--border)] bg-[var(--bg)]">
          Session Check: <span class={sessionCheckResult.valid ? 'text-[var(--success)]' : 'text-[var(--warning)]'}>{sessionCheckResult.valid ? 'VALID' : 'INVALID'}</span> ({String(sessionCheckResult.reason_code)})
        </div>
      {/if}
      {#if cloudError}
        <div class="p-2 rounded border border-[var(--border)] bg-[var(--bg)] text-[var(--warning)]">{cloudError}</div>
      {:else if cloud}
        <div class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] space-y-2">
          <div>transport={cloud.transport} · crdt={cloud.crdt} · public_ports={String(cloud.public_ports_exposed)}</div>
          <div>Paired devices ({cloud.paired_devices.length}):</div>
          {#each cloud.paired_devices as dev}
            <div class="flex items-center justify-between gap-2 p-1.5 rounded border border-[var(--border)]">
              <span>{dev.display_name} ({dev.device_id}) · {dev.revoked ? 'REVOKED' : 'ACTIVE'}</span>
              {#if !dev.revoked}
                <button type="button" onclick={() => handleRevoke(dev.device_id)} class="px-2 py-0.5 rounded bg-[var(--elevated)] text-[var(--warning)] cursor-pointer">
                  Revoke & Kill Sessions
                </button>
              {/if}
            </div>
          {/each}
          <div class="text-[var(--success)]">Allowed sync: {cloud.allowed_namespaces.join(', ')}</div>
          <div class="text-[var(--warning)]">Forbidden sync: {cloud.forbidden_namespaces.join(', ')}</div>
        </div>
      {/if}
    </div>
  {/if}
</section>
