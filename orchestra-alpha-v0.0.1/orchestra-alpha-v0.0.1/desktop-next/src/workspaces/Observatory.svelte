<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import * as echarts from 'echarts/core';
  import { LineChart } from 'echarts/charts';
  import { GridComponent, LegendComponent, TooltipComponent } from 'echarts/components';
  import { CanvasRenderer } from 'echarts/renderers';
  import { Download, Pause, Play } from 'lucide-svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import { getHardware } from '../lib/services/backend';

  echarts.use([LineChart, GridComponent, LegendComponent, TooltipComponent, CanvasRenderer]);

  let paused = $state(false);
  let range = $state<'30s' | '1m' | '5m'>('1m');
  let chartEl = $state<HTMLDivElement | null>(null);
  let chart: echarts.ECharts | null = null;
  let ramSamples = $state<number[]>([]);
  let swapSamples = $state<number[]>([]);
  let labels = $state<string[]>([]);
  let timer: ReturnType<typeof setInterval> | null = null;

  const maxPoints = $derived(range === '30s' ? 15 : range === '1m' ? 30 : 120);

  function render() {
    if (!chart) return;
    chart.setOption({
      backgroundColor: 'transparent',
      tooltip: { trigger: 'axis' },
      legend: { top: 0, textStyle: { color: '#a1a6b3', fontSize: 12 } },
      grid: { left: 48, right: 20, top: 32, bottom: 28 },
      xAxis: {
        type: 'category',
        data: labels,
        axisLabel: { color: '#a1a6b3' },
        axisLine: { lineStyle: { color: '#2b2e38' } }
      },
      yAxis: {
        type: 'value',
        min: 0,
        max: 100,
        name: '%',
        nameTextStyle: { color: '#737987' },
        axisLabel: { color: '#a1a6b3' },
        splitLine: { lineStyle: { color: '#20242e' } }
      },
      series: [
        {
          name: 'RAM Used (%)',
          type: 'line',
          smooth: true,
          symbol: 'circle',
          symbolSize: 4,
          data: ramSamples,
          lineStyle: { color: '#a78bfa', width: 2 },
          itemStyle: { color: '#a78bfa' },
          areaStyle: { color: 'rgba(167, 139, 250, 0.14)' }
        },
        {
          name: 'Swap Used (GiB)',
          type: 'line',
          smooth: true,
          symbol: 'none',
          data: swapSamples,
          lineStyle: { color: '#fbbf24', width: 1.5, type: 'dashed' },
          itemStyle: { color: '#fbbf24' }
        }
      ]
    });
  }

  async function sampleOnce() {
    const hw = await getHardware();
    appStore.hardware = hw;
    const ramPct = Number(
      (((hw.totalRamMib - hw.availableRamMib) / Math.max(1, hw.totalRamMib)) * 100).toFixed(1)
    );
    const swapGib = Number((hw.swapUsedMib / 1024).toFixed(2));
    ramSamples = [...ramSamples.slice(-(maxPoints - 1)), ramPct];
    swapSamples = [...swapSamples.slice(-(maxPoints - 1)), swapGib];
    labels = [...labels.slice(-(maxPoints - 1)), new Date().toLocaleTimeString()];
    render();
  }

  function exportTelemetry() {
    const payload = {
      exportedAt: new Date().toISOString(),
      measured: appStore.hardware.measured,
      range,
      labels,
      ramUsedPct: ramSamples,
      swapUsedGib: swapSamples
    };
    const blob = new Blob([JSON.stringify(payload, null, 2)], { type: 'application/json' });
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = 'orchestra-observatory.json';
    a.click();
    URL.revokeObjectURL(a.href);
  }

  onMount(() => {
    if (!chartEl) return;
    chart = echarts.init(chartEl);
    void sampleOnce();
    timer = setInterval(() => {
      if (!paused) void sampleOnce();
    }, 2000);
    const onResize = () => chart?.resize();
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  });

  onDestroy(() => {
    if (timer) clearInterval(timer);
    chart?.dispose();
    chart = null;
  });
</script>

<div class="flex-1 overflow-y-auto p-6">
  <div class="max-w-[1160px] mx-auto space-y-5">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div>
        <h1 class="text-[20px] font-semibold">Observatory</h1>
        <p class="text-[13px] text-[var(--text-secondary)]">
          Bounded ring-buffer telemetry · {appStore.hardware.measured ? 'Live host measurements' : 'Baseline preview (no Tauri IPC)'}
        </p>
      </div>
      <div class="flex items-center gap-2">
        <select
          bind:value={range}
          aria-label="Time range"
          class="h-8 px-2 rounded-lg border border-[var(--border)] bg-[var(--surface)] text-[12px] text-[var(--text-secondary)]"
        >
          <option value="30s">30s window</option>
          <option value="1m">1m window</option>
          <option value="5m">5m window</option>
        </select>
        <button
          type="button"
          onclick={exportTelemetry}
          class="h-8 px-3 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--hover)] text-[12.5px] flex items-center gap-1.5 cursor-pointer"
        >
          <Download class="w-3.5 h-3.5" />
          Export
        </button>
        <button
          type="button"
          onclick={() => (appStore.workspace = 'compute')}
          class="h-8 px-3 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--hover)] text-[12.5px] cursor-pointer"
        >
          Compute & AIE
        </button>
        <button
          type="button"
          onclick={() => (paused = !paused)}
          class="h-8 px-3 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12.5px] flex items-center gap-1.5 cursor-pointer"
        >
          {#if paused}
            <Play class="w-3.5 h-3.5 text-[var(--success)]" />
            Resume
          {:else}
            <Pause class="w-3.5 h-3.5 text-[var(--warning)]" />
            Pause
          {/if}
        </button>
      </div>
    </div>

    <div class="grid grid-cols-2 lg:grid-cols-4 gap-3">
      <div class="p-3.5 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[11px] text-[var(--text-muted)]">Available RAM</div>
        <div class="text-[18px] font-semibold mono text-[var(--success)] mt-0.5">
          {(appStore.hardware.availableRamMib / 1024).toFixed(1)} GiB
        </div>
      </div>
      <div class="p-3.5 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[11px] text-[var(--text-muted)]">Swap Used</div>
        <div class="text-[18px] font-semibold mono text-[var(--warning)] mt-0.5">
          {(appStore.hardware.swapUsedMib / 1024).toFixed(2)} GiB
        </div>
      </div>
      <div class="p-3.5 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[11px] text-[var(--text-muted)]">GPU Telemetry</div>
        <div class="text-[14px] font-medium mono text-[var(--text-muted)] mt-1">
          {appStore.hardware.gpuName ?? 'not available'}
        </div>
      </div>
      <div class="p-3.5 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[11px] text-[var(--text-muted)]">Thermal Sensor</div>
        <div class="text-[14px] font-medium mono text-[var(--text-muted)] mt-1">
          {appStore.hardware.tempC !== null ? `${appStore.hardware.tempC} °C` : 'not available'}
        </div>
      </div>
    </div>

    <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
      <div class="text-[14px] font-medium mb-2">Host RAM (%) & Swap (GiB)</div>
      <div bind:this={chartEl} class="w-full h-[300px]"></div>
    </div>
  </div>
</div>
