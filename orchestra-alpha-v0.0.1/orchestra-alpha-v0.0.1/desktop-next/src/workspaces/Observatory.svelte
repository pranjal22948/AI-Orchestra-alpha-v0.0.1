<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import * as echarts from 'echarts/core';
  import { LineChart } from 'echarts/charts';
  import { GridComponent, TooltipComponent } from 'echarts/components';
  import { CanvasRenderer } from 'echarts/renderers';
  import { Pause, Play } from 'lucide-svelte';
  import { appStore } from '../lib/stores/app.svelte';

  echarts.use([LineChart, GridComponent, TooltipComponent, CanvasRenderer]);

  let paused = $state(false);
  let chartEl = $state<HTMLDivElement | null>(null);
  let chart: echarts.ECharts | null = null;
  let samples = $state<number[]>([52.4, 52.8, 53.0, 52.9, 53.1, 52.7, 53.2]);
  let labels = $state<string[]>(['-6s', '-5s', '-4s', '-3s', '-2s', '-1s', 'now']);
  let timer: ReturnType<typeof setInterval> | null = null;

  function render() {
    if (!chart) return;
    chart.setOption({
      backgroundColor: 'transparent',
      tooltip: { trigger: 'axis' },
      grid: { left: 48, right: 20, top: 24, bottom: 28 },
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
          symbolSize: 5,
          data: samples,
          lineStyle: { color: '#a78bfa', width: 2 },
          itemStyle: { color: '#a78bfa' },
          areaStyle: { color: 'rgba(167, 139, 250, 0.14)' }
        }
      ]
    });
  }

  onMount(() => {
    if (!chartEl) return;
    chart = echarts.init(chartEl);
    render();
    timer = setInterval(() => {
      if (paused) return;
      const pct = Number(
        (((appStore.hardware.totalRamMib - appStore.hardware.availableRamMib) /
          Math.max(1, appStore.hardware.totalRamMib)) *
          100).toFixed(1)
      );
      samples = [...samples.slice(-29), pct];
      labels = [...labels.slice(-29), new Date().toLocaleTimeString()];
      render();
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
    <div class="flex items-center justify-between">
      <div>
        <h1 class="text-[20px] font-semibold">Observatory</h1>
        <p class="text-[13px] text-[var(--text-secondary)]">
          Bounded ring-buffer telemetry with Apache ECharts hover crosshair.
        </p>
      </div>
      <div class="flex items-center gap-2">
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

    <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
      <div class="text-[14px] font-medium mb-2">Host RAM Utilization (%)</div>
      <div bind:this={chartEl} class="w-full h-[320px]"></div>
    </div>
  </div>
</div>
