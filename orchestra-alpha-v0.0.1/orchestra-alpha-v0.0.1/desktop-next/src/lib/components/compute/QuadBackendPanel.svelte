<script lang="ts">
  import { quadBackendStore } from '../../stores/quadBackend.svelte';
  import {
    buildDiscoveryFromProfile,
    QUAD_BACKEND_IDS,
    type QuadBatchRequestItem
  } from '../../utils/quad-backend-controller';
  import type {
    MeasurementProvenance,
    OpenVinoDeviceName,
    PowerPerformanceProfile,
    QuadBackendId,
    QuadWorkloadKind,
    SchedulingMode
  } from '../../types/quadBackend';

  const WORKLOAD_OPTIONS: readonly QuadWorkloadKind[] = [
    'embeddings',
    'asr',
    'vad',
    'classification',
    'ocr',
    'lightweight-llm',
    'background-intelligence',
    'secondary-inference',
    'vision',
    'primary-coding-llm',
    'large-llm',
    'complex-reasoning',
    'multimodal',
    'reflex',
    'compilation',
    'agent-orchestration',
    'tokenization',
    'model-offloading',
    'deterministic-verification'
  ];

  const POWER_PROFILES: ReadonlyArray<{ value: PowerPerformanceProfile; label: string }> = [
    { value: 'energy-efficient', label: 'Energy Efficient' },
    { value: 'balanced', label: 'Balanced' },
    { value: 'max-performance', label: 'Max Performance' }
  ];

  const DEFAULT_MIXED_BATCH: readonly QuadBatchRequestItem[] = [
    { requestId: 'req-cpu-1', workload: 'reflex' },
    { requestId: 'req-npu-1', workload: 'embeddings' },
    { requestId: 'req-igpu-1', workload: 'vision' },
    { requestId: 'req-dgpu-1', workload: 'primary-coding-llm' }
  ];

  const NPU_SATURATION_BATCH: readonly QuadBatchRequestItem[] = [
    { requestId: 'npu-1', workload: 'asr' },
    { requestId: 'npu-2', workload: 'ocr' },
    { requestId: 'npu-3', workload: 'vad' }
  ];

  let selectedWorkload = $state<QuadWorkloadKind>('embeddings');
  let ovDevice = $state<OpenVinoDeviceName>('NPU');
  let ovWorkload = $state<QuadWorkloadKind>('embeddings');
  let ovPrecision = $state<string>('int8');
  let ovSimulateRuntime = $state<boolean>(false);
  let ovSimulateNode = $state<boolean>(false);
  let ovSimulateRenderGroup = $state<boolean>(false);

  let configJsonDraft = $state<string>('');
  let showJsonPanel = $state<boolean>(false);
  let statusNotice = $state<string | null>(null);

  function provenanceClass(prov: MeasurementProvenance): string {
    if (prov === 'measured') {
      return 'bg-[var(--success)]/10 text-[var(--success)] border-[var(--success)]/30';
    }
    if (prov === 'hypothetical') {
      return 'bg-[var(--warning)]/10 text-[var(--warning)] border-[var(--warning)]/30';
    }
    return 'bg-[var(--bg)] text-[var(--text-muted)] border-[var(--border)]';
  }

  function isBackendEnabledInConfig(id: QuadBackendId): boolean {
    if (id === 'intel-cpu') return true;
    if (id === 'intel-npu') return quadBackendStore.config.npuEnabled;
    if (id === 'intel-igpu') return quadBackendStore.config.igpuEnabled;
    return quadBackendStore.config.nvidiaEnabled;
  }

  function formatMetric(value: number | null, suffix: string): string {
    return value === null ? 'N/A (null)' : `${value}${suffix}`;
  }

  function handleProfileChange(event: Event) {
    const target = event.currentTarget as HTMLSelectElement;
    quadBackendStore.selectProfile(target.value);
    const npuAvailable = quadBackendStore.selectedProfile.backends['intel-npu'].available;
    ovSimulateNode = npuAvailable;
    ovSimulateRenderGroup = npuAvailable;
    statusNotice = null;
  }

  function handleSchedulingModeChange(event: Event) {
    const target = event.currentTarget as HTMLSelectElement;
    quadBackendStore.setSchedulingMode(target.value as SchedulingMode);
  }

  function handlePowerProfileChange(event: Event) {
    const target = event.currentTarget as HTMLSelectElement;
    quadBackendStore.setPowerProfile(target.value as PowerPerformanceProfile);
  }

  function handleManualBackendChange(event: Event) {
    const target = event.currentTarget as HTMLSelectElement;
    quadBackendStore.setManualPreferredBackend(
      target.value === '' ? null : (target.value as QuadBackendId)
    );
  }

  function handleBackendToggle(id: QuadBackendId, event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    quadBackendStore.setBackendEnabled(id, target.checked);
  }

  function handleMaxConcurrentChange(id: QuadBackendId, event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    const parsed = Number.parseInt(target.value, 10);
    quadBackendStore.setBackendMaxConcurrent(id, Number.isFinite(parsed) ? parsed : 0);
  }

  function handleCpuThreadsChange(event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    const parsed = Number.parseInt(target.value, 10);
    quadBackendStore.setCpuThreads(Number.isFinite(parsed) ? parsed : 0);
  }

  function handleThermalChange(event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    const parsed = Number(target.value);
    quadBackendStore.setThermalCeilingC(Number.isFinite(parsed) ? parsed : 0);
  }

  function handleOvCacheDirChange(event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    quadBackendStore.setOvCacheDir(target.value);
  }

  function runSingleSchedule() {
    quadBackendStore.scheduleWorkload(selectedWorkload);
  }

  function runBatch(items: readonly QuadBatchRequestItem[]) {
    quadBackendStore.runConcurrentBatch(items);
  }

  function runOpenVinoCheck() {
    const discovery = ovSimulateRuntime
      ? buildDiscoveryFromProfile(quadBackendStore.selectedProfile, {
          runtimeAvailable: true,
          openvinoVersion: 'simulated-check',
          npuDeviceNodePresent: ovSimulateNode,
          npuRenderGroupAccessible: ovSimulateRenderGroup,
          devices: ovSimulateNode ? ['CPU', 'GPU', 'NPU'] : ['CPU', 'GPU'],
          provenance: quadBackendStore.selectedProfile.provenance === 'measured'
            ? 'hypothetical'
            : quadBackendStore.selectedProfile.provenance
        })
      : buildDiscoveryFromProfile(quadBackendStore.selectedProfile);
    quadBackendStore.checkOpenVinoCompatibility(ovDevice, ovWorkload, ovPrecision, discovery);
  }

  function handleExportJson() {
    configJsonDraft = quadBackendStore.exportConfig();
    showJsonPanel = true;
    statusNotice = `Exported ${quadBackendStore.snapshotBytes} / ${quadBackendStore.maxSnapshotBytes} bytes.`;
  }

  function handleImportJson() {
    const res = quadBackendStore.importConfig(configJsonDraft);
    statusNotice = res.ok
      ? `Imported profile ${res.value.selectedProfileId}.`
      : null;
  }

  function handleReset() {
    quadBackendStore.reset(true);
    configJsonDraft = '';
    statusNotice = 'Reset quad-backend lab configuration to safe defaults.';
  }
</script>

<section
  class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-4"
  data-testid="quad-backend-panel"
>
  <div class="flex flex-wrap items-start justify-between gap-3">
    <div class="space-y-1">
      <div class="flex flex-wrap items-center gap-2">
        <h2 class="text-[15px] font-semibold">Quad-Backend &amp; Intel NPU Intelligence Lab</h2>
        <span
          class="text-[10.5px] px-2 py-0.5 rounded border uppercase mono {provenanceClass(quadBackendStore.selectedProfile.provenance)}"
          data-testid="quad-profile-provenance"
        >
          {quadBackendStore.selectedProfile.provenance}
        </span>
        <span class="text-[10.5px] px-2 py-0.5 rounded border border-[var(--border)] bg-[var(--bg)] text-[var(--text-muted)] mono">
          partitioningAllowed: false
        </span>
      </div>
      <p class="text-[12px] text-[var(--text-secondary)]">
        {quadBackendStore.selectedProfile.notes}
      </p>
    </div>

    <div class="flex flex-wrap items-center gap-2">
      <select
        aria-label="System Profile"
        data-testid="quad-profile-select"
        class="px-2.5 py-1.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[12px] mono"
        value={quadBackendStore.selectedProfileId}
        onchange={handleProfileChange}
      >
        {#each quadBackendStore.profiles as profile}
          <option value={profile.id}>{profile.label}</option>
        {/each}
      </select>
      <button
        type="button"
        class="px-2.5 py-1.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] hover:border-[var(--accent)] text-[11.5px]"
        onclick={handleExportJson}
      >
        Export JSON
      </button>
      <button
        type="button"
        class="px-2.5 py-1.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] hover:border-[var(--warning)] text-[11.5px]"
        onclick={handleReset}
      >
        Reset
      </button>
    </div>
  </div>

  {#if quadBackendStore.storageWarning}
    <div
      class="p-2.5 rounded-lg border border-[var(--warning)]/40 bg-[var(--warning)]/10 text-[var(--warning)] text-[12px]"
      data-testid="quad-storage-warning"
    >
      {quadBackendStore.storageWarning}
    </div>
  {/if}

  {#if quadBackendStore.lastError}
    <div
      class="p-2.5 rounded-lg border border-[var(--error)]/40 bg-[var(--error)]/10 text-[var(--error)] text-[12px] mono"
      data-testid="quad-error-banner"
    >
      [{quadBackendStore.lastError.code}] {quadBackendStore.lastError.reason}
    </div>
  {/if}

  {#if statusNotice}
    <div class="p-2 rounded-lg border border-[var(--success)]/30 bg-[var(--success)]/10 text-[var(--success)] text-[11.5px]">
      {statusNotice}
    </div>
  {/if}

  <!-- Global Lab Configuration -->
  <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-5 gap-3 p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)]">
    <label class="space-y-1 text-[11.5px]">
      <span class="text-[var(--text-muted)] block">Scheduling Mode</span>
      <select
        class="w-full px-2 py-1 rounded border border-[var(--border)] bg-[var(--surface)] mono text-[12px]"
        value={quadBackendStore.config.schedulingMode}
        onchange={handleSchedulingModeChange}
        data-testid="quad-scheduling-mode"
      >
        <option value="auto">auto</option>
        <option value="manual">manual</option>
      </select>
    </label>

    <label class="space-y-1 text-[11.5px]">
      <span class="text-[var(--text-muted)] block">Power / Perf Profile</span>
      <select
        class="w-full px-2 py-1 rounded border border-[var(--border)] bg-[var(--surface)] mono text-[12px]"
        value={quadBackendStore.config.profile}
        onchange={handlePowerProfileChange}
        data-testid="quad-power-profile"
      >
        {#each POWER_PROFILES as p}
          <option value={p.value}>{p.label}</option>
        {/each}
      </select>
    </label>

    <label class="space-y-1 text-[11.5px]">
      <span class="text-[var(--text-muted)] block">Manual Preferred</span>
      <select
        class="w-full px-2 py-1 rounded border border-[var(--border)] bg-[var(--surface)] mono text-[12px]"
        value={quadBackendStore.config.manualPreferredBackend ?? ''}
        onchange={handleManualBackendChange}
        disabled={quadBackendStore.config.schedulingMode !== 'manual'}
      >
        <option value="">None (auto order)</option>
        {#each QUAD_BACKEND_IDS as id}
          <option value={id}>{id}</option>
        {/each}
      </select>
    </label>

    <label class="space-y-1 text-[11.5px]">
      <span class="text-[var(--text-muted)] block">CPU Threads / Thermal °C</span>
      <div class="flex gap-1.5">
        <input
          type="number"
          min="1"
          max="128"
          aria-label="CPU Threads"
          class="w-1/2 px-2 py-1 rounded border border-[var(--border)] bg-[var(--surface)] mono text-[12px]"
          value={quadBackendStore.config.cpuThreads}
          onchange={handleCpuThreadsChange}
        />
        <input
          type="number"
          min="50"
          max="105"
          aria-label="Thermal Ceiling C"
          data-testid="quad-thermal-input"
          class="w-1/2 px-2 py-1 rounded border border-[var(--border)] bg-[var(--surface)] mono text-[12px]"
          value={quadBackendStore.config.thermalCeilingC}
          onchange={handleThermalChange}
        />
      </div>
    </label>

    <label class="space-y-1 text-[11.5px]">
      <span class="text-[var(--text-muted)] block">OpenVINO Cache Dir</span>
      <input
        type="text"
        data-testid="quad-ov-cache-input"
        class="w-full px-2 py-1 rounded border border-[var(--border)] bg-[var(--surface)] mono text-[11.5px]"
        value={quadBackendStore.config.ovCacheDir}
        onchange={handleOvCacheDirChange}
      />
    </label>
  </div>

  <!-- 4 Independent Backend Cards -->
  <div class="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-4 gap-3">
    {#each QUAD_BACKEND_IDS as id}
      <div
        class="p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)] space-y-2"
        data-testid="quad-card-{id}"
      >
        <div class="flex items-start justify-between gap-2">
          <div class="min-w-0">
            <div class="mono text-[11px] text-[var(--text-muted)]">{id}</div>
            <div class="text-[12.5px] font-semibold truncate" title={quadBackendStore.selectedProfile.backends[id].label}>
              {quadBackendStore.selectedProfile.backends[id].label}
            </div>
          </div>
          <span class="text-[10px] px-1.5 py-0.5 rounded border uppercase mono shrink-0 {provenanceClass(quadBackendStore.selectedProfile.backends[id].provenance)}">
            {quadBackendStore.selectedProfile.backends[id].provenance}
          </span>
        </div>

        <div class="flex items-center justify-between text-[11.5px] pt-1 border-t border-[var(--border)]">
          <label class="flex items-center gap-1.5 cursor-pointer">
            <input
              type="checkbox"
              checked={isBackendEnabledInConfig(id)}
              disabled={id === 'intel-cpu'}
              onchange={(e) => handleBackendToggle(id, e)}
              data-testid="quad-toggle-{id}"
            />
            <span>{id === 'intel-cpu' ? 'Enabled (fallback)' : isBackendEnabledInConfig(id) ? 'Enabled' : 'Disabled'}</span>
          </label>
          <span class="mono text-[10.5px] {quadBackendStore.selectedProfile.backends[id].available ? 'text-[var(--success)]' : 'text-[var(--text-muted)]'}">
            {quadBackendStore.selectedProfile.backends[id].available ? 'available' : 'absent'}
          </span>
        </div>

        <div class="grid grid-cols-2 gap-x-2 gap-y-1 text-[11px] mono">
          <span class="text-[var(--text-muted)]">runtime:</span>
          <span class="truncate">{quadBackendStore.selectedProfile.backends[id].runtime}</span>
          <span class="text-[var(--text-muted)]">deviceNode:</span>
          <span class="truncate">{quadBackendStore.selectedProfile.backends[id].deviceNode ?? 'none'}</span>
          <span class="text-[var(--text-muted)]">memory:</span>
          <span>
            {quadBackendStore.selectedProfile.backends[id].dedicatedVramGib !== null
              ? `${quadBackendStore.selectedProfile.backends[id].dedicatedVramGib} GiB VRAM`
              : quadBackendStore.selectedProfile.backends[id].sharedSystemMemory
                ? 'shared RAM'
                : 'none'}
          </span>
          <span class="text-[var(--text-muted)]">util:</span>
          <span>{formatMetric(quadBackendStore.selectedProfile.backends[id].utilizationPct, '%')}</span>
          <span class="text-[var(--text-muted)]">power:</span>
          <span>{formatMetric(quadBackendStore.selectedProfile.backends[id].powerWatts, ' W')}</span>
          <span class="text-[var(--text-muted)]">temp:</span>
          <span>{formatMetric(quadBackendStore.selectedProfile.backends[id].temperatureC, '°C')}</span>
        </div>

        <label class="flex items-center justify-between gap-2 pt-1 border-t border-[var(--border)] text-[11px]">
          <span class="text-[var(--text-muted)]">maxConcurrent (1–8)</span>
          <input
            type="number"
            min="1"
            max="8"
            class="w-16 px-1.5 py-0.5 rounded border border-[var(--border)] bg-[var(--surface)] mono text-[11.5px]"
            value={quadBackendStore.config.maxConcurrentPerBackend[id]}
            onchange={(e) => handleMaxConcurrentChange(id, e)}
            data-testid="quad-max-concurrent-{id}"
          />
        </label>
      </div>
    {/each}
  </div>

  <!-- Interactive Scheduler, Batch Simulator, and OpenVINO Checker -->
  <div class="grid grid-cols-1 lg:grid-cols-3 gap-3">
    <!-- Single Workload Scheduler -->
    <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)] space-y-2.5">
      <h3 class="text-[13px] font-semibold">Single-Workload Router</h3>
      <div class="flex gap-2">
        <select
          class="flex-1 px-2 py-1 rounded border border-[var(--border)] bg-[var(--surface)] mono text-[11.5px]"
          bind:value={selectedWorkload}
          aria-label="Workload Kind"
        >
          {#each WORKLOAD_OPTIONS as wl}
            <option value={wl}>{wl}</option>
          {/each}
        </select>
        <button
          type="button"
          class="px-2.5 py-1 rounded border border-[var(--accent)] bg-[var(--accent)]/15 text-[var(--accent)] text-[11.5px] font-medium"
          onclick={runSingleSchedule}
          data-testid="quad-route-btn"
        >
          Route
        </button>
      </div>

      {#if quadBackendStore.lastDecision}
        <div class="p-2 rounded border border-[var(--border)] bg-[var(--surface)] mono text-[11px] space-y-1" data-testid="quad-route-result">
          <div>assigned: <span class="text-[var(--accent)] font-semibold">{quadBackendStore.lastDecision.assignedBackend}</span></div>
          <div>fallback: {quadBackendStore.lastDecision.usedFallback ? 'yes' : 'no'} · partitioningAllowed: {String(quadBackendStore.lastDecision.partitioningAllowed)}</div>
          <div>provenance: {quadBackendStore.lastDecision.provenance}</div>
          <div class="text-[var(--text-secondary)]">{quadBackendStore.lastDecision.reason}</div>
        </div>
      {:else}
        <p class="text-[11px] text-[var(--text-muted)]">
          Pick a workload to inspect backend selection and fallback behavior without single-model partitioning.
        </p>
      {/if}
    </div>

    <!-- Concurrent Batch Simulator -->
    <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)] space-y-2.5">
      <div class="flex items-center justify-between gap-2">
        <h3 class="text-[13px] font-semibold">Concurrent Batch Simulator</h3>
        <span class="mono text-[10px] text-[var(--text-muted)]">partitioningAllowed: false</span>
      </div>
      <div class="flex flex-wrap gap-1.5">
        <button
          type="button"
          class="px-2 py-1 rounded border border-[var(--border)] bg-[var(--surface)] hover:border-[var(--accent)] text-[11px]"
          onclick={() => runBatch(DEFAULT_MIXED_BATCH)}
          data-testid="quad-batch-mixed-btn"
        >
          4-Unit Mixed Batch
        </button>
        <button
          type="button"
          class="px-2 py-1 rounded border border-[var(--border)] bg-[var(--surface)] hover:border-[var(--accent)] text-[11px]"
          onclick={() => runBatch(NPU_SATURATION_BATCH)}
          data-testid="quad-batch-npu-btn"
        >
          NPU Queue Test
        </button>
      </div>

      {#if quadBackendStore.lastBatch}
        <div class="space-y-1.5 mono text-[10.5px]" data-testid="quad-batch-result">
          <div>
            parallelBackendsUsed: <span class="text-[var(--success)] font-semibold">{quadBackendStore.lastBatch.parallelBackendsUsed}</span>
          </div>
          <div class="space-y-1 max-h-28 overflow-y-auto">
            {#each quadBackendStore.lastBatch.assignments as item}
              <div class="p-1.5 rounded border border-[var(--border)] bg-[var(--surface)] flex items-center justify-between gap-1">
                <span class="truncate">{item.requestId} ({item.workload})</span>
                <span class="shrink-0 {item.queued ? 'text-[var(--warning)]' : 'text-[var(--accent)]'}">
                  {item.backend}{item.queued ? ' [queued]' : ''}
                </span>
              </div>
            {/each}
          </div>
        </div>
      {:else}
        <p class="text-[11px] text-[var(--text-muted)]">
          Simulate independent concurrent workloads across CPU, NPU, iGPU, and RTX without fabricating telemetry.
        </p>
      {/if}
    </div>

    <!-- OpenVINO Compatibility Checker -->
    <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)] space-y-2.5">
      <h3 class="text-[13px] font-semibold">OpenVINO Compatibility Check</h3>
      <div class="grid grid-cols-3 gap-1.5">
        <select
          class="px-1.5 py-1 rounded border border-[var(--border)] bg-[var(--surface)] mono text-[11px]"
          bind:value={ovDevice}
          aria-label="OpenVINO Device"
        >
          <option value="CPU">CPU</option>
          <option value="GPU">GPU</option>
          <option value="NPU">NPU</option>
        </select>
        <select
          class="px-1.5 py-1 rounded border border-[var(--border)] bg-[var(--surface)] mono text-[11px]"
          bind:value={ovWorkload}
          aria-label="OpenVINO Workload"
        >
          {#each WORKLOAD_OPTIONS as wl}
            <option value={wl}>{wl}</option>
          {/each}
        </select>
        <select
          class="px-1.5 py-1 rounded border border-[var(--border)] bg-[var(--surface)] mono text-[11px]"
          bind:value={ovPrecision}
          aria-label="OpenVINO Precision"
        >
          <option value="fp32">fp32</option>
          <option value="fp16">fp16</option>
          <option value="int8">int8</option>
          <option value="int4">int4</option>
        </select>
      </div>

      <div class="flex flex-wrap gap-x-3 gap-y-1 text-[10.5px] text-[var(--text-muted)]">
        <label class="flex items-center gap-1"><input type="checkbox" bind:checked={ovSimulateRuntime} /> Sim runtime</label>
        <label class="flex items-center gap-1"><input type="checkbox" bind:checked={ovSimulateNode} disabled={!ovSimulateRuntime} /> /dev/accel0</label>
        <label class="flex items-center gap-1"><input type="checkbox" bind:checked={ovSimulateRenderGroup} disabled={!ovSimulateRuntime} /> render grp</label>
      </div>

      <button
        type="button"
        class="w-full px-2.5 py-1 rounded border border-[var(--accent)] bg-[var(--accent)]/15 text-[var(--accent)] text-[11.5px] font-medium"
        onclick={runOpenVinoCheck}
        data-testid="quad-ov-check-btn"
      >
        Check Compatibility
      </button>

      {#if quadBackendStore.lastCompatibility}
        <div class="p-2 rounded border border-[var(--border)] bg-[var(--surface)] mono text-[11px] space-y-0.5" data-testid="quad-ov-result">
          <div class={quadBackendStore.lastCompatibility.compatible ? 'text-[var(--success)]' : 'text-[var(--warning)]'}>
            {quadBackendStore.lastCompatibility.compatible ? 'Compatible' : 'Incompatible'} ({quadBackendStore.lastCompatibility.device})
          </div>
          <div class="text-[var(--text-secondary)]">{quadBackendStore.lastCompatibility.reason}</div>
          {#if quadBackendStore.lastCompatibility.fallbackDevice}
            <div>fallback: {quadBackendStore.lastCompatibility.fallbackDevice}</div>
          {/if}
        </div>
      {/if}
    </div>
  </div>

  {#if showJsonPanel}
    <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)] space-y-2">
      <div class="flex items-center justify-between text-[11.5px]">
        <span class="font-medium">Bounded JSON Config ({quadBackendStore.snapshotBytes} / {quadBackendStore.maxSnapshotBytes} bytes)</span>
        <button
          type="button"
          class="text-[var(--text-muted)] hover:text-[var(--text-primary)]"
          onclick={() => (showJsonPanel = false)}
        >
          Close
        </button>
      </div>
      <textarea
        rows="5"
        class="w-full p-2 rounded border border-[var(--border)] bg-[var(--surface)] mono text-[11px]"
        bind:value={configJsonDraft}
        aria-label="Quad Backend JSON Config"
      ></textarea>
      <div class="flex justify-end gap-2">
        <button
          type="button"
          class="px-2.5 py-1 rounded border border-[var(--accent)] bg-[var(--accent)]/15 text-[var(--accent)] text-[11.5px]"
          onclick={handleImportJson}
        >
          Import JSON
        </button>
      </div>
    </div>
  {/if}
</section>
