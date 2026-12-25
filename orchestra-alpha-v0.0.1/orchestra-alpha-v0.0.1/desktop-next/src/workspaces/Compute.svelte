<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import * as echarts from 'echarts/core';
  import { BarChart } from 'echarts/charts';
  import { GridComponent, LegendComponent, TooltipComponent } from 'echarts/components';
  import { CanvasRenderer } from 'echarts/renderers';
  import { appStore } from '../lib/stores/app.svelte';
  import {
    inspectOllamaGguf,
    listModels,
    type DiscoveredModel,
    type GgufMetadata
  } from '../lib/services/backend';

  echarts.use([BarChart, GridComponent, LegendComponent, TooltipComponent, CanvasRenderer]);

  const profiles = [
    { id: 'intel-iris-xe-16g', label: 'Iris Xe 16G (dev)', vram: 0, ram: 15.3, ssd: 0, simulated: false },
    { id: 'rtx-5080-laptop-32g', label: 'RTX 5080 32G*', vram: 15.9, ram: 32, ssd: 0, simulated: true },
    { id: 'rtx-5080-laptop-64g', label: 'RTX 5080 64G*', vram: 15.9, ram: 64, ssd: 0, simulated: true },
    { id: 'rtx-5080-laptop-96g', label: 'RTX 5080 96G*', vram: 15.9, ram: 96, ssd: 0, simulated: true },
    { id: 'rtx-spark-64g', label: 'RTX Spark 64G*', vram: 0, ram: 64, ssd: 0, simulated: true },
    { id: 'rtx-spark-128g', label: 'RTX Spark 128G*', vram: 0, ram: 128, ssd: 0, simulated: true }
  ];

  const models = [
    { id: 'qwen2.5:0.5b', label: 'qwen2.5:0.5b (Q4)', weights: 0.4, kvPer4k: 0.08, runtime: 0.12, verified: true },
    { id: 'dense-14b', label: 'Dense 14B (Q4)', weights: 8.6, kvPer4k: 0.85, runtime: 0.9, verified: false },
    { id: 'dense-32b', label: 'Dense 32B (Q4)', weights: 19.2, kvPer4k: 1.6, runtime: 1.2, verified: false },
    { id: 'qwen3-30b-a3b', label: 'Qwen3-30B-A3B MoE', weights: 17.1, kvPer4k: 1.0, runtime: 1.1, verified: false }
  ];

  let selectedId = $state('rtx-5080-laptop-64g');
  let selectedModelId = $state('dense-14b');
  let contextLen = $state(8192);
  let installedModels = $state<DiscoveredModel[]>([]);
  let inspectedGguf = $state<GgufMetadata | null>(null);
  let ggufError = $state<string | null>(null);
  let inspectingGguf = $state(false);
  let chartEl = $state<HTMLDivElement | null>(null);
  let chart: echarts.ECharts | null = null;

  async function inspectModelGguf(name: string) {
    inspectingGguf = true;
    ggufError = null;
    try {
      inspectedGguf = await inspectOllamaGguf(name);
    } catch (e) {
      inspectedGguf = null;
      ggufError = String(e);
    } finally {
      inspectingGguf = false;
    }
  }

  function applyGgufToPlanner() {
    if (!inspectedGguf) return;
    const match = models.find((m) => m.id === inspectedGguf!.modelName);
    if (match) selectedModelId = match.id;
    if (inspectedGguf.contextLength) {
      contextLen = inspectedGguf.contextLength >= 32768 ? 32768 : inspectedGguf.contextLength >= 8192 ? 8192 : 4096;
    }
  }

  const active = $derived(profiles.find((p) => p.id === selectedId) ?? profiles[0]);
  const activeModel = $derived(models.find((m) => m.id === selectedModelId) ?? models[0]);
  const kvGib = $derived(Number(((activeModel.kvPer4k * contextLen) / 4096).toFixed(2)));
  const totalReq = $derived(Number((activeModel.weights + kvGib + activeModel.runtime).toFixed(2)));
  const headroom = $derived(Number(Math.max(0, active.vram + active.ram - totalReq).toFixed(2)));

  const modelFits = $derived(
    models.map((m) => {
      const req = Number((m.weights + (m.kvPer4k * contextLen) / 4096 + m.runtime).toFixed(1));
      const fitsVram = active.vram >= req;
      const fitsTotal = active.vram + active.ram >= req;
      return {
        name: m.label,
        req,
        status: m.verified ? 'Measured (456 MB @ 2K)' : 'Estimated',
        fitLabel: fitsVram ? 'Fits VRAM' : fitsTotal ? 'Fits RAM / Hybrid' : 'Exceeds capacity',
        fitClass: fitsVram
          ? 'text-[var(--success)]'
          : fitsTotal
            ? 'text-[var(--warning)]'
            : 'text-[var(--error)]'
      };
    })
  );

  function renderChart() {
    if (!chart) return;
    const animate = appStore.motionMode !== 'reduced' && appStore.motionMode !== 'off';
    chart.setOption({
      animation: animate,
      animationDuration: animate ? (appStore.motionMode === 'balanced' ? 180 : 280) : 0,
      backgroundColor: 'transparent',
      tooltip: { trigger: 'axis', axisPointer: { type: 'shadow' } },
      legend: { top: 0, textStyle: { color: '#a1a6b3', fontSize: 12 } },
      grid: { left: 108, right: 44, top: 38, bottom: 28 },
      xAxis: {
        type: 'value',
        name: 'GiB',
        nameTextStyle: { color: '#737987' },
        axisLabel: { color: '#a1a6b3' },
        splitLine: { lineStyle: { color: '#20242e' } }
      },
      yAxis: {
        type: 'category',
        data: ['Hardware Cap', 'Model Plan'],
        axisLabel: { color: '#e7e9ee', fontSize: 12 },
        axisLine: { lineStyle: { color: '#2b2e38' } }
      },
      series: [
        { name: 'VRAM', type: 'bar', stack: 'cap', barWidth: 32, itemStyle: { color: '#a78bfa' }, data: [active.vram, 0] },
        { name: 'System RAM', type: 'bar', stack: 'cap', barWidth: 32, itemStyle: { color: '#34d399' }, data: [active.ram, 0] },
        { name: 'Weights', type: 'bar', stack: 'plan', barWidth: 32, itemStyle: { color: '#60a5fa' }, data: [0, activeModel.weights] },
        { name: 'KV Cache', type: 'bar', stack: 'plan', barWidth: 32, itemStyle: { color: '#fbbf24' }, data: [0, kvGib] },
        { name: 'Runtime', type: 'bar', stack: 'plan', barWidth: 32, itemStyle: { color: '#f472b6' }, data: [0, activeModel.runtime] },
        { name: 'Headroom', type: 'bar', stack: 'plan', barWidth: 32, itemStyle: { color: '#2a3040' }, data: [0, headroom] }
      ]
    });
  }

  onMount(() => {
    if (!chartEl) return;
    chart = echarts.init(chartEl);
    renderChart();
    listModels()
      .then((m) => {
        installedModels = m;
        if (m.length > 0) void inspectModelGguf(m[0].name);
      })
      .catch(() => {});
    const onResize = () => chart?.resize();
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  });

  $effect(() => {
    void selectedId;
    void selectedModelId;
    void contextLen;
    renderChart();
  });

  onDestroy(() => {
    chart?.dispose();
    chart = null;
  });
</script>

<div class="flex-1 overflow-y-auto p-6">
  <div class="max-w-[1160px] mx-auto space-y-5">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div>
        <h1 class="text-[20px] font-semibold">Compute & AIE Laboratory</h1>
        <p class="text-[13px] text-[var(--text-secondary)]">
          Measured host hardware alongside hypothetical RTX 5080 and RTX Spark planning profiles.
        </p>
      </div>
      <button
        type="button"
        onclick={() => (appStore.workspace = 'observatory')}
        class="h-9 px-3.5 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--hover)] text-[13px] cursor-pointer"
      >
        Open Observatory
      </button>
    </div>

    <div class="grid grid-cols-2 lg:grid-cols-4 gap-3">
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[11.5px] text-[var(--text-muted)]">Available RAM</div>
        <div class="text-[20px] font-semibold mono text-[var(--success)] mt-1">
          {(appStore.hardware.availableRamMib / 1024).toFixed(1)} GiB
        </div>
      </div>
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[11.5px] text-[var(--text-muted)]">Total RAM</div>
        <div class="text-[20px] font-semibold mono text-[var(--text)] mt-1">
          {(appStore.hardware.totalRamMib / 1024).toFixed(1)} GiB
        </div>
      </div>
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[11.5px] text-[var(--text-muted)]">Local Verified Model</div>
        <div class="text-[15px] font-semibold mono text-[var(--accent)] mt-1.5">
          qwen2.5:0.5b
        </div>
      </div>
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[11.5px] text-[var(--text-muted)]">Measured Eval Speed</div>
        <div class="text-[18px] font-semibold mono text-[var(--text)] mt-1">
          61–66 tok/s
        </div>
      </div>
    </div>

    <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-2.5">
      <div class="flex items-center justify-between">
        <h2 class="text-[14.5px] font-semibold">Discovered Local Models (Ollama Loopback)</h2>
        <span class="mono text-[11px] text-[var(--text-muted)]">{installedModels.length} detected</span>
      </div>
      {#if installedModels.length === 0}
        <div class="text-[12.5px] text-[var(--text-secondary)]">
          No active loopback Ollama daemon detected at startup. Start Ollama locally to list installed GGUF/Ollama models.
        </div>
      {:else}
        <table class="w-full text-[12.5px]">
          <thead class="text-[11px] uppercase tracking-wider text-[var(--text-muted)] border-b border-[var(--border)]">
            <tr>
              <th class="text-left py-1.5">Model</th>
              <th class="text-left py-1.5">Disk Size</th>
              <th class="text-left py-1.5">Backend</th>
              <th class="text-left py-1.5">Status</th>
              <th class="text-right py-1.5">GGUF Header</th>
            </tr>
          </thead>
          <tbody class="divide-y divide-[var(--border)] mono text-[12px]">
            {#each installedModels as im}
              <tr class="hover:bg-[var(--hover)] cursor-pointer" onclick={() => {
                const match = models.find((m) => m.id === im.name);
                if (match) selectedModelId = match.id;
              }}>
                <td class="py-1.5 text-[var(--accent)]">{im.name}</td>
                <td class="py-1.5 text-[var(--text-secondary)]">{(im.sizeBytes / 1e6).toFixed(1)} MB</td>
                <td class="py-1.5 text-[var(--text-muted)]">ollama (loopback)</td>
                <td class="py-1.5 text-[var(--success)]">available · click to plan</td>
                <td class="py-1.5 text-right">
                  <button
                    type="button"
                    data-testid="compute-inspect-gguf"
                    onclick={(e) => {
                      e.stopPropagation();
                      void inspectModelGguf(im.name);
                    }}
                    class="h-7 px-2.5 rounded-md border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[11px] text-[var(--text)] cursor-pointer"
                  >
                    {inspectingGguf ? 'Reading...' : 'Inspect GGUF'}
                  </button>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
      {#if inspectedGguf}
        <div class="mt-2 p-3 rounded-lg border border-[var(--accent)]/40 bg-[var(--bg)] space-y-2" data-testid="gguf-metadata-panel">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <div class="text-[12.5px] font-semibold text-[var(--text)]">
              Measured GGUF v{inspectedGguf.ggufVersion} Header · <span class="mono text-[var(--accent)]">{inspectedGguf.name ?? inspectedGguf.modelName}</span>
            </div>
            <button
              type="button"
              onclick={applyGgufToPlanner}
              class="h-7 px-2.5 rounded-md border border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--accent)] text-[11px] cursor-pointer"
            >
              Apply to Host Planner
            </button>
          </div>
          <div class="grid grid-cols-2 sm:grid-cols-4 lg:grid-cols-6 gap-2 mono text-[11.5px]">
            <div><span class="text-[var(--text-muted)]">arch:</span> {inspectedGguf.architecture ?? 'n/a'}</div>
            <div><span class="text-[var(--text-muted)]">layers:</span> {inspectedGguf.blockCount ?? 'n/a'}</div>
            <div><span class="text-[var(--text-muted)]">ctx max:</span> {inspectedGguf.contextLength ?? 'n/a'}</div>
            <div><span class="text-[var(--text-muted)]">embed:</span> {inspectedGguf.embeddingLength ?? 'n/a'}</div>
            <div><span class="text-[var(--text-muted)]">kv heads:</span> {inspectedGguf.kvHeads ?? 'n/a'}</div>
            <div><span class="text-[var(--text-muted)]">tensors:</span> {inspectedGguf.tensorCount}</div>
          </div>
          <div class="mono text-[11px] text-[var(--text-muted)]">
            tokenizer: {inspectedGguf.tokenizerModel ?? 'unknown'} · blob: {(inspectedGguf.blobBytes / (1024 * 1024)).toFixed(1)} MiB · parsed via bounded orchestra-core aie-gguf
          </div>
        </div>
      {:else if ggufError}
        <div class="text-[11.5px] text-[var(--warning)] mono">{ggufError}</div>
      {/if}
    </div>

    <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-3">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex items-center gap-2">
          <h2 class="text-[14.5px] font-semibold">Hardware Capacity vs Model Allocation</h2>
          <span class="text-[11px] px-2 py-0.5 rounded bg-[var(--elevated)] border border-[var(--border)] text-[var(--warning)]">
            {active.simulated ? 'Simulated Target' : 'Host Baseline'}
          </span>
        </div>
        <div class="flex flex-wrap items-center gap-1.5">
          <select bind:value={selectedModelId} class="h-8 px-2 rounded-lg border border-[var(--border)] text-[12px]" aria-label="Model">
            {#each models as m}
              <option value={m.id}>{m.label}</option>
            {/each}
          </select>
          <select bind:value={contextLen} class="h-8 px-2 rounded-lg border border-[var(--border)] text-[12px]" aria-label="Context length">
            <option value={2048}>2K ctx</option>
            <option value={4096}>4K ctx</option>
            <option value={8192}>8K ctx</option>
            <option value={32768}>32K ctx</option>
          </select>
          {#each profiles as p}
            <button
              type="button"
              onclick={() => (selectedId = p.id)}
              class="h-7 px-2.5 rounded-md border text-[11.5px] cursor-pointer transition-colors {selectedId === p.id
                ? 'border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--accent)]'
                : 'border-[var(--border)] bg-[var(--elevated)] text-[var(--text-secondary)] hover:text-[var(--text)]'}"
            >
              {p.label}
            </button>
          {/each}
        </div>
      </div>
      <div bind:this={chartEl} class="w-full h-[250px]"></div>
    </div>

    <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-3">
      <div class="flex items-center justify-between">
        <h2 class="text-[14.5px] font-semibold">Model Fit Matrix ({active.label})</h2>
        <span class="text-[11px] px-2 py-0.5 rounded bg-[var(--elevated)] border border-[var(--border)] text-[var(--text-muted)]">
          {active.simulated ? 'Estimated · Not measured on GPU' : 'Live host verified (qwen2.5:0.5b)'}
        </span>
      </div>
      <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-2.5 text-[12px]">
        {#each modelFits as m}
          <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)] space-y-1">
            <div class="font-medium mono text-[11.5px] truncate">{m.name}</div>
            <div class="text-[var(--text-muted)] mono text-[11px]">~{m.req} GiB req · {m.status}</div>
            <div class="text-[11px] font-medium {m.fitClass}">
              {m.fitLabel}
            </div>
          </div>
        {/each}
      </div>
    </div>
  </div>
</div>
