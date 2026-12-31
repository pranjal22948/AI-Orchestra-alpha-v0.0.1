<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import * as echarts from 'echarts/core';
  import { LineChart } from 'echarts/charts';
  import { GridComponent, TooltipComponent } from 'echarts/components';
  import { CanvasRenderer } from 'echarts/renderers';
  import { Activity, Download, Gauge, Pause, Play } from 'lucide-svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import { observatoryStore } from '../lib/stores/observatory.svelte';
  import { getHardware } from '../lib/services/backend';
  import { measureWorkloadFrames } from '../lib/utils/frame-probe';
  import {
    createUnavailableObservatoryLive,
    createUnavailableProcessTelemetry,
    normalizeObservatoryLive,
    normalizeProcessTelemetry,
    OBSERVATORY_MAX_EXPORT_BYTES,
    type ObservatoryLiveSnapshot,
    type ProcessTelemetryView
  } from '../lib/utils/observatory-controller';

  echarts.use([LineChart, GridComponent, TooltipComponent, CanvasRenderer]);

  let cpuEl = $state<HTMLDivElement | null>(null);
  let ramEl = $state<HTMLDivElement | null>(null);
  let swapEl = $state<HTMLDivElement | null>(null);
  let cpuChart: echarts.ECharts | null = null;
  let ramChart: echarts.ECharts | null = null;
  let swapChart: echarts.ECharts | null = null;
  let timer: ReturnType<typeof setInterval> | null = null;
  let probeAbort: AbortController | null = null;
  let disposed = false;
  let liveRuntime = $state<ObservatoryLiveSnapshot>(
    createUnavailableObservatoryLive('Loading runtime & accelerator telemetry...')
  );

  const isTauri = () => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

  async function fetchObservatoryLive(): Promise<ObservatoryLiveSnapshot> {
    if (!isTauri()) {
      return createUnavailableObservatoryLive(
        'Unavailable (browser preview mode — requires native Tauri IPC get_observatory_live)'
      );
    }
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      const raw = await invoke<Record<string, unknown>>('get_observatory_live');
      return normalizeObservatoryLive(raw);
    } catch (e) {
      return createUnavailableObservatoryLive(
        `Unavailable (${e instanceof Error ? e.message : String(e)})`
      );
    }
  }

  async function fetchProcessTelemetry(): Promise<ProcessTelemetryView> {
    if (!isTauri()) {
      return createUnavailableProcessTelemetry(
        'Unavailable (browser preview mode — requires native Tauri IPC /proc telemetry)'
      );
    }
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      const raw = await invoke<Record<string, unknown>>('get_process_telemetry');
      return normalizeProcessTelemetry(raw);
    } catch (e) {
      return createUnavailableProcessTelemetry(
        `Unavailable (${e instanceof Error ? e.message : String(e)})`
      );
    }
  }

  async function runFrameProbe() {
    if (observatoryStore.probing) return;
    observatoryStore.startProbe();
    probeAbort?.abort();
    probeAbort = new AbortController();
    try {
      const report = await measureWorkloadFrames(
        observatoryStore.workloadMode,
        2000,
        60,
        (idx) => {
          observatoryStore.setProbeTick(idx);
        },
        probeAbort.signal
      );
      if (disposed) return;
      const latestProc = await fetchProcessTelemetry();
      if (!disposed) {
        observatoryStore.completeProbe(report, latestProc);
      }
    } catch {
      // aborted or unmounted
    } finally {
      if (!disposed) {
        observatoryStore.finishProbe();
      }
    }
  }

  function renderCharts() {
    const isLight = appStore.theme === 'light';
    const axisColor = isLight ? '#4b5363' : '#9aa1b0';
    const gridColor = isLight ? '#dce1ec' : '#232733';
    const lineBorder = isLight ? '#cfd6e3' : '#2e323e';
    const cpuColor = isLight ? '#047857' : '#34d399';
    const ramColor = isLight ? '#5e3fd4' : '#a78bfa';
    const swapColor = isLight ? '#b45309' : '#fbbf24';
    const animate = appStore.motionMode !== 'reduced' && appStore.motionMode !== 'off';
    const dur = animate ? 200 : 0;

    const visiblePoints = observatoryStore.visiblePoints;
    const labels = visiblePoints.map((p) => p.label);
    const cpuData = visiblePoints.map((p) => p.cpu);
    const ramData = visiblePoints.map((p) => p.ram);
    const swapData = visiblePoints.map((p) => p.swap);

    cpuChart?.setOption({
      animation: animate,
      animationDuration: dur,
      backgroundColor: 'transparent',
      tooltip: { trigger: 'axis', valueFormatter: (v: unknown) => (v == null ? 'Unavailable' : `${v}%`) },
      grid: { left: 46, right: 14, top: 28, bottom: 24 },
      xAxis: { type: 'category', data: labels, axisLabel: { color: axisColor, fontSize: 11 }, axisLine: { lineStyle: { color: lineBorder } } },
      yAxis: { type: 'value', min: 0, max: 100, name: '%', nameTextStyle: { color: axisColor }, axisLabel: { color: axisColor }, splitLine: { lineStyle: { color: gridColor } } },
      series: [{
        name: 'CPU Used',
        type: 'line',
        smooth: true,
        symbol: 'circle',
        symbolSize: 4,
        data: cpuData,
        lineStyle: { color: cpuColor, width: 2 },
        itemStyle: { color: cpuColor },
        areaStyle: { color: isLight ? 'rgba(4, 120, 87, 0.12)' : 'rgba(52, 211, 153, 0.14)' }
      }]
    });
    ramChart?.setOption({
      animation: animate,
      animationDuration: dur,
      backgroundColor: 'transparent',
      tooltip: { trigger: 'axis', valueFormatter: (v: unknown) => (v == null ? 'Unavailable' : `${v}%`) },
      grid: { left: 46, right: 14, top: 28, bottom: 24 },
      xAxis: { type: 'category', data: labels, axisLabel: { color: axisColor, fontSize: 11 }, axisLine: { lineStyle: { color: lineBorder } } },
      yAxis: { type: 'value', min: 0, max: 100, name: '%', nameTextStyle: { color: axisColor }, axisLabel: { color: axisColor }, splitLine: { lineStyle: { color: gridColor } } },
      series: [{
        name: 'RAM Used',
        type: 'line',
        smooth: true,
        symbol: 'circle',
        symbolSize: 4,
        data: ramData,
        lineStyle: { color: ramColor, width: 2 },
        itemStyle: { color: ramColor },
        areaStyle: { color: isLight ? 'rgba(94, 63, 212, 0.12)' : 'rgba(167, 139, 250, 0.14)' }
      }]
    });
    swapChart?.setOption({
      animation: animate,
      animationDuration: dur,
      backgroundColor: 'transparent',
      tooltip: { trigger: 'axis', valueFormatter: (v: unknown) => (v == null ? 'Unavailable' : `${v} GiB`) },
      grid: { left: 50, right: 14, top: 28, bottom: 24 },
      xAxis: { type: 'category', data: labels, axisLabel: { color: axisColor, fontSize: 11 }, axisLine: { lineStyle: { color: lineBorder } } },
      yAxis: { type: 'value', min: 0, name: 'GiB', nameTextStyle: { color: axisColor }, axisLabel: { color: axisColor }, splitLine: { lineStyle: { color: gridColor } } },
      series: [{
        name: 'Swap Used',
        type: 'line',
        smooth: true,
        symbol: 'circle',
        symbolSize: 4,
        data: swapData,
        lineStyle: { color: swapColor, width: 2 },
        itemStyle: { color: swapColor },
        areaStyle: { color: isLight ? 'rgba(180, 83, 9, 0.10)' : 'rgba(251, 191, 36, 0.12)' }
      }]
    });
  }

  $effect(() => {
    void appStore.theme;
    void appStore.motionMode;
    void observatoryStore.range;
    if (cpuChart || ramChart || swapChart) {
      renderCharts();
    }
  });

  async function sampleOnce() {
    if (disposed || !observatoryStore.canPoll) return;
    const [hw, proc, live] = await Promise.all([
      getHardware(),
      fetchProcessTelemetry(),
      fetchObservatoryLive()
    ]);
    if (disposed) return;
    appStore.hardware = hw;
    liveRuntime = live;
    observatoryStore.recordSample(hw, proc);
    renderCharts();
  }

  function startPolling() {
    if (timer) return;
    timer = setInterval(() => {
      if (observatoryStore.canPoll) void sampleOnce();
    }, 2000);
  }

  function stopPolling() {
    if (timer) {
      clearInterval(timer);
      timer = null;
    }
  }

  function togglePause() {
    const nextPaused = observatoryStore.togglePause();
    if (nextPaused) {
      stopPolling();
    } else if (!observatoryStore.tabHidden) {
      void sampleOnce();
      startPolling();
    }
  }

  function exportTelemetry() {
    const json = observatoryStore.serializeExport(
      appStore.hardware.measured,
      OBSERVATORY_MAX_EXPORT_BYTES
    );
    const blob = new Blob([json], { type: 'application/json' });
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = 'orchestra-observatory.json';
    a.click();
    URL.revokeObjectURL(a.href);
  }

  onMount(() => {
    disposed = false;
    observatoryStore.setTabHidden(typeof document !== 'undefined' ? document.hidden : false);
    if (cpuEl) cpuChart = echarts.init(cpuEl);
    if (ramEl) ramChart = echarts.init(ramEl);
    if (swapEl) swapChart = echarts.init(swapEl);

    if (observatoryStore.canPoll) {
      void sampleOnce();
      startPolling();
    }

    const onVisibility = () => {
      const hidden = document.hidden;
      observatoryStore.setTabHidden(hidden);
      if (hidden) {
        stopPolling();
      } else if (!observatoryStore.paused) {
        void sampleOnce();
        startPolling();
      }
    };

    const onResize = () => {
      cpuChart?.resize();
      ramChart?.resize();
      swapChart?.resize();
    };

    document.addEventListener('visibilitychange', onVisibility);
    window.addEventListener('resize', onResize);
    return () => {
      document.removeEventListener('visibilitychange', onVisibility);
      window.removeEventListener('resize', onResize);
    };
  });

  onDestroy(() => {
    disposed = true;
    stopPolling();
    probeAbort?.abort();
    probeAbort = null;
    observatoryStore.finishProbe();
    cpuChart?.dispose();
    ramChart?.dispose();
    swapChart?.dispose();
    cpuChart = null;
    ramChart = null;
    swapChart = null;
  });

  const tauriProc = $derived(observatoryStore.findProcessMetric('ai-orchestra-tauri'));
  const webkitProc = $derived(observatoryStore.findProcessMetric('WebKitWebProcess'));
  const coreProc = $derived(observatoryStore.findProcessMetric('orchestra-core'));
</script>

<div class="flex-1 overflow-y-auto p-6">
  <div class="max-w-[1200px] mx-auto space-y-5">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div>
        <h1 class="text-[22px] font-semibold">Observatory</h1>
        <p class="text-[13px] text-[var(--text-secondary)]">
          Live telemetry (/proc/stat CPU, RAM, Swap, Disk, /proc PSS/RSS) · {appStore.hardware.measured ? 'Measured host samples' : 'Browser Preview (metrics unavailable without Tauri)'} · ring buffer {observatoryStore.ringLength}/{observatoryStore.ringCapacity}
        </p>
      </div>
      <div class="flex flex-wrap items-center gap-2">
        <select bind:value={observatoryStore.range} aria-label="Time range" class="h-9 px-2.5 rounded-lg border border-[var(--border)] text-[12.5px]">
          <option value="30s">30s window</option>
          <option value="1m">1m window</option>
          <option value="5m">5m window</option>
        </select>
        <select bind:value={observatoryStore.workloadMode} aria-label="Frame probe workload" class="h-9 px-2.5 rounded-lg border border-[var(--border)] text-[12.5px]">
          <option value="interactive">Interactive Workload</option>
          <option value="idle">Idle Compositor</option>
        </select>
        <button
          type="button"
          data-testid="observatory-frame-probe"
          onclick={runFrameProbe}
          disabled={observatoryStore.probing}
          class="h-9 px-3 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--hover)] disabled:opacity-50 text-[13px] flex items-center gap-1.5 cursor-pointer motion-control"
        >
          <Gauge class="w-3.5 h-3.5 text-[var(--accent)]" />
          {observatoryStore.probing ? 'Probing 2s...' : 'Frame Probe'}
        </button>
        <button type="button" onclick={exportTelemetry} class="h-9 px-3 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--hover)] text-[13px] flex items-center gap-1.5 cursor-pointer motion-control">
          <Download class="w-3.5 h-3.5" />
          Export
        </button>
        <button type="button" onclick={() => (appStore.workspace = 'compute')} class="h-9 px-3 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--hover)] text-[13px] cursor-pointer motion-control">
          Compute
        </button>
        <button
          type="button"
          data-testid="observatory-pause-toggle"
          onclick={togglePause}
          class="h-9 px-3 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[13px] flex items-center gap-1.5 cursor-pointer motion-control"
        >
          {#if observatoryStore.paused}
            <Play class="w-3.5 h-3.5 text-[var(--success)]" />
            Resume
          {:else}
            <Pause class="w-3.5 h-3.5 text-[var(--warning)]" />
            Pause
          {/if}
        </button>
      </div>
    </div>

    <!-- System Summary Cards (honest Unavailable when absent) -->
    <div class="grid grid-cols-2 lg:grid-cols-5 gap-3">
      <div class="p-3.5 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[11px] text-[var(--text-muted)]">CPU Utilization</div>
        <div class="text-[19px] font-semibold mono text-[var(--success)] mt-1">
          {appStore.hardware.cpuUsagePct != null ? `${appStore.hardware.cpuUsagePct.toFixed(1)}%` : 'Unavailable'}
        </div>
      </div>
      <div class="p-3.5 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[11px] text-[var(--text-muted)]">Available RAM</div>
        <div class="text-[19px] font-semibold mono text-[var(--accent)] mt-1">
          {appStore.hardware.measured ? `${(appStore.hardware.availableRamMib / 1024).toFixed(1)} GiB` : 'Unavailable'}
        </div>
      </div>
      <div class="p-3.5 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[11px] text-[var(--text-muted)]">Swap Used</div>
        <div class="text-[19px] font-semibold mono text-[var(--warning)] mt-1">
          {appStore.hardware.measured ? `${(appStore.hardware.swapUsedMib / 1024).toFixed(2)} GiB` : 'Unavailable'}
        </div>
      </div>
      <div class="p-3.5 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[11px] text-[var(--text-muted)]">Disk Free / Threads</div>
        <div class="text-[15px] font-semibold mono text-[var(--text)] mt-1.5">
          {appStore.hardware.diskFreeGib != null ? `${appStore.hardware.diskFreeGib} GiB` : 'Unavailable'} · {appStore.hardware.cpuThreads != null ? `${appStore.hardware.cpuThreads}T` : 'Unavailable'}
        </div>
      </div>
      <div class="p-3.5 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="text-[11px] text-[var(--text-muted)]">GPU / VRAM / Thermal</div>
        <div class="text-[12.5px] font-medium mono text-[var(--text-secondary)] mt-1 truncate" title={appStore.hardware.gpuName ?? 'Unavailable'}>
          {appStore.hardware.gpuName ?? 'Unavailable'}
        </div>
        <div class="text-[11px] mono text-[var(--text-muted)] mt-0.5">
          VRAM: {appStore.hardware.vramFreeMib != null ? `${appStore.hardware.vramFreeMib} MiB` : 'Unavailable'} · Temp: {appStore.hardware.tempC != null ? `${appStore.hardware.tempC}°C` : 'Unavailable'}
        </div>
      </div>
    </div>

    <!-- Real Process-Tree PSS / RSS Telemetry -->
    <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-3" data-testid="observatory-process-telemetry">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h2 class="text-[14px] font-semibold text-[var(--text)] flex items-center gap-2">
            <Activity class="w-4 h-4 text-[var(--accent)]" />
            Process-Tree Memory (PSS / RSS)
          </h2>
          <p class="text-[12px] text-[var(--text-muted)]">{observatoryStore.processTelemetry.note}</p>
        </div>
        <div class="flex flex-wrap items-center gap-3 mono text-[12px] text-[var(--text-secondary)]">
          <span>procs: <strong class="text-[var(--text)]">{observatoryStore.processTelemetry.processCount ?? 'Unavailable'}</strong></span>
          <span>total RSS: <strong class="text-[var(--accent)]">{observatoryStore.processTelemetry.rssMib != null ? `${observatoryStore.processTelemetry.rssMib.toFixed(1)} MiB` : 'Unavailable'}</strong></span>
          <span>total PSS: <strong class="text-[var(--success)]">{observatoryStore.processTelemetry.pssMib != null ? `${observatoryStore.processTelemetry.pssMib.toFixed(1)} MiB` : 'Unavailable'}</strong></span>
        </div>
      </div>

      <div class="grid grid-cols-1 md:grid-cols-3 gap-3">
        <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--elevated)]">
          <div class="text-[11.5px] font-medium mono text-[var(--text)]">ai-orchestra-tauri</div>
          <div class="text-[12px] mono text-[var(--text-secondary)] mt-1">
            RSS: {tauriProc?.rssMib != null ? `${tauriProc.rssMib.toFixed(1)} MiB` : 'Unavailable'} ·
            PSS: {tauriProc?.pssMib != null ? `${tauriProc.pssMib.toFixed(1)} MiB` : 'Unavailable'}
          </div>
        </div>
        <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--elevated)]">
          <div class="text-[11.5px] font-medium mono text-[var(--text)]">WebKitWebProcess</div>
          <div class="text-[12px] mono text-[var(--text-secondary)] mt-1">
            RSS: {webkitProc?.rssMib != null ? `${webkitProc.rssMib.toFixed(1)} MiB` : 'Unavailable'} ·
            PSS: {webkitProc?.pssMib != null ? `${webkitProc.pssMib.toFixed(1)} MiB` : 'Unavailable'}
          </div>
        </div>
        <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--elevated)]">
          <div class="text-[11.5px] font-medium mono text-[var(--text)]">orchestra-core</div>
          <div class="text-[12px] mono text-[var(--text-secondary)] mt-1">
            RSS: {coreProc?.rssMib != null ? `${coreProc.rssMib.toFixed(1)} MiB` : observatoryStore.processTelemetry.available ? 'Idle / not active' : 'Unavailable'} ·
            PSS: {coreProc?.pssMib != null ? `${coreProc.pssMib.toFixed(1)} MiB` : observatoryStore.processTelemetry.available ? 'Idle' : 'Unavailable'}
          </div>
        </div>
      </div>
    </div>

    <!-- Live Runtime, Sandbox & Accelerator Status (get_observatory_live IPC) -->
    <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-2.5" data-testid="observatory-live-runtime">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="text-[13.5px] font-semibold">Live Runtime, Sandbox & Accelerator Status</div>
        <span class="text-[11.5px] mono text-[var(--text-muted)]">{liveRuntime.note}</span>
      </div>
      <div class="grid grid-cols-2 lg:grid-cols-4 gap-2.5 text-[12px] mono">
        <div class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)]">
          <div class="text-[var(--text-muted)]">OS Sandbox (bwrap)</div>
          <div class="text-[var(--text)] mt-0.5">
            {liveRuntime.sandboxAvailable === true ? (liveRuntime.sandboxVersion ?? 'Available') : liveRuntime.sandboxAvailable === false ? 'Unavailable' : 'Unknown'}
          </div>
        </div>
        <div class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)]">
          <div class="text-[var(--text-muted)]">Basalt (Blackwell)</div>
          <div class="text-[var(--text)] mt-0.5">
            {liveRuntime.basaltHardwareVerified === true ? 'Verified' : liveRuntime.basaltAvailable === false ? 'Not present (non-Blackwell)' : 'Unavailable'}
          </div>
        </div>
        <div class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)]">
          <div class="text-[var(--text-muted)]">Accelerators</div>
          <div class="text-[var(--text)] mt-0.5">
            Vulkan: {liveRuntime.vulkanDetected ? 'Yes' : 'No'} · CUDA: {liveRuntime.cudaDetected ? 'Yes' : 'No'} · NPU: {liveRuntime.npuDetected ? 'Yes' : 'No'}
          </div>
        </div>
        <div class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)]">
          <div class="text-[var(--text-muted)]">Unavailable Metrics</div>
          <div class="text-[var(--text-secondary)] mt-0.5 truncate" title={liveRuntime.unavailableMetrics.join(', ')}>
            {liveRuntime.unavailableMetrics.length} explicitly unavailable
          </div>
        </div>
      </div>
    </div>

    <!-- Charts -->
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

    <!-- Interactive Frame-Time Workload Probe -->
    {#if observatoryStore.probing && observatoryStore.workloadMode === 'interactive'}
      <div class="p-3 rounded-xl border border-[var(--accent)]/50 bg-[var(--surface)] flex items-center justify-between gap-4">
        <span class="text-[12.5px] text-[var(--text-secondary)]">Running interactive workload frame probe...</span>
        <div class="flex items-center gap-1.5" aria-hidden="true">
          {#each Array.from({ length: 12 }, (_, idx) => idx) as barIdx}
            <span
              class="w-2 rounded-sm bg-[var(--accent)]"
              style="height: {10 + ((observatoryStore.probeTick + barIdx * 3) % 18)}px; opacity: {0.4 + ((observatoryStore.probeTick + barIdx) % 6) * 0.1};"
            ></span>
          {/each}
        </div>
      </div>
    {/if}

    {#if observatoryStore.frameReport}
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-2 text-[12.5px]" data-testid="observatory-frame-report">
        <div class="flex flex-wrap items-center justify-between gap-3">
          <div class="font-medium text-[var(--text)]">
            Live WebKit rAF Frame Probe ({observatoryStore.frameReport.workload} · 2s · {observatoryStore.frameReport.refreshHz}Hz budget)
          </div>
          <div class="flex flex-wrap items-center gap-4 mono text-[12px]">
            <span>samples: <strong class="text-[var(--text)]">{observatoryStore.frameReport.samples.length}</strong></span>
            <span>median: <strong class="text-[var(--success)]">{observatoryStore.frameReport.median?.toFixed(2) ?? 'Unavailable'} ms</strong></span>
            <span>P95: <strong class="text-[var(--accent)]">{observatoryStore.frameReport.p95?.toFixed(2) ?? 'Unavailable'} ms</strong></span>
            <span>P99: <strong class="text-[var(--warning)]">{observatoryStore.frameReport.p99?.toFixed(2) ?? 'Unavailable'} ms</strong></span>
            <span>est. missed: <strong class="text-[var(--text)]">{observatoryStore.frameReport.estimatedMissed}</strong></span>
          </div>
        </div>
        <div class="flex flex-wrap items-center justify-between gap-2 text-[11.5px] text-[var(--text-muted)] pt-1 border-t border-[var(--border)]">
          <span>
            Presentation mode: <strong class="text-[var(--text-secondary)]">{observatoryStore.frameReport.environment.mode === 'software_proxy' ? 'Xvfb / Software GL Proxy' : 'Compositor rAF Proxy'}</strong> — {observatoryStore.frameReport.environment.note}
          </span>
          <span class="mono">
            RSS: {observatoryStore.probeMemorySnapshot?.rssMib != null ? `${observatoryStore.probeMemorySnapshot.rssMib.toFixed(1)} MiB` : 'Unavailable'} · PSS: {observatoryStore.probeMemorySnapshot?.pssMib != null ? `${observatoryStore.probeMemorySnapshot.pssMib.toFixed(1)} MiB` : 'Unavailable'}
          </span>
        </div>
      </div>
    {/if}
  </div>
</div>
