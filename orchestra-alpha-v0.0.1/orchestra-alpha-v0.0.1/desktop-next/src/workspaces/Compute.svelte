<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import * as echarts from 'echarts/core';
  import { BarChart } from 'echarts/charts';
  import { GridComponent, LegendComponent, TooltipComponent } from 'echarts/components';
  import { CanvasRenderer } from 'echarts/renderers';
  import { appStore } from '../lib/stores/app.svelte';
  import QuadBackendPanel from '../lib/components/compute/QuadBackendPanel.svelte';
  import UniversalWorkspacePanel from '../lib/components/UniversalWorkspacePanel.svelte';
  import {
    inspectOllamaGguf,
    listModels,
    submitChat,
    type DiscoveredModel,
    type GgufMetadata
  } from '../lib/services/backend';
  import {
    AIE_HARDWARE_PROFILES,
    AIE_MODEL_PRESETS,
    computeAiePlanPreview,
    computeAiePlanWithFallback,
    mapGgufFileTypeToQuant,
    type AieObjective,
    type AiePlanRequest,
    type AiePlanResponse,
    type AieProvenance,
    type AieQuantFormat,
    type AieTargetId
  } from '../lib/types/aie';

  echarts.use([BarChart, GridComponent, LegendComponent, TooltipComponent, CanvasRenderer]);

  type GgufMetadataExtended = GgufMetadata & {
    headDim?: number | null;
    fileType?: string | null;
  };

  interface MeasuredInferenceRun {
    model: string;
    tokens: number;
    durationMs: number;
    tokPerSec: number;
    measuredAt: string;
  }

  function loadMeasuredInference(): MeasuredInferenceRun | null {
    if (typeof localStorage === 'undefined') return null;
    try {
      const raw = localStorage.getItem('orchestra.measuredInference');
      if (!raw) return null;
      const parsed = JSON.parse(raw) as MeasuredInferenceRun;
      if (
        typeof parsed?.model === 'string' &&
        typeof parsed?.tokPerSec === 'number' &&
        Number.isFinite(parsed.tokPerSec) &&
        parsed.tokPerSec > 0
      ) {
        return parsed;
      }
    } catch {
      // ignore corrupted storage
    }
    return null;
  }

  let selectedId = $state<AieTargetId>('rtx-5080-laptop-64g');
  let selectedModelId = $state<string>('dense-14b');
  let paramsB = $state<number>(14);
  let quant = $state<AieQuantFormat>('q4_k_m');
  let contextLen = $state<number>(8192);
  let layers = $state<number>(48);
  let kvHeads = $state<number>(8);
  let headDim = $state<number>(128);
  let experts = $state<number | null>(null);
  let activeExperts = $state<number | null>(null);
  let speculativeDraftB = $state<number | null>(0.5);
  let objective = $state<AieObjective>('balanced');
  let onBattery = $state<boolean>(false);

  let installedModels = $state<DiscoveredModel[]>([]);
  let inspectedGguf = $state<GgufMetadataExtended | null>(null);
  let ggufError = $state<string | null>(null);
  let inspectingGguf = $state<boolean>(false);

  let measuredRun = $state<MeasuredInferenceRun | null>(loadMeasuredInference());
  let probingInference = $state<boolean>(false);
  let probeMessage = $state<string | null>(null);

  let planResult = $state<AiePlanResponse>(
    computeAiePlanPreview({
      target: 'rtx-5080-laptop-64g',
      paramsB: 14,
      quant: 'q4_k_m',
      contextTokens: 8192,
      layers: 48,
      kvHeads: 8,
      headDim: 128,
      speculativeDraftB: 0.5,
      objective: 'balanced',
      onBattery: false
    })
  );
  let planSource = $state<'ipc' | 'preview'>('preview');
  let planError = $state<string | null>(null);
  let planNonce = 0;

  let chartEl = $state<HTMLDivElement | null>(null);
  let chart: echarts.ECharts | null = null;

  function applyPresetDefaults(modelId: string) {
    const preset = AIE_MODEL_PRESETS.find((m) => m.id === modelId);
    if (!preset) return;
    selectedModelId = preset.id;
    paramsB = preset.paramsB;
    quant = preset.defaultQuant;
    layers = preset.layers;
    kvHeads = preset.kvHeads;
    headDim = preset.headDim;
    experts = preset.experts ?? null;
    activeExperts = preset.activeExperts ?? null;
    speculativeDraftB = preset.paramsB >= 2 ? 0.5 : null;
  }

  async function inspectModelGguf(name: string) {
    inspectingGguf = true;
    ggufError = null;
    try {
      inspectedGguf = (await inspectOllamaGguf(name)) as GgufMetadataExtended;
    } catch (e) {
      inspectedGguf = null;
      ggufError = String(e);
    } finally {
      inspectingGguf = false;
    }
  }

  function applyGgufToPlanner() {
    if (!inspectedGguf) return;
    const match = AIE_MODEL_PRESETS.find((m) => m.id === inspectedGguf!.modelName);
    if (match) {
      selectedModelId = match.id;
      paramsB = match.paramsB;
    } else if (inspectedGguf.blobBytes > 0) {
      // Honest rough estimate from blob size if not a known preset.
      paramsB = Number(Math.max(0.1, inspectedGguf.blobBytes / (0.65 * 1e9)).toFixed(2));
    }
    if (inspectedGguf.blockCount && inspectedGguf.blockCount > 0) {
      layers = inspectedGguf.blockCount;
    }
    if (inspectedGguf.kvHeads && inspectedGguf.kvHeads > 0) {
      kvHeads = inspectedGguf.kvHeads;
    }
    if (inspectedGguf.headDim && inspectedGguf.headDim > 0) {
      headDim = inspectedGguf.headDim;
    } else if (inspectedGguf.embeddingLength && inspectedGguf.kvHeads && inspectedGguf.kvHeads > 0) {
      headDim = Math.max(32, Math.round(inspectedGguf.embeddingLength / inspectedGguf.kvHeads));
    }
    if (inspectedGguf.expertCount && inspectedGguf.expertCount > 1) {
      experts = inspectedGguf.expertCount;
      activeExperts = inspectedGguf.expertUsedCount ?? Math.min(8, inspectedGguf.expertCount);
    } else {
      experts = null;
      activeExperts = null;
    }
    if (inspectedGguf.fileType) {
      quant = mapGgufFileTypeToQuant(inspectedGguf.fileType);
    }
    if (inspectedGguf.contextLength) {
      contextLen =
        inspectedGguf.contextLength >= 32768
          ? 32768
          : inspectedGguf.contextLength >= 8192
            ? 8192
            : inspectedGguf.contextLength >= 4096
              ? 4096
              : 2048;
    }
    if (speculativeDraftB !== null && speculativeDraftB >= paramsB) {
      speculativeDraftB = null;
    }
    // Preserve user-selected hardware profile (`selectedId`) intentionally.
  }

  async function runLiveLocalProbe() {
    const modelName = installedModels[0]?.name ?? 'qwen2.5:0.5b';
    probingInference = true;
    probeMessage = null;
    try {
      const res = await submitChat(
        'Reply with one short sentence confirming local inference is active.',
        'local_only',
        modelName,
        'balanced'
      );
      if (res.status === 'completed' && res.tokensUsed && res.tokensUsed > 0 && res.durationMs > 0) {
        const tokPerSec = Number(((res.tokensUsed / res.durationMs) * 1000).toFixed(1));
        const rec: MeasuredInferenceRun = {
          model: modelName,
          tokens: res.tokensUsed,
          durationMs: res.durationMs,
          tokPerSec,
          measuredAt: new Date().toISOString()
        };
        measuredRun = rec;
        if (typeof localStorage !== 'undefined') {
          try {
            localStorage.setItem('orchestra.measuredInference', JSON.stringify(rec));
          } catch {
            // ignore storage errors
          }
        }
      } else {
        probeMessage = res.verification || `Probe finished with status: ${res.status}`;
      }
    } catch (e) {
      probeMessage = String(e);
    } finally {
      probingInference = false;
    }
  }

  const active = $derived(
    AIE_HARDWARE_PROFILES.find((p) => p.id === selectedId) ?? AIE_HARDWARE_PROFILES[0]
  );
  const activePreset = $derived(
    AIE_MODEL_PRESETS.find((m) => m.id === selectedModelId) ?? AIE_MODEL_PRESETS[0]
  );

  const currentPlanReq = $derived<AiePlanRequest>({
    target: selectedId,
    paramsB,
    quant,
    contextTokens: contextLen,
    layers,
    kvHeads,
    headDim,
    experts,
    activeExperts,
    speculativeDraftB: speculativeDraftB !== null && speculativeDraftB < paramsB ? speculativeDraftB : null,
    objective,
    onBattery,
    concurrentAgents: 1,
    modelName: inspectedGguf?.modelName === selectedModelId
      ? (inspectedGguf.name ?? inspectedGguf.modelName)
      : activePreset.label,
    gguf: inspectedGguf
      ? {
          architecture: inspectedGguf.architecture,
          name: inspectedGguf.name,
          blockCount: inspectedGguf.blockCount,
          contextLength: inspectedGguf.contextLength,
          embeddingLength: inspectedGguf.embeddingLength,
          kvHeads: inspectedGguf.kvHeads,
          headDim: inspectedGguf.headDim ?? null,
          expertCount: inspectedGguf.expertCount,
          expertUsedCount: inspectedGguf.expertUsedCount,
          fileType: inspectedGguf.fileType ?? null
        }
      : null,
    hostMeasurement: appStore.hardware.measured
      ? {
          totalRamBytes: Math.round(appStore.hardware.totalRamMib * 1024 * 1024),
          availableRamBytes: Math.round(appStore.hardware.availableRamMib * 1024 * 1024),
          measuredModel: measuredRun?.model ?? installedModels[0]?.name ?? null,
          measuredEvalTokS: measuredRun?.tokPerSec ?? null,
          ggufBlobBytes: inspectedGguf?.blobBytes ?? null
        }
      : null
  });

  async function refreshPlan(req: AiePlanRequest) {
    const seq = ++planNonce;
    planError = null;
    try {
      const { plan, source } = await computeAiePlanWithFallback(req);
      if (seq !== planNonce) return;
      planResult = plan;
      planSource = source;
    } catch (e) {
      if (seq !== planNonce) return;
      planError = String(e);
    }
  }

  function provenanceBadgeClass(p: AieProvenance): string {
    if (p === 'measured') {
      return 'border-[var(--success)]/40 bg-[var(--success)]/10 text-[var(--success)]';
    }
    if (p === 'estimated') {
      return 'border-[var(--accent)]/40 bg-[var(--accent)]/10 text-[var(--accent)]';
    }
    return 'border-[var(--warning)]/40 bg-[var(--warning)]/10 text-[var(--warning)]';
  }

  const memPlan = $derived(planResult.memory_plan);
  const vramAlloc = $derived(Number((memPlan?.placement_vram_gib ?? 0).toFixed(2)));
  const ramAlloc = $derived(Number((memPlan?.placement_ram_gib ?? 0).toFixed(2)));
  const ssdAlloc = $derived(Number((memPlan?.ssd_overflow_gib ?? 0).toFixed(2)));
  const kvAlloc = $derived(Number((memPlan?.kv_cache_gib ?? 0).toFixed(2)));
  const capRam = $derived(
    selectedId === 'intel-iris-xe-16g' && appStore.hardware.measured
      ? Number((appStore.hardware.totalRamMib / 1024).toFixed(1))
      : active.ramGib
  );
  const headroom = $derived(
    Number(Math.max(0, active.vramGib + capRam - (vramAlloc + ramAlloc)).toFixed(2))
  );

  const modelFits = $derived(
    AIE_MODEL_PRESETS.map((m) => {
      const p = computeAiePlanPreview({
        target: selectedId,
        paramsB: m.paramsB,
        quant: m.defaultQuant,
        contextTokens: contextLen,
        layers: m.layers,
        kvHeads: m.kvHeads,
        headDim: m.headDim,
        experts: m.experts ?? null,
        activeExperts: m.activeExperts ?? null,
        objective,
        onBattery
      });
      const mp = p.memory_plan;
      const reqGib = mp
        ? Number((mp.placement_vram_gib + mp.placement_ram_gib + mp.ssd_overflow_gib).toFixed(2))
        : 0;
      const discovered = installedModels.find((im) => im.name === m.id);
      const ggufMatched = inspectedGguf?.modelName === m.id;
      const prov: AieProvenance =
        !active.simulated && (ggufMatched || discovered) ? 'measured' : active.simulated ? 'simulated' : 'estimated';
      const statusText = ggufMatched
        ? `GGUF Measured (${(inspectedGguf!.blobBytes / (1024 * 1024)).toFixed(0)} MiB${inspectedGguf!.fileType ? ` · ${inspectedGguf!.fileType}` : ''})`
        : discovered
          ? `Disk Measured (${(discovered.sizeBytes / 1e6).toFixed(0)} MB)`
          : active.simulated
            ? 'Simulated Target'
            : 'Estimated';

      let fitLabel = 'Exceeds memory (SSD overflow)';
      let fitClass = 'text-[var(--error)]';
      if (p.feasible && mp) {
        if (!active.unifiedMemory && mp.placement_ram_gib === 0) {
          fitLabel = 'Fits Dedicated VRAM';
          fitClass = 'text-[var(--success)]';
        } else if (active.unifiedMemory) {
          fitLabel = 'Fits Unified RAM';
          fitClass = 'text-[var(--success)]';
        } else {
          fitLabel = 'Fits VRAM + System RAM';
          fitClass = 'text-[var(--warning)]';
        }
      }
      return {
        id: m.id,
        name: m.label,
        reqGib,
        provenance: prov,
        statusText,
        fitLabel,
        fitClass,
        tokS: mp?.est_decode_tok_s_ceiling ?? null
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
      grid: { left: 112, right: 44, top: 38, bottom: 28 },
      xAxis: {
        type: 'value',
        name: 'GiB',
        nameTextStyle: { color: '#737987' },
        axisLabel: { color: '#a1a6b3' },
        splitLine: { lineStyle: { color: '#20242e' } }
      },
      yAxis: {
        type: 'category',
        data: ['Hardware Cap', 'AIE Placement'],
        axisLabel: { color: '#e7e9ee', fontSize: 12 },
        axisLine: { lineStyle: { color: '#2b2e38' } }
      },
      series: [
        { name: 'Dedicated VRAM', type: 'bar', stack: 'cap', barWidth: 30, itemStyle: { color: '#a78bfa' }, data: [active.vramGib, 0] },
        { name: 'System / Unified RAM', type: 'bar', stack: 'cap', barWidth: 30, itemStyle: { color: '#34d399' }, data: [capRam, 0] },
        { name: 'VRAM Placed', type: 'bar', stack: 'plan', barWidth: 30, itemStyle: { color: '#60a5fa' }, data: [0, vramAlloc] },
        { name: 'RAM Placed', type: 'bar', stack: 'plan', barWidth: 30, itemStyle: { color: '#fbbf24' }, data: [0, ramAlloc] },
        { name: 'SSD Overflow', type: 'bar', stack: 'plan', barWidth: 30, itemStyle: { color: '#f87171' }, data: [0, ssdAlloc] },
        { name: 'Headroom', type: 'bar', stack: 'plan', barWidth: 30, itemStyle: { color: '#2a3040' }, data: [0, headroom] }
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
    void refreshPlan(currentPlanReq);
  });

  $effect(() => {
    void planResult;
    void active;
    void capRam;
    renderChart();
  });

  onDestroy(() => {
    chart?.dispose();
    chart = null;
  });
</script>

<div class="flex-1 overflow-y-auto p-6">
  <div class="max-w-[1180px] mx-auto space-y-5">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div>
        <h1 class="text-[20px] font-semibold">Compute & AIE Laboratory</h1>
        <p class="text-[13px] text-[var(--text-secondary)]">
          Live host telemetry and bounded GGUF headers alongside simulated RTX 5080 and RTX Spark memory plans.
        </p>
      </div>
      <div class="flex items-center gap-2">
        <span class="text-[11px] px-2 py-1 rounded border {provenanceBadgeClass(planSource === 'ipc' ? 'estimated' : 'simulated')}">
          Planner: {planSource === 'ipc' ? 'orchestra-core IPC' : 'deterministic preview'}
        </span>
        <button
          type="button"
          onclick={() => (appStore.workspace = 'observatory')}
          class="h-9 px-3.5 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--hover)] text-[13px] cursor-pointer"
        >
          Open Observatory
        </button>
      </div>
    </div>

    <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3">
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="flex items-center justify-between">
          <span class="text-[11.5px] text-[var(--text-muted)]">Available RAM</span>
          <span class="text-[10px] px-1.5 py-0.5 rounded border {provenanceBadgeClass(appStore.hardware.measured ? 'measured' : 'estimated')}">
            {appStore.hardware.measured ? 'Measured' : 'Preview'}
          </span>
        </div>
        <div class="text-[20px] font-semibold mono text-[var(--success)] mt-1">
          {(appStore.hardware.availableRamMib / 1024).toFixed(1)} GiB
        </div>
      </div>
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="flex items-center justify-between">
          <span class="text-[11.5px] text-[var(--text-muted)]">Total Host RAM</span>
          <span class="text-[10px] px-1.5 py-0.5 rounded border {provenanceBadgeClass(appStore.hardware.measured ? 'measured' : 'estimated')}">
            {appStore.hardware.measured ? 'Measured' : 'Preview'}
          </span>
        </div>
        <div class="text-[20px] font-semibold mono text-[var(--text)] mt-1">
          {(appStore.hardware.totalRamMib / 1024).toFixed(1)} GiB
        </div>
      </div>
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]">
        <div class="flex items-center justify-between">
          <span class="text-[11.5px] text-[var(--text-muted)]">Discovered Local Model</span>
          <span class="text-[10px] px-1.5 py-0.5 rounded border {provenanceBadgeClass(installedModels.length > 0 ? 'measured' : 'estimated')}">
            {installedModels.length > 0 ? 'Measured' : 'None'}
          </span>
        </div>
        <div class="text-[14px] font-semibold mono text-[var(--accent)] mt-1.5 truncate">
          {#if installedModels.length > 0}
            {installedModels[0].name} ({(installedModels[0].sizeBytes / 1e6).toFixed(0)} MB)
          {:else}
            None detected
          {/if}
        </div>
      </div>
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]" data-testid="measured-speed-card">
        <div class="flex items-center justify-between">
          <span class="text-[11.5px] text-[var(--text-muted)]">Observed Eval Speed</span>
          <span class="text-[10px] px-1.5 py-0.5 rounded border {provenanceBadgeClass(measuredRun ? 'measured' : 'estimated')}">
            {measuredRun ? 'Measured' : 'Unmeasured'}
          </span>
        </div>
        <div class="text-[14px] font-semibold mono text-[var(--text)] mt-1.5">
          {#if measuredRun}
            {measuredRun.tokPerSec} tok/s ({measuredRun.model})
          {:else}
            Unmeasured (run local inference or inspect GGUF)
          {/if}
        </div>
      </div>
    </div>

    <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-2.5">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <h2 class="text-[14.5px] font-semibold">Discovered Local Models (Ollama Loopback)</h2>
        <div class="flex items-center gap-2">
          <span class="mono text-[11px] text-[var(--text-muted)]">{installedModels.length} detected</span>
          {#if installedModels.length > 0}
            <button
              type="button"
              disabled={probingInference}
              onclick={() => void runLiveLocalProbe()}
              class="h-7 px-2.5 rounded-md border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[11px] cursor-pointer disabled:opacity-50"
            >
              {probingInference ? 'Measuring...' : 'Measure Local Inference'}
            </button>
          {/if}
        </div>
      </div>
      {#if probeMessage}
        <div class="text-[11.5px] text-[var(--warning)] mono">{probeMessage}</div>
      {/if}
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
              <tr
                class="hover:bg-[var(--hover)] cursor-pointer"
                onclick={() => applyPresetDefaults(im.name)}
              >
                <td class="py-1.5 text-[var(--accent)]">{im.name}</td>
                <td class="py-1.5 text-[var(--text-secondary)]">{(im.sizeBytes / 1e6).toFixed(1)} MB</td>
                <td class="py-1.5 text-[var(--text-muted)]">ollama (loopback)</td>
                <td class="py-1.5 text-[var(--success)]">available · click to load</td>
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
            <div class="flex items-center gap-2 text-[12.5px] font-semibold text-[var(--text)]">
              <span>Measured GGUF v{inspectedGguf.ggufVersion} Header · <span class="mono text-[var(--accent)]">{inspectedGguf.name ?? inspectedGguf.modelName}</span></span>
              <span class="text-[10px] px-1.5 py-0.5 rounded border {provenanceBadgeClass('measured')}">Measured</span>
            </div>
            <button
              type="button"
              onclick={applyGgufToPlanner}
              class="h-7 px-2.5 rounded-md border border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--accent)] text-[11px] cursor-pointer"
            >
              Apply GGUF to Planner
            </button>
          </div>
          <div class="grid grid-cols-2 sm:grid-cols-4 lg:grid-cols-8 gap-2 mono text-[11.5px]">
            <div><span class="text-[var(--text-muted)]">arch:</span> {inspectedGguf.architecture ?? 'n/a'}</div>
            <div><span class="text-[var(--text-muted)]">quant:</span> {inspectedGguf.fileType ?? 'n/a'}</div>
            <div><span class="text-[var(--text-muted)]">layers:</span> {inspectedGguf.blockCount ?? 'n/a'}</div>
            <div><span class="text-[var(--text-muted)]">ctx max:</span> {inspectedGguf.contextLength ?? 'n/a'}</div>
            <div><span class="text-[var(--text-muted)]">embed:</span> {inspectedGguf.embeddingLength ?? 'n/a'}</div>
            <div><span class="text-[var(--text-muted)]">kv heads:</span> {inspectedGguf.kvHeads ?? 'n/a'}</div>
            <div><span class="text-[var(--text-muted)]">head dim:</span> {inspectedGguf.headDim ?? 'n/a'}</div>
            <div><span class="text-[var(--text-muted)]">tensors:</span> {inspectedGguf.tensorCount}</div>
          </div>
          <div class="mono text-[11px] text-[var(--text-muted)]">
            tokenizer: {inspectedGguf.tokenizerModel ?? 'unknown'} · experts: {inspectedGguf.expertCount ?? 'dense'} (active: {inspectedGguf.expertUsedCount ?? 'all'}) · blob: {(inspectedGguf.blobBytes / (1024 * 1024)).toFixed(1)} MiB · parsed via bounded orchestra-core aie-gguf
          </div>
        </div>
      {:else if ggufError}
        <div class="text-[11.5px] text-[var(--warning)] mono">{ggufError}</div>
      {/if}
    </div>

    <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-3">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex items-center gap-2">
          <h2 class="text-[14.5px] font-semibold">Hardware Capacity vs AIE Allocation</h2>
          <span class="text-[11px] px-2 py-0.5 rounded border {provenanceBadgeClass(active.simulated ? 'simulated' : appStore.hardware.measured ? 'measured' : 'estimated')}">
            {active.simulated ? 'Simulated Hardware Target' : 'Dev Host Profile'}
          </span>
          {#if planResult.feasible}
            <span class="text-[11px] px-2 py-0.5 rounded border border-[var(--success)]/40 bg-[var(--success)]/10 text-[var(--success)]">
              Feasible · KV {planResult.selected_kv_quant ?? 'n/a'}
            </span>
          {:else}
            <span class="text-[11px] px-2 py-0.5 rounded border border-[var(--error)]/40 bg-[var(--error)]/10 text-[var(--error)]">
              SSD Overflow Required
            </span>
          {/if}
        </div>
        <div class="flex flex-wrap items-center gap-1.5">
          {#each AIE_HARDWARE_PROFILES as p}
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

      <div class="grid grid-cols-2 sm:grid-cols-4 lg:grid-cols-7 gap-2 text-[12px]">
        <label class="space-y-1">
          <span class="text-[11px] text-[var(--text-muted)] block">Model Preset</span>
          <select
            value={selectedModelId}
            onchange={(e) => applyPresetDefaults((e.target as HTMLSelectElement).value)}
            class="w-full h-8 px-2 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[12px]"
            aria-label="Model"
          >
            {#each AIE_MODEL_PRESETS as m}
              <option value={m.id}>{m.label}</option>
            {/each}
          </select>
        </label>
        <label class="space-y-1">
          <span class="text-[11px] text-[var(--text-muted)] block">Quant</span>
          <select bind:value={quant} class="w-full h-8 px-2 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[12px]" aria-label="Quantization">
            <option value="bf16">BF16</option>
            <option value="fp8">FP8</option>
            <option value="q8_0">Q8_0</option>
            <option value="q4_k_m">Q4_K_M</option>
            <option value="iq3_s">IQ3_S</option>
            <option value="nvfp4">NVFP4 (Blackwell)</option>
          </select>
        </label>
        <label class="space-y-1">
          <span class="text-[11px] text-[var(--text-muted)] block">Context</span>
          <select bind:value={contextLen} class="w-full h-8 px-2 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[12px]" aria-label="Context length">
            <option value={2048}>2K ctx</option>
            <option value={4096}>4K ctx</option>
            <option value={8192}>8K ctx</option>
            <option value={16384}>16K ctx</option>
            <option value={32768}>32K ctx</option>
          </select>
        </label>
        <label class="space-y-1">
          <span class="text-[11px] text-[var(--text-muted)] block">Objective</span>
          <select bind:value={objective} class="w-full h-8 px-2 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[12px]" aria-label="Objective">
            <option value="balanced">Balanced</option>
            <option value="max-decode-speed">Max Decode Speed</option>
            <option value="min-memory">Min Memory</option>
            <option value="max-context">Max Context</option>
            <option value="max-quality">Max Quality</option>
          </select>
        </label>
        <label class="space-y-1">
          <span class="text-[11px] text-[var(--text-muted)] block">Draft Model (B)</span>
          <select
            value={speculativeDraftB ?? ''}
            onchange={(e) => {
              const v = (e.target as HTMLSelectElement).value;
              speculativeDraftB = v ? Number(v) : null;
            }}
            class="w-full h-8 px-2 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[12px]"
            aria-label="Speculative draft model"
          >
            <option value="">Disabled</option>
            <option value="0.1">0.1B</option>
            <option value="0.5">0.5B</option>
            <option value="1.5">1.5B</option>
            <option value="3">3.0B</option>
          </select>
        </label>
        <label class="space-y-1">
          <span class="text-[11px] text-[var(--text-muted)] block">MoE Experts</span>
          <input
            type="number"
            min="0"
            max="512"
            value={experts ?? 0}
            onchange={(e) => {
              const v = Number((e.target as HTMLInputElement).value);
              experts = v > 1 ? v : null;
              activeExperts = v > 1 ? Math.min(v, activeExperts ?? 8) : null;
            }}
            class="w-full h-8 px-2 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[12px] mono"
            aria-label="MoE total experts"
          />
        </label>
        <label class="flex items-end gap-2 pb-1.5 cursor-pointer select-none">
          <input type="checkbox" bind:checked={onBattery} class="accent-[var(--accent)]" />
          <span class="text-[12px] text-[var(--text-secondary)]">On Battery</span>
        </label>
      </div>

      {#if planError}
        <div class="text-[12px] text-[var(--error)] mono">{planError}</div>
      {/if}

      <div bind:this={chartEl} class="w-full h-[240px]"></div>

      <div class="grid grid-cols-2 sm:grid-cols-5 gap-2 text-[11.5px] mono pt-1">
        <div class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)]">
          <div class="text-[var(--text-muted)]">VRAM Placed</div>
          <div class="text-[var(--text)] font-semibold mt-0.5">{vramAlloc.toFixed(2)} GiB</div>
        </div>
        <div class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)]">
          <div class="text-[var(--text-muted)]">RAM Placed</div>
          <div class="text-[var(--text)] font-semibold mt-0.5">{ramAlloc.toFixed(2)} GiB</div>
        </div>
        <div class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)]">
          <div class="text-[var(--text-muted)]">KV Cache ({planResult.selected_kv_quant ?? 'n/a'})</div>
          <div class="text-[var(--text)] font-semibold mt-0.5">{kvAlloc.toFixed(2)} GiB</div>
        </div>
        <div class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)]">
          <div class="text-[var(--text-muted)]">SSD Overflow</div>
          <div class="{ssdAlloc > 0 ? 'text-[var(--error)]' : 'text-[var(--success)]'} font-semibold mt-0.5">{ssdAlloc.toFixed(2)} GiB</div>
        </div>
        <div class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)]">
          <div class="text-[var(--text-muted)]">Ceiling (Sim)</div>
          <div class="text-[var(--accent)] font-semibold mt-0.5">
            {memPlan?.est_decode_tok_s_ceiling ? `${memPlan.est_decode_tok_s_ceiling.toFixed(1)} tok/s` : 'n/a'}
          </div>
        </div>
      </div>
    </div>

    <div class="grid grid-cols-1 lg:grid-cols-3 gap-4">
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-2.5" data-testid="layer-placement-panel">
        <div class="flex items-center justify-between">
          <h3 class="text-[14px] font-semibold">Dense Layer Placement</h3>
          <span class="text-[10px] px-1.5 py-0.5 rounded border {provenanceBadgeClass('estimated')}">Estimated</span>
        </div>
        <div class="grid grid-cols-3 gap-2 mono text-[12px]">
          <div class="p-2 rounded bg-[var(--bg)] border border-[var(--border)]">
            <div class="text-[10.5px] text-[var(--text-muted)]">VRAM</div>
            <div class="font-semibold text-[var(--accent)]">{planResult.layer_plan.vram_layers}</div>
          </div>
          <div class="p-2 rounded bg-[var(--bg)] border border-[var(--border)]">
            <div class="text-[10.5px] text-[var(--text-muted)]">RAM</div>
            <div class="font-semibold text-[var(--warning)]">{planResult.layer_plan.ram_layers}</div>
          </div>
          <div class="p-2 rounded bg-[var(--bg)] border border-[var(--border)]">
            <div class="text-[10.5px] text-[var(--text-muted)]">SSD</div>
            <div class="font-semibold {planResult.layer_plan.ssd_layers > 0 ? 'text-[var(--error)]' : 'text-[var(--success)]'}">
              {planResult.layer_plan.ssd_layers}
            </div>
          </div>
        </div>
        <div class="mono text-[11px] text-[var(--text-muted)]">
          total: {planResult.layer_plan.total_layers} layers · accounted: {planResult.layer_plan.all_layers_accounted ? 'yes' : 'no'} · async PCIe prefetch: {planResult.layer_plan.async_prefetch_possible ? 'possible' : 'no'}
        </div>
      </div>

      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-2.5" data-testid="expert-sim-panel">
        <div class="flex items-center justify-between">
          <h3 class="text-[14px] font-semibold">MoE Expert-Cache Simulation</h3>
          <span class="text-[10px] px-1.5 py-0.5 rounded border {provenanceBadgeClass('simulated')}">Simulated</span>
        </div>
        {#if planResult.expert_sim}
          <div class="mono text-[12px] space-y-1">
            <div>
              routing: <span class="text-[var(--success)]">{planResult.expert_sim.active_experts_per_token}/{planResult.expert_sim.total_experts_per_layer} active</span>
              (preserved: {planResult.expert_sim.routing_preserved ? 'true' : 'false'})
            </div>
            <div>
              slots: {planResult.expert_sim.cache_slots} · LRU hit rate: <span class="text-[var(--accent)]">{(planResult.expert_sim.hit_rate * 100).toFixed(1)}%</span>
            </div>
            <div class="text-[11px] text-[var(--text-muted)]">
              PCIe transfer est: {planResult.expert_sim.est_pcie_transfer_ms.toFixed(1)} ms ({planResult.expert_sim.total_bytes_transferred_mib.toFixed(0)} MiB)
            </div>
          </div>
        {:else}
          <div class="text-[12px] text-[var(--text-secondary)]">
            Dense model selected. Pick <span class="mono">Qwen3-30B-A3B MoE</span> or set MoE Experts &gt; 1 to simulate expert-cache policies without altering top-k routing.
          </div>
        {/if}
      </div>

      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-2.5" data-testid="speculative-panel">
        <div class="flex items-center justify-between">
          <h3 class="text-[14px] font-semibold">Speculative Decoding</h3>
          <span class="text-[10px] px-1.5 py-0.5 rounded border {provenanceBadgeClass('simulated')}">Simulated</span>
        </div>
        {#if planResult.speculative_estimate}
          <div class="mono text-[12px] space-y-1">
            <div>
              status:
              <span class={planResult.speculative_enabled ? 'text-[var(--success)]' : 'text-[var(--warning)]'}>
                {planResult.speculative_enabled ? 'Recommended' : 'Not Recommended'}
              </span>
              · speedup: <span class="text-[var(--accent)]">{planResult.speculative_estimate.net_speedup_est.toFixed(2)}x</span>
            </div>
            <div class="text-[11px] text-[var(--text-muted)]">
              E[tok/verify]: {planResult.speculative_estimate.expected_tokens_per_verify.toFixed(2)} · step cost: {planResult.speculative_estimate.est_step_cost_ratio.toFixed(2)}x
            </div>
            {#if planResult.speculative_estimate.warning}
              <div class="text-[11px] text-[var(--warning)]">{planResult.speculative_estimate.warning}</div>
            {/if}
          </div>
        {:else}
          <div class="text-[12px] text-[var(--text-secondary)]">
            Select a Draft Model size above (smaller than target model) to estimate speculative speedup.
          </div>
        {/if}
      </div>
    </div>

    <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-2">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <h2 class="text-[14.5px] font-semibold">Validated Local Backend Configuration (qwen2.5:0.5b)</h2>
        <span class="text-[10.5px] px-2 py-0.5 rounded border {provenanceBadgeClass('measured')}">Loopback · Shield net.request</span>
      </div>
      <div class="grid grid-cols-2 sm:grid-cols-5 gap-2 mono text-[11.5px]">
        <div class="p-2 rounded bg-[var(--bg)] border border-[var(--border)]"><span class="text-[var(--text-muted)]">host:</span> 127.0.0.1</div>
        <div class="p-2 rounded bg-[var(--bg)] border border-[var(--border)]"><span class="text-[var(--text-muted)]">--num-ctx:</span> 2048</div>
        <div class="p-2 rounded bg-[var(--bg)] border border-[var(--border)]"><span class="text-[var(--text-muted)]">--num-predict:</span> 256</div>
        <div class="p-2 rounded bg-[var(--bg)] border border-[var(--border)]"><span class="text-[var(--text-muted)]">parallel:</span> 1</div>
        <div class="p-2 rounded bg-[var(--bg)] border border-[var(--border)]"><span class="text-[var(--text-muted)]">cloud:</span> disabled</div>
      </div>
    </div>

    <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-3">
      <div class="flex items-center justify-between">
        <h2 class="text-[14.5px] font-semibold">Model Fit Matrix ({active.label})</h2>
        <span class="text-[11px] px-2 py-0.5 rounded border {provenanceBadgeClass(active.simulated ? 'simulated' : 'estimated')}">
          {active.simulated ? 'Simulated · Not measured on GPU' : 'Host Baseline'}
        </span>
      </div>
      <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-2.5 text-[12px]">
        {#each modelFits as m}
          <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--bg)] space-y-1">
            <div class="flex items-center justify-between gap-1">
              <span class="font-medium mono text-[11.5px] truncate">{m.name}</span>
              <span class="text-[10px] px-1.5 py-0.5 rounded border {provenanceBadgeClass(m.provenance)}">{m.provenance}</span>
            </div>
            <div class="text-[var(--text-muted)] mono text-[11px]">~{m.reqGib} GiB req · {m.statusText}</div>
            <div class="text-[11px] font-medium {m.fitClass}">
              {m.fitLabel}{m.tokS ? ` · ~${m.tokS.toFixed(0)} tok/s ceiling` : ''}
            </div>
          </div>
        {/each}
      </div>
    </div>

    <QuadBackendPanel />
    <UniversalWorkspacePanel />
  </div>
</div>
