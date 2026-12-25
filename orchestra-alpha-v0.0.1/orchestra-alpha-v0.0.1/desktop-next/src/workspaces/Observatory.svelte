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
  let cpuEl = $state<HTMLDivElement | null>(null);
  let ramEl = $state<HTMLDivElement | null>(null);
  let swapEl = $state<HTMLDivElement | null>(null);
  let cpuChart: echarts.ECharts | null = null;
  let ramChart: echarts.ECharts | null = null;
  let swapChart: echarts.ECharts | null = null;
  let cpuSamples = $state<Array<number | null>>([]);
  let ramSamples = $state<number[]>([]);
  let swapSamples = $state<number[]>([]);
  let labels = $state<string[]>([]);
  let timer: ReturnType<typeof setInterval> | null = null;
  let probing = $state(false);
  let frameReport = $state<FrameReport | null>(null);

  const maxPoints = $derived(range === '30s' ? 15 : range === '1m' ? 30 : 120);

  async function runFrameProbe() {
    if (probing) return;
    probing = true;
    try {
      frameReport = await measureFrames(2000, 60);
    } finally {
      probing = false;
    }
  }

  function renderCharts() {
    const animate = appStore.motionMode !== 'reduced' && appStore.motionMode !== 'off';
    const dur = animate ? 220 : 0;
    cpuChart?.setOption({
      animation: animate,
      animationDuration: dur,
      backgroundColor: 'transparent',
      tooltip: { trigger: 'axis', valueFormatter: (v: unknown) => (v == null ? 'n/a' : `${v}%`) },
      grid: { left: 46, right: 14, top: 30, bottom: 24 },
      xAxis: { type: 'category', data: labels, axisLabel: { color: '#a1a6b3', fontSize: 11 }, axisLine: { lineStyle: { color: '#2b2e38' } } },
      yAxis: { type: 'value', min: 0, max: 100, name: '%', nameTextStyle: { color: '#737987' }, axisLabel: { color: '#a1a6b3' }, splitLine: { lineStyle: { color: '#20242e' } } },
      series: [{
        name: 'CPU Used',
        type: 'line',
        smooth: true,
        symbol: 'circle',
        symbolSize: 4,
        data: cpuSamples,
        lineStyle: { color: '#34d399', width: 2 },
        itemStyle: { color: '#34d399' },
        areaStyle: { color: 'rgba(52, 211, 153, 0.14)' }
      }]
    });
    ramChart?.setOption({
      animation: animate,
      animationDuration: dur,
      backgroundColor: 'transparent',
      tooltip: { trigger: 'axis', valueFormatter: (v: unknown) => `${v}%` },
      grid: { left: 46, right: 14, top: 30, bottom: 24 },
      xAxis: { type: 'category', data: labels, axisLabel: { color: '#a1a6b3', fontSize: 11 }, axisLine: { lineStyle: { color: '#2b2e38' } } },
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
      animationDuration: dur,
      backgroundColor: 'transparent',
      tooltip: { trigger: 'axis', valueFormatter: (v: unknown) => `${v} GiB` },
      grid: { left: 50, right: 14, top: 30, bottom: 24 },
      xAxis: { type: 'category', data: labels, axisLabel: { color: '#a1a6b3', fontSize: 11 }, axisLine: { lineStyle: { color: '#2b2e38' } } },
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
    cpuSamples = [...cpuSamples.slice(-(maxPoints - 1)), hw.cpuUsagePct ?? null];
    ramSamples = [...ramSamples.slice(-(maxPoints - 1)), ramPct];
    swapSamples = [...swapSamples.slice(-(maxPoints - 1)), swapGib];
    labels = [...labels.slice(-(maxPoints - 1)), new Date().toLocaleTimeString()];
    renderCharts();
  }

  function exportTelemetry() {
    const blob = new Blob(
      [JSON.stringify({
        exportedAt: new Date().toISOString(),
        measured: appStore.hardware.measured,
        range,
        labels,
        cpuUsedPct: cpuSamples,
        ramUsedPct: ramSamples,
        swapUsedGib: swapSamples,
        frameProbe: frameReport
      }, null, 2)],
      { type: 'application/json' }
    );
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = 'orchestra-observatory.json';
    a.click();
    URL.revokeObjectURL(a.href);
  }

  onMount(() => {
    if (cpuEl) cpuChart = echarts.init(cpuEl);
    if (ramEl) ramChart = echarts.init(ramEl);
    if (swapEl) swapChart = echarts.init(swapEl);
    void sampleOnce();
    timer = setInterval(() => {
      if (!paused) void sampleOnce();
    }, 2000);
    const onResize = () => {
      cpuChart?.resize();
      ramChart?.resize();
      swapChart?.resize();
    };
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  });

  onDestroy(() => {
    if (timer) clearInterval(timer);
    cpuChart?.dispose();
    ramChart?.dispose();
    swapChart?.dispose();
    cpuChart = null;
    ramChart = null;
    swapChart = null;
  });
</script>

<div class="flex-1 overflow-y-auto p-6">
  <div class="max-w-[1200px] mx-auto space-y-5">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div>
        <h1 class="text-[22px] font-semibold">Observatory</h1>
        <p class="text-[13px] text-[var(--text-secondary)]">
          Separate-unit live telemetry (/proc/stat CPU, RAM, Swap, Disk) · {appStore.hardware.measured ? 'Measured host samples' : 'Preview'}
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
        <button type="button" onclick={exportTelemetry} class="h-9 px-3 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--hover)] text-[13px] flex items-center gap-1.5 cursor-pointer motion-control">
          <Download class="w-3.5 h-3.5" />
          Export
        </button>
        <button type="button" onclick={() => (appStore.workspace = 'compute')} class="h-9 px-3 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--hover)] text-[13px] cursor-pointer motion-control">
          Compute
        </button>
        <button type="button" onclick={() => (paused = !paused)} class="h-9 px-3 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[13px] flex items-center gap-1.5 cursor-pointer motion-control">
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

    <div class="grid grid-cols-2 lg:grid-cols-5 gap-3">
      <div class="p-3.5 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[11px] text-[var(--text-muted)]">CPU Utilization</div>
        <div class="text-[19px] font-semibold mono text-[var(--success)] mt-1">
          {appStore.hardware.cpuUsagePct != null ? `${appStore.hardware.cpuUsagePct.toFixed(1)}%` : 'sampling...'}
        </div>
      </div>
      <div class="p-3.5 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[11px] text-[var(--text-muted)]">Available RAM</div>
        <div class="text-[19px] font-semibold mono text-[var(--accent)] mt-1">{(appStore.hardware.availableRamMib / 1024).toFixed(1)} GiB</div>
      </div>
      <div class="p-3.5 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[11px] text-[var(--text-muted)]">Swap Used</div>
        <div class="text-[19px] font-semibold mono text-[var(--warning)] mt-1">{(appStore.hardware.swapUsedMib / 1024).toFixed(2)} GiB</div>
      </div>
      <div class="p-3.5 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[11px] text-[var(--text-muted)]">Disk Free / Threads</div>
        <div class="text-[15px] font-semibold mono text-[var(--text)] mt-1.5">
          {appStore.hardware.diskFreeGib != null ? `${appStore.hardware.diskFreeGib} GiB` : 'n/a'} · {appStore.hardware.cpuThreads ?? '?'}T
        </div>
      </div>
      <div class="p-3.5 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[11px] text-[var(--text-muted)]">GPU / Thermal</div>
        <div class="text-[12.5px] font-medium mono text-[var(--text-secondary)] mt-1.5 truncate">
          {appStore.hardware.gpuName ?? 'not available'}
        </div>
      </div>
    </div>

    <div class="grid grid-cols-1 lg:grid-cols-3 gap-3.5">
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[13.5px] font-semibold mb-1">Host CPU Utilization (%)</div>
        <div bind:this={cpuEl} class="w-full h-[230px]"></div>
      </div>
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[13.5px] font-semibold mb-1">Host RAM Utilization (%)</div>
        <div bind:this={ramEl} class="w-full h-[230px]"></div>
      </div>
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[13.5px] font-semibold mb-1">Swap Usage (GiB)</div>
        <div bind:this={swapEl} class="w-full h-[230px]"></div>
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
