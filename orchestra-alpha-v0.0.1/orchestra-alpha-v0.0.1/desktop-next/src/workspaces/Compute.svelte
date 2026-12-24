<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import * as echarts from 'echarts/core';
  import { BarChart } from 'echarts/charts';
  import { GridComponent, LegendComponent, TooltipComponent } from 'echarts/components';
  import { CanvasRenderer } from 'echarts/renderers';
  import { appStore } from '../lib/stores/app.svelte';

  echarts.use([BarChart, GridComponent, LegendComponent, TooltipComponent, CanvasRenderer]);

  const profiles = [
    { id: 'intel-iris-xe-16g', label: 'Iris Xe 16G (dev)', vram: 0, ram: 15.3, ssd: 0, simulated: false },
    { id: 'rtx-5080-laptop-32g', label: 'RTX 5080 32G*', vram: 15.9, ram: 32, ssd: 0, simulated: true },
    { id: 'rtx-5080-laptop-64g', label: 'RTX 5080 64G*', vram: 15.9, ram: 64, ssd: 0, simulated: true },
    { id: 'rtx-5080-laptop-96g', label: 'RTX 5080 96G*', vram: 15.9, ram: 96, ssd: 0, simulated: true },
    { id: 'rtx-spark-64g', label: 'RTX Spark 64G*', vram: 0, ram: 64, ssd: 0, simulated: true },
    { id: 'rtx-spark-128g', label: 'RTX Spark 128G*', vram: 0, ram: 128, ssd: 0, simulated: true }
  ];

  let selectedId = $state('rtx-5080-laptop-64g');
  let chartEl = $state<HTMLDivElement | null>(null);
  let chart: echarts.ECharts | null = null;

  const active = $derived(profiles.find((p) => p.id === selectedId) ?? profiles[0]);

  const modelFits = $derived(
    [
      { name: 'qwen2.5:0.5b (Q4_K_M)', req: 0.5, status: 'Measured (456 MB)' },
      { name: 'Dense 14B (Q4_K_M)', req: 9.8, status: 'Estimated' },
      { name: 'Dense 32B (Q4_K_M)', req: 21.5, status: 'Estimated' },
      { name: 'Qwen3-30B-A3B MoE (Q4)', req: 18.8, status: 'Estimated' }
    ].map((m) => {
      const fitsVram = active.vram >= m.req;
      const fitsTotal = active.vram + active.ram >= m.req;
      return {
        ...m,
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
    chart.setOption({
      backgroundColor: 'transparent',
      tooltip: { trigger: 'axis', axisPointer: { type: 'shadow' } },
      legend: { top: 0, textStyle: { color: '#a1a6b3', fontSize: 12 } },
      grid: { left: 48, right: 20, top: 36, bottom: 28 },
      xAxis: {
        type: 'category',
        data: ['GPU VRAM', 'System RAM', 'SSD Offload'],
        axisLabel: { color: '#a1a6b3' },
        axisLine: { lineStyle: { color: '#2b2e38' } }
      },
      yAxis: {
        type: 'value',
        name: 'GiB',
        nameTextStyle: { color: '#737987' },
        axisLabel: { color: '#a1a6b3' },
        splitLine: { lineStyle: { color: '#20242e' } }
      },
      series: [
        {
          name: active.simulated ? 'Simulated Capacity (GiB)' : 'Host Capacity (GiB)',
          type: 'bar',
          barWidth: 46,
          data: [
            { value: active.vram, itemStyle: { color: '#a78bfa' } },
            { value: active.ram, itemStyle: { color: '#34d399' } },
            { value: active.ssd, itemStyle: { color: '#fbbf24' } }
          ]
        }
      ]
    });
  }

  onMount(() => {
    if (!chartEl) return;
    chart = echarts.init(chartEl);
    renderChart();
    const onResize = () => chart?.resize();
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  });

  $effect(() => {
    void selectedId;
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

    <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-3">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex items-center gap-2">
          <h2 class="text-[14.5px] font-semibold">Memory Tier Allocation (Apache ECharts)</h2>
          <span class="text-[11px] px-2 py-0.5 rounded bg-[var(--elevated)] border border-[var(--border)] text-[var(--warning)]">
            {active.simulated ? 'Simulated Target' : 'Host Baseline'}
          </span>
        </div>
        <div class="flex flex-wrap gap-1.5">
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
      <div bind:this={chartEl} class="w-full h-[290px]"></div>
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
