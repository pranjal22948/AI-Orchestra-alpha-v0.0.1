<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Omega Systems Command Panel: Ultimate Harness, Universal Tools / Code Mode, Technology Scout & Personal Orchestra Cloud (Svelte 5). -->
<script lang="ts">
  type OmegaTab = 'harness' | 'tools' | 'scout' | 'cloud';
  let activeTab = $state<OmegaTab>('harness');

  const TIERS = [
    { id: 'tier0_reflex', label: 'Tier 0 — Reflex', maxTokens: 1024, maxWallMs: 8000, maxAgents: 1, minRamMb: 512 },
    { id: 'tier1_reasoning', label: 'Tier 1 — Reasoning', maxTokens: 8192, maxWallMs: 60000, maxAgents: 1, minRamMb: 1024 },
    { id: 'tier2_deep_mission', label: 'Tier 2 — Deep Mission', maxTokens: 32768, maxWallMs: 300000, maxAgents: 3, minRamMb: 2048 },
    { id: 'tier3_omega_research', label: 'Tier 3 — Omega Research', maxTokens: 96000, maxWallMs: 900000, maxAgents: 4, minRamMb: 4096 },
  ] as const;

  let selectedTierId = $state<string>('tier1_reasoning');
  let selectedTier = $derived(TIERS.find((t) => t.id === selectedTierId) ?? TIERS[1]);

  const BENCHMARK_ROWS = [
    { mode: 'wiki_assisted_collective', passed: '4 / 4 (100%)', fails: 1, tokens: 2217, wall: '106.8 s' },
    { mode: 'static_single', passed: '3 / 4 (75%)', fails: 2, tokens: 1805, wall: '107.3 s' },
    { mode: 'structured_handoff', passed: '2 / 4 (50%)', fails: 4, tokens: 2248, wall: '127.1 s' },
    { mode: 'collective_protocol', passed: '2 / 4 (50%)', fails: 4, tokens: 2975, wall: '159.1 s' },
  ] as const;

  const TOOL_STATUS = [
    { name: 'rmcp 3.17.1 + mcp-server-time', stage: 'operational', auth: 'Cedar + YARA-X', sandbox: 'stdio subprocess' },
    { name: 'Wasmtime 40.0.4 Code Mode', stage: 'operational', auth: 'Per-callback Cedar', sandbox: 'Fuel-metered Wasm (zero ambient caps)' },
    { name: 'Dynamic Skill Engine (YARA-X 1.15)', stage: 'operational', auth: 'Explicit review required', sandbox: 'Quarantine on YARA hit' },
    { name: 'WASI 0.2 Component WIT', stage: 'planned', auth: 'Per-callback Cedar', sandbox: 'Core Wasm verified; WIT queued' },
  ] as const;

  const SCOUT_REPOS = [
    { repo: 'kepano/obsidian-skills', commit: '43d0e1fa', license: 'MIT', status: 'integrated' },
    { repo: 'kepano/defuddle', commit: 'aabdc315', license: 'MIT', status: 'integrated' },
    { repo: 'obsidianmd/jsoncanvas', commit: 'd23f60b9', license: 'MIT', status: 'integrated' },
    { repo: 'carlosrudriguez/threadwall', commit: 'fb70da84', license: 'MIT', status: 'integrated' },
    { repo: 'Panniantong/Agent-Reach', commit: '6b0b283e', license: 'MIT', status: 'integrated' },
  ] as const;

  const ALLOWED_SYNC = [
    'user_notes',
    'conversation_metadata',
    'mission_summaries',
    'episodic_memory',
    'nonprivileged_knowledge',
  ] as const;

  const FORBIDDEN_SYNC = [
    'vault_secrets',
    'shield_policies',
    'execution_authority',
    'unapproved_instructions',
    'trusted_harness',
    'active_mission_leases',
  ] as const;
</script>

<section class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-3" data-testid="omega-systems-panel">
  <div class="flex flex-wrap items-center justify-between gap-2">
    <div>
      <h2 class="text-[14.5px] font-semibold">Omega Infinity Control Surface</h2>
      <p class="text-[11.5px] text-[var(--text-secondary)]">
        Ultimate Harness · Universal Tools &amp; Code Mode · Technology Scout · Personal Orchestra Cloud (iroh/Loro)
      </p>
    </div>
    <div class="flex rounded-lg border border-[var(--border)] bg-[var(--bg)] p-0.5 text-[11.5px] mono">
      {#each [['harness', 'Ultimate Harness'], ['tools', 'Tools & Code Mode'], ['scout', 'Tech Scout'], ['cloud', 'Orchestra Cloud']] as [id, label]}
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

  {#if activeTab === 'harness'}
    <div class="space-y-3">
      <div class="flex flex-wrap items-center gap-2">
        <label class="text-[11.5px] text-[var(--text-muted)] mono" for="governor-tier-select">Governor Tier:</label>
        <select
          id="governor-tier-select"
          bind:value={selectedTierId}
          class="px-2.5 py-1 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[12px] mono"
        >
          {#each TIERS as tier}
            <option value={tier.id}>{tier.label}</option>
          {/each}
        </select>
        <span class="mono text-[11px] text-[var(--text-secondary)]">
          max_tokens={selectedTier.maxTokens} · max_wall={selectedTier.maxWallMs / 1000}s · max_agents={selectedTier.maxAgents} · min_ram={selectedTier.minRamMb} MiB
        </span>
      </div>
      <div class="overflow-x-auto">
        <table class="w-full text-left border-collapse mono text-[11px]">
          <thead>
            <tr class="border-b border-[var(--border)] text-[var(--text-muted)]">
              <th class="py-1 pr-3">Benchmark Mode (qwen2.5-coder:3b, max 2 calls)</th>
              <th class="py-1 pr-3">Passed</th>
              <th class="py-1 pr-3">Verif Fails</th>
              <th class="py-1 pr-3">Tokens</th>
              <th class="py-1">Wall</th>
            </tr>
          </thead>
          <tbody>
            {#each BENCHMARK_ROWS as row}
              <tr class="border-b border-[var(--border)]/50">
                <td class="py-1 pr-3 text-[var(--text)]">{row.mode}</td>
                <td class="py-1 pr-3 text-[var(--success)]">{row.passed}</td>
                <td class="py-1 pr-3">{row.fails}</td>
                <td class="py-1 pr-3">{row.tokens}</td>
                <td class="py-1">{row.wall}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </div>
  {:else if activeTab === 'tools'}
    <div class="space-y-2 mono text-[11.5px]">
      {#each TOOL_STATUS as tool}
        <div class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] flex flex-wrap items-center justify-between gap-2">
          <div>
            <span class="text-[var(--text)] font-medium">{tool.name}</span>
            <span class="text-[var(--text-muted)]"> · {tool.sandbox}</span>
          </div>
          <div class="flex items-center gap-2">
            <span class="text-[var(--text-secondary)]">{tool.auth}</span>
            <span class="px-2 py-0.5 rounded bg-[var(--elevated)] {tool.stage === 'operational' ? 'text-[var(--success)]' : 'text-[var(--warning)]'}">
              {tool.stage}
            </span>
          </div>
        </div>
      {/each}
    </div>
  {:else if activeTab === 'scout'}
    <div class="space-y-2 mono text-[11.5px]">
      {#each SCOUT_REPOS as item}
        <div class="p-2 rounded-lg border border-[var(--border)] bg-[var(--bg)] flex flex-wrap items-center justify-between gap-2">
          <span class="text-[var(--text)]">{item.repo} <span class="text-[var(--text-muted)]">@{item.commit}</span></span>
          <div class="flex items-center gap-2">
            <span class="text-[var(--success)]">{item.license}</span>
            <span class="px-2 py-0.5 rounded bg-[var(--elevated)] text-[var(--accent)]">{item.status}</span>
          </div>
        </div>
      {/each}
    </div>
  {:else}
    <div class="grid grid-cols-1 md:grid-cols-2 gap-3 mono text-[11px]">
      <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)] space-y-1.5">
        <div class="font-semibold text-[var(--success)]">Allowed Loro CRDT Sync Namespaces (Ed25519 Signed)</div>
        <div class="flex flex-wrap gap-1.5">
          {#each ALLOWED_SYNC as ns}
            <span class="px-2 py-0.5 rounded bg-[var(--elevated)] text-[var(--text)]">{ns}</span>
          {/each}
        </div>
        <div class="text-[var(--text-muted)] pt-1">Transport: iroh 0.98.2 encrypted QUIC (presets::Minimal, local-first, zero public ports).</div>
      </div>
      <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)] space-y-1.5">
        <div class="font-semibold text-[var(--warning)]">Hard-Blocked Privileged Namespaces (Never Synced)</div>
        <div class="flex flex-wrap gap-1.5">
          {#each FORBIDDEN_SYNC as ns}
            <span class="px-2 py-0.5 rounded bg-[var(--elevated)] text-[var(--text-secondary)]">{ns}</span>
          {/each}
        </div>
        <div class="text-[var(--text-muted)] pt-1">Replay protection: monotonic u64 sequence + atomic restart persistence + instant revocation.</div>
      </div>
    </div>
  {/if}
</section>
