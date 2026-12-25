<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import * as echarts from 'echarts/core';
  import { LineChart } from 'echarts/charts';
  import { GridComponent, TooltipComponent } from 'echarts/components';
  import { CanvasRenderer } from 'echarts/renderers';
  import { Download, Gauge, Pause, Play } from 'lucide-svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import { getHardware } from '../lib/services/backend';
  import { measureFrames, type FrameReport } from '../lib/utils/frame-probe';

  echarts.use([LineChart, GridComponent, TooltipComponent, CanvasRenderer]);

  let paused = $state(false);
  let range = $state<'30s' | '1m' | '5m'>('1m');
  let ramEl = $state<HTMLDivElement | null>(null);
  let swapEl = $state<HTMLDivElement | null>(null);
  let ramChart: echarts.ECharts | null = null;
  let swapChart: echarts.ECharts | null = null;
  let ramSamples = $state<number[]>([]);
  let swapSamples = $state<number[]>([]);
  let labels = $state<string[]>([]);
  let timer: ReturnType<typeof setInterval> | null = null;
  let probing = $state(false);
  let frameReport = $state<FrameReport | null>(null);

  async function runFrameProbe() {
    if (probing) return;
    probing = true;
    try {
      frameReport = await measureFrames(2000, 60);
    } finally {
      probing = false;
    }
  }

  const maxPoints = $derived(range === '30s' ? 15 : range === '1m' ? 30 : 120);

  function renderCharts() {
    const animate = appStore.motionMode !== 'reduced' && appStore.motionMode !== 'off';
    ramChart?.setOption({
      animation: animate,
      animationDuration: animate ? 220 : 0,
      backgroundColor: 'transparent',
      tooltip: { trigger: 'axis', valueFormatter: (v: unknown) => `${v}%` },
      grid: { left: 48, right: 16, top: 30, bottom: 26 },
      xAxis: { type: 'category', data: labels, axisLabel: { color: '#a1a6b3' }, axisLine: { lineStyle: { color: '#2b2e38' } } },
      yAxis: { type: 'value', min: 0, max: 100, name: '%', nameTextStyle: { color: '#737987' }, axisLabel: { color: '#a1a6b3' }, splitLine: { lineStyle: { color: '#20242e' } } },
      series: [{
        name: 'RAM Used',
        type: 'line',
        smooth: true,
        symbol: 'circle',
        symbolSize: 4,
        data: ramSamples,
        lineStyle: { color: '#a78bfa', width: 2 },
        itemStyle: { color: '#a78bfa' },
        areaStyle: { color: 'rgba(167, 139, 250, 0.14)' }
      }]
    });
    swapChart?.setOption({
      animation: animate,
      animationDuration: animate ? 220 : 0,
      backgroundColor: 'transparent',
      tooltip: { trigger: 'axis', valueFormatter: (v: unknown) => `${v} GiB` },
      grid: { left: 52, right: 16, top: 30, bottom: 26 },
      xAxis: { type: 'category', data: labels, axisLabel: { color: '#a1a6b3' }, axisLine: { lineStyle: { color: '#2b2e38' } } },
      yAxis: { type: 'value', min: 0, name: 'GiB', nameTextStyle: { color: '#737987' }, axisLabel: { color: '#a1a6b3' }, splitLine: { lineStyle: { color: '#20242e' } } },
      series: [{
        name: 'Swap Used',
        type: 'line',
        smooth: true,
        symbol: 'circle',
        symbolSize: 4,
        data: swapSamples,
        lineStyle: { color: '#fbbf24', width: 2 },
        itemStyle: { color: '#fbbf24' },
        areaStyle: { color: 'rgba(251, 191, 36, 0.12)' }
      }]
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
    renderCharts();
  }

  function exportTelemetry() {
    const blob = new Blob(
      [JSON.stringify({ exportedAt: new Date().toISOString(), measured: appStore.hardware.measured, range, labels, ramUsedPct: ramSamples, swapUsedGib: swapSamples }, null, 2)],
      { type: 'application/json' }
    );
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = 'orchestra-observatory.json';
    a.click();
    URL.revokeObjectURL(a.href);
  }

  onMount(() => {
    if (ramEl) ramChart = echarts.init(ramEl);
    if (swapEl) swapChart = echarts.init(swapEl);
    void sampleOnce();
    timer = setInterval(() => {
      if (!paused) void sampleOnce();
    }, 2000);
    const onResize = () => {
      ramChart?.resize();
      swapChart?.resize();
    };
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  });

  onDestroy(() => {
    if (timer) clearInterval(timer);
    ramChart?.dispose();
    swapChart?.dispose();
    ramChart = null;
    swapChart = null;
  });
</script>

<div class="flex-1 overflow-y-auto p-6">
  <div class="max-w-[1160px] mx-auto space-y-5">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div>
        <h1 class="text-[22px] font-semibold">Observatory</h1>
        <p class="text-[13px] text-[var(--text-secondary)]">
          Separate-unit live telemetry · {appStore.hardware.measured ? 'Measured host samples' : 'Baseline preview (no Tauri IPC)'}
        </p>
      </div>
      <div class="flex items-center gap-2">
        <select bind:value={range} aria-label="Time range" class="h-9 px-2.5 rounded-lg border border-[var(--border)] text-[12.5px]">
          <option value="30s">30s window</option>
          <option value="1m">1m window</option>
          <option value="5m">5m window</option>
        </select>
        <button
          type="button"
          data-testid="observatory-frame-probe"
          onclick={runFrameProbe}
          disabled={probing}
          class="h-9 px-3 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--hover)] disabled:opacity-50 text-[13px] flex items-center gap-1.5 cursor-pointer motion-control"
        >
          <Gauge class="w-3.5 h-3.5 text-[var(--accent)]" />
          {probing ? 'Probing 2s...' : 'Frame Probe'}
        </button>
        <button type="button" onclick={exportTelemetry} class="h-9 px-3 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--hover)] text-[13px] flex items-center gap-1.5 cursor-pointer">
          <Download class="w-3.5 h-3.5" />
          Export
        </button>
        <button type="button" onclick={() => (appStore.workspace = 'compute')} class="h-9 px-3 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--hover)] text-[13px] cursor-pointer">
          Compute & AIE
        </button>
        <button type="button" onclick={() => (paused = !paused)} class="h-9 px-3 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[13px] flex items-center gap-1.5 cursor-pointer">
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
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[11.5px] text-[var(--text-muted)]">Available RAM</div>
        <div class="text-[20px] font-semibold mono text-[var(--success)] mt-1">{(appStore.hardware.availableRamMib / 1024).toFixed(1)} GiB</div>
      </div>
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[11.5px] text-[var(--text-muted)]">Swap Used (zram/swap)</div>
        <div class="text-[20px] font-semibold mono text-[var(--warning)] mt-1">{(appStore.hardware.swapUsedMib / 1024).toFixed(2)} GiB</div>
      </div>
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[11.5px] text-[var(--text-muted)]">GPU Telemetry</div>
        <div class="text-[13.5px] font-medium mono text-[var(--text-secondary)] mt-1.5 truncate">{appStore.hardware.gpuName ?? 'not available'}</div>
      </div>
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[11.5px] text-[var(--text-muted)]">Thermal Sensor</div>
        <div class="text-[13.5px] font-medium mono text-[var(--text-muted)] mt-1.5">{appStore.hardware.tempC !== null ? `${appStore.hardware.tempC} °C` : 'not available'}</div>
      </div>
    </div>

    <div class="grid grid-cols-1 lg:grid-cols-2 gap-4">
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[14px] font-semibold mb-1">Host RAM Utilization (%)</div>
        <div bind:this={ramEl} class="w-full h-[250px]"></div>
      </div>
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[14px] font-semibold mb-1">Swap Usage (GiB)</div>
        <div bind:this={swapEl} class="w-full h-[250px]"></div>
      </div>
    </div>

    {#if frameReport}
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] flex flex-wrap items-center justify-between gap-3 text-[12.5px]">
        <div class="font-medium text-[var(--text)]">Live WebKit rAF Frame Probe (2s · 60Hz budget proxy)</div>
        <div class="flex flex-wrap items-center gap-4 mono text-[12px]">
          <span>samples: <strong class="text-[var(--text)]">{frameReport.samples.length}</strong></span>
          <span>median: <strong class="text-[var(--success)]">{frameReport.median?.toFixed(2) ?? 'n/a'} ms</strong></span>
          <span>P95: <strong class="text-[var(--accent)]">{frameReport.p95?.toFixed(2) ?? 'n/a'} ms</strong></span>
          <span>P99: <strong class="text-[var(--warning)]">{frameReport.p99?.toFixed(2) ?? 'n/a'} ms</strong></span>
          <span>est. missed: <strong class="text-[var(--text)]">{frameReport.estimatedMissed}</strong></span>
        </div>
      </div>
    {/if}
  </div>
</div>
