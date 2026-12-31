/**
 * Project Omega — Intel NPU & Quad-Backend Intelligence
 *
 * Extends Orchestra AIE to model four independently configurable computing backends:
 *   1. Intel CPU (`intel-cpu`)
 *   2. Intel NPU (`intel-npu`)
 *   3. Intel integrated GPU (`intel-igpu`)
 *   4. NVIDIA dedicated GPU (`nvidia-dgpu`)
 *
 * Target future hardware: Intel Core Ultra 9 290HX Plus laptops with RTX 5080 / RTX 5090 GPUs.
 *
 * HONESTY INVARIANT:
 * - Current dev host (Intel Iris Xe, 16 GiB RAM) has NO Intel NPU and NO NVIDIA dGPU.
 * - Unmeasured / future hardware metrics MUST carry `provenance: 'hypothetical'` or `'unavailable'`
 *   with `null` telemetry values — never fabricate NPU utilization or performance numbers.
 * - Arbitrary single-model partitioning across Intel NPU, Intel iGPU, and NVIDIA dGPU is NOT
 *   assumed or supported; concurrent execution applies to independent workloads.
 */

export type QuadBackendId = 'intel-cpu' | 'intel-npu' | 'intel-igpu' | 'nvidia-dgpu';

export type MeasurementProvenance = 'measured' | 'hypothetical' | 'unavailable';

export type SchedulingMode = 'auto' | 'manual';

export type PowerPerformanceProfile = 'energy-efficient' | 'balanced' | 'max-performance';

export type QuadWorkloadKind =
  | 'embeddings'
  | 'asr'
  | 'vad'
  | 'classification'
  | 'ocr'
  | 'lightweight-llm'
  | 'background-intelligence'
  | 'vision'
  | 'secondary-inference'
  | 'primary-coding-llm'
  | 'large-llm'
  | 'complex-reasoning'
  | 'multimodal'
  | 'reflex'
  | 'compilation'
  | 'agent-orchestration'
  | 'tokenization'
  | 'model-offloading'
  | 'deterministic-verification';

export type OpenVinoDeviceName = 'CPU' | 'GPU' | 'NPU';

export interface BackendCapability {
  id: QuadBackendId;
  label: string;
  available: boolean;
  enabled: boolean;
  runtime: 'openvino' | 'openvino-genai' | 'cuda-tensorrt-llm' | 'llama-cpp' | 'native-cpu';
  deviceNode: string | null;
  driverPackageHint: string | null;
  dedicatedVramGib: number | null;
  sharedSystemMemory: boolean;
  supportedPrecisions: readonly string[];
  supportedWorkloads: readonly QuadWorkloadKind[];
  maxConcurrent: number;
  provenance: MeasurementProvenance;
  utilizationPct: number | null;
  powerWatts: number | null;
  temperatureC: number | null;
}

export interface QuadSystemProfile {
  id: string;
  label: string;
  osHint: 'cachyos-arch' | 'linux' | 'windows';
  systemRamGib: number;
  provenance: MeasurementProvenance;
  backends: Record<QuadBackendId, BackendCapability>;
  notes: string;
}

export interface OpenVinoDeviceDiscoveryResult {
  runtimeAvailable: boolean;
  openvinoVersion: string | null;
  devices: OpenVinoDeviceName[];
  deviceProperties: Partial<Record<OpenVinoDeviceName, Record<string, string>>>;
  npuDeviceNodePresent: boolean;
  npuRenderGroupAccessible: boolean;
  warnings: string[];
  provenance: MeasurementProvenance;
}

export interface OpenVinoCompiledCacheEntry {
  cacheKey: string;
  modelId: string;
  device: OpenVinoDeviceName;
  precision: string;
  cacheDir: string;
  blobBytes: number;
  compiledAtIso: string;
  hitCount: number;
}

export interface OpenVinoCompatibilityResult {
  compatible: boolean;
  device: OpenVinoDeviceName;
  reason: string;
  fallbackDevice: QuadBackendId | null;
}

export interface OpenVinoInferenceRequest {
  requestId: string;
  modelId: string;
  device: OpenVinoDeviceName;
  workload: QuadWorkloadKind;
  precision: string;
  cacheDir: string;
  signal?: AbortSignal;
}

export interface OpenVinoInferenceResult {
  requestId: string;
  deviceUsed: QuadBackendId;
  cacheHit: boolean;
  cancelled: boolean;
  latencyMs: number | null;
  tokensPerSec: number | null;
  peakMemoryBytes: number | null;
  provenance: MeasurementProvenance;
  fallbackApplied: boolean;
  error: string | null;
}

export interface OpenVinoBackendAdapter {
  discoverDevices(): Promise<OpenVinoDeviceDiscoveryResult>;
  checkModelCompatibility(
    modelId: string,
    workload: QuadWorkloadKind,
    precision: string,
    device: OpenVinoDeviceName
  ): OpenVinoCompatibilityResult;
  getCachedModel(cacheKey: string): OpenVinoCompiledCacheEntry | null;
  compileAndCache(
    modelId: string,
    precision: string,
    device: OpenVinoDeviceName,
    cacheDir: string
  ): Promise<OpenVinoCompiledCacheEntry>;
  infer(request: OpenVinoInferenceRequest): Promise<OpenVinoInferenceResult>;
  cancel(requestId: string): boolean;
}

export interface QuadBackendLabConfig {
  schedulingMode: SchedulingMode;
  profile: PowerPerformanceProfile;
  manualPreferredBackend: QuadBackendId | null;
  npuEnabled: boolean;
  npuModelId: string | null;
  npuWorkloads: QuadWorkloadKind[];
  igpuEnabled: boolean;
  igpuModelId: string | null;
  nvidiaEnabled: boolean;
  nvidiaModelId: string | null;
  cpuThreads: number;
  maxConcurrentPerBackend: Record<QuadBackendId, number>;
  fallbackOrder: QuadBackendId[];
  ovCacheDir: string;
  thermalCeilingC: number;
}

export interface WorkloadScheduleDecision {
  workload: QuadWorkloadKind;
  assignedBackend: QuadBackendId;
  usedFallback: boolean;
  reason: string;
  partitioningAllowed: false;
  provenance: MeasurementProvenance;
}

export interface ConcurrentBatchResult {
  assignments: Array<{
    requestId: string;
    workload: QuadWorkloadKind;
    backend: QuadBackendId;
    queued: boolean;
    usedFallback: boolean;
    reason: string;
  }>;
  activePerBackend: Record<QuadBackendId, number>;
  parallelBackendsUsed: number;
}

export const DEFAULT_NPU_WORKLOADS: readonly QuadWorkloadKind[] = [
  'embeddings',
  'asr',
  'vad',
  'classification',
  'ocr',
  'lightweight-llm',
  'background-intelligence'
];

export const DEFAULT_IGPU_WORKLOADS: readonly QuadWorkloadKind[] = [
  'secondary-inference',
  'vision',
  'lightweight-llm',
  'embeddings',
  'ocr'
];

export const DEFAULT_NVIDIA_WORKLOADS: readonly QuadWorkloadKind[] = [
  'primary-coding-llm',
  'large-llm',
  'complex-reasoning',
  'multimodal',
  'vision',
  'secondary-inference',
  'lightweight-llm'
];

export const DEFAULT_CPU_WORKLOADS: readonly QuadWorkloadKind[] = [
  'reflex',
  'compilation',
  'agent-orchestration',
  'tokenization',
  'model-offloading',
  'deterministic-verification',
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
  'multimodal'
];

export const DEFAULT_QUAD_FALLBACK_ORDER: readonly QuadBackendId[] = [
  'nvidia-dgpu',
  'intel-npu',
  'intel-igpu',
  'intel-cpu'
];

export function createDefaultQuadLabConfig(cpuThreads = 6): QuadBackendLabConfig {
  return {
    schedulingMode: 'auto',
    profile: 'balanced',
    manualPreferredBackend: null,
    npuEnabled: true,
    npuModelId: null,
    npuWorkloads: [...DEFAULT_NPU_WORKLOADS],
    igpuEnabled: true,
    igpuModelId: null,
    nvidiaEnabled: true,
    nvidiaModelId: null,
    cpuThreads: Math.max(1, cpuThreads),
    maxConcurrentPerBackend: {
      'intel-cpu': 2,
      'intel-npu': 1,
      'intel-igpu': 1,
      'nvidia-dgpu': 1
    },
    fallbackOrder: [...DEFAULT_QUAD_FALLBACK_ORDER],
    ovCacheDir: '~/.cache/ai-orchestra/openvino',
    thermalCeilingC: 90
  };
}

export const QUAD_SYSTEM_PROFILES: readonly QuadSystemProfile[] = [
  {
    id: 'dev-iris-xe-16g',
    label: 'Current Dev Host — Intel i5-1235U / Iris Xe (16 GiB RAM)',
    osHint: 'cachyos-arch',
    systemRamGib: 15.3,
    provenance: 'measured',
    notes:
      'Verified current development laptop. No Intel NPU (/dev/accel/accel0 absent) and no NVIDIA dGPU.',
    backends: {
      'intel-cpu': {
        id: 'intel-cpu',
        label: 'Intel Core i5-1235U CPU',
        available: true,
        enabled: true,
        runtime: 'native-cpu',
        deviceNode: null,
        driverPackageHint: null,
        dedicatedVramGib: null,
        sharedSystemMemory: true,
        supportedPrecisions: ['fp32', 'fp16', 'q8_0', 'q4_k_m'],
        supportedWorkloads: DEFAULT_CPU_WORKLOADS,
        maxConcurrent: 2,
        provenance: 'measured',
        utilizationPct: null,
        powerWatts: null,
        temperatureC: null
      },
      'intel-npu': {
        id: 'intel-npu',
        label: 'Intel NPU (absent on host)',
        available: false,
        enabled: false,
        runtime: 'openvino',
        deviceNode: '/dev/accel/accel0',
        driverPackageHint: 'intel-npu-driver intel-npu-compiler openvino-intel-npu-plugin',
        dedicatedVramGib: null,
        sharedSystemMemory: true,
        supportedPrecisions: ['fp16', 'int8', 'int4'],
        supportedWorkloads: DEFAULT_NPU_WORKLOADS,
        maxConcurrent: 1,
        provenance: 'unavailable',
        utilizationPct: null,
        powerWatts: null,
        temperatureC: null
      },
      'intel-igpu': {
        id: 'intel-igpu',
        label: 'Intel Iris Xe iGPU (shared memory)',
        available: true,
        enabled: true,
        runtime: 'openvino',
        deviceNode: '/dev/dri/renderD128',
        driverPackageHint: 'intel-compute-runtime openvino',
        dedicatedVramGib: null,
        sharedSystemMemory: true,
        supportedPrecisions: ['fp16', 'int8', 'q4_k_m'],
        supportedWorkloads: DEFAULT_IGPU_WORKLOADS,
        maxConcurrent: 1,
        provenance: 'measured',
        utilizationPct: null,
        powerWatts: null,
        temperatureC: null
      },
      'nvidia-dgpu': {
        id: 'nvidia-dgpu',
        label: 'NVIDIA Dedicated GPU (absent on host)',
        available: false,
        enabled: false,
        runtime: 'cuda-tensorrt-llm',
        deviceNode: '/dev/nvidia0',
        driverPackageHint: 'nvidia-utils cuda',
        dedicatedVramGib: null,
        sharedSystemMemory: false,
        supportedPrecisions: ['bf16', 'fp16', 'fp8', 'nvfp4', 'q4_k_m'],
        supportedWorkloads: DEFAULT_NVIDIA_WORKLOADS,
        maxConcurrent: 1,
        provenance: 'unavailable',
        utilizationPct: null,
        powerWatts: null,
        temperatureC: null
      }
    }
  },
  {
    id: 'ultra9-290hx-rtx5080-64g',
    label: 'Future Target — Core Ultra 9 290HX Plus + RTX 5080 Laptop (64 GiB RAM)*',
    osHint: 'cachyos-arch',
    systemRamGib: 64,
    provenance: 'hypothetical',
    notes:
      'Hypothetical planning profile ONLY. Actual benchmarks deferred until hardware is acquired.',
    backends: {
      'intel-cpu': {
        id: 'intel-cpu',
        label: 'Intel Core Ultra 9 290HX Plus CPU*',
        available: true,
        enabled: true,
        runtime: 'native-cpu',
        deviceNode: null,
        driverPackageHint: null,
        dedicatedVramGib: null,
        sharedSystemMemory: true,
        supportedPrecisions: ['fp32', 'fp16', 'int8', 'q8_0', 'q4_k_m'],
        supportedWorkloads: DEFAULT_CPU_WORKLOADS,
        maxConcurrent: 2,
        provenance: 'hypothetical',
        utilizationPct: null,
        powerWatts: null,
        temperatureC: null
      },
      'intel-npu': {
        id: 'intel-npu',
        label: 'Intel AI Boost NPU*',
        available: true,
        enabled: true,
        runtime: 'openvino-genai',
        deviceNode: '/dev/accel/accel0',
        driverPackageHint: 'intel-npu-driver intel-npu-compiler openvino openvino-intel-npu-plugin',
        dedicatedVramGib: null,
        sharedSystemMemory: true,
        supportedPrecisions: ['fp16', 'int8', 'int4'],
        supportedWorkloads: DEFAULT_NPU_WORKLOADS,
        maxConcurrent: 1,
        provenance: 'hypothetical',
        utilizationPct: null,
        powerWatts: null,
        temperatureC: null
      },
      'intel-igpu': {
        id: 'intel-igpu',
        label: 'Intel Integrated GPU (Xe)*',
        available: true,
        enabled: true,
        runtime: 'openvino',
        deviceNode: '/dev/dri/renderD128',
        driverPackageHint: 'intel-compute-runtime openvino',
        dedicatedVramGib: null,
        sharedSystemMemory: true,
        supportedPrecisions: ['fp16', 'int8', 'int4'],
        supportedWorkloads: DEFAULT_IGPU_WORKLOADS,
        maxConcurrent: 1,
        provenance: 'hypothetical',
        utilizationPct: null,
        powerWatts: null,
        temperatureC: null
      },
      'nvidia-dgpu': {
        id: 'nvidia-dgpu',
        label: 'NVIDIA RTX 5080 Laptop GPU (16 GiB VRAM)*',
        available: true,
        enabled: true,
        runtime: 'cuda-tensorrt-llm',
        deviceNode: '/dev/nvidia0',
        driverPackageHint: 'nvidia-open-dkms cuda tensorrt',
        dedicatedVramGib: 16,
        sharedSystemMemory: false,
        supportedPrecisions: ['bf16', 'fp16', 'fp8', 'nvfp4', 'q8_0', 'q4_k_m'],
        supportedWorkloads: DEFAULT_NVIDIA_WORKLOADS,
        maxConcurrent: 1,
        provenance: 'hypothetical',
        utilizationPct: null,
        powerWatts: null,
        temperatureC: null
      }
    }
  },
  {
    id: 'ultra9-290hx-rtx5090-64g',
    label: 'Future Target — Core Ultra 9 290HX Plus + RTX 5090 Laptop (64 GiB RAM)*',
    osHint: 'cachyos-arch',
    systemRamGib: 64,
    provenance: 'hypothetical',
    notes:
      'Hypothetical planning profile ONLY. Actual benchmarks deferred until hardware is acquired.',
    backends: {
      'intel-cpu': {
        id: 'intel-cpu',
        label: 'Intel Core Ultra 9 290HX Plus CPU*',
        available: true,
        enabled: true,
        runtime: 'native-cpu',
        deviceNode: null,
        driverPackageHint: null,
        dedicatedVramGib: null,
        sharedSystemMemory: true,
        supportedPrecisions: ['fp32', 'fp16', 'int8', 'q8_0', 'q4_k_m'],
        supportedWorkloads: DEFAULT_CPU_WORKLOADS,
        maxConcurrent: 2,
        provenance: 'hypothetical',
        utilizationPct: null,
        powerWatts: null,
        temperatureC: null
      },
      'intel-npu': {
        id: 'intel-npu',
        label: 'Intel AI Boost NPU*',
        available: true,
        enabled: true,
        runtime: 'openvino-genai',
        deviceNode: '/dev/accel/accel0',
        driverPackageHint: 'intel-npu-driver intel-npu-compiler openvino openvino-intel-npu-plugin',
        dedicatedVramGib: null,
        sharedSystemMemory: true,
        supportedPrecisions: ['fp16', 'int8', 'int4'],
        supportedWorkloads: DEFAULT_NPU_WORKLOADS,
        maxConcurrent: 1,
        provenance: 'hypothetical',
        utilizationPct: null,
        powerWatts: null,
        temperatureC: null
      },
      'intel-igpu': {
        id: 'intel-igpu',
        label: 'Intel Integrated GPU (Xe)*',
        available: true,
        enabled: true,
        runtime: 'openvino',
        deviceNode: '/dev/dri/renderD128',
        driverPackageHint: 'intel-compute-runtime openvino',
        dedicatedVramGib: null,
        sharedSystemMemory: true,
        supportedPrecisions: ['fp16', 'int8', 'int4'],
        supportedWorkloads: DEFAULT_IGPU_WORKLOADS,
        maxConcurrent: 1,
        provenance: 'hypothetical',
        utilizationPct: null,
        powerWatts: null,
        temperatureC: null
      },
      'nvidia-dgpu': {
        id: 'nvidia-dgpu',
        label: 'NVIDIA RTX 5090 Laptop GPU (24 GiB VRAM)*',
        available: true,
        enabled: true,
        runtime: 'cuda-tensorrt-llm',
        deviceNode: '/dev/nvidia0',
        driverPackageHint: 'nvidia-open-dkms cuda tensorrt',
        dedicatedVramGib: 24,
        sharedSystemMemory: false,
        supportedPrecisions: ['bf16', 'fp16', 'fp8', 'nvfp4', 'q8_0', 'q4_k_m'],
        supportedWorkloads: DEFAULT_NVIDIA_WORKLOADS,
        maxConcurrent: 1,
        provenance: 'hypothetical',
        utilizationPct: null,
        powerWatts: null,
        temperatureC: null
      }
    }
  }
];

function isBackendUsable(
  profile: QuadSystemProfile,
  config: QuadBackendLabConfig,
  id: QuadBackendId
): boolean {
  const backend = profile.backends[id];
  if (!backend || !backend.available) return false;
  if (id === 'intel-npu' && !config.npuEnabled) return false;
  if (id === 'intel-igpu' && !config.igpuEnabled) return false;
  if (id === 'nvidia-dgpu' && !config.nvidiaEnabled) return false;
  if (
    backend.temperatureC !== null &&
    backend.temperatureC >= config.thermalCeilingC &&
    id !== 'intel-cpu'
  ) {
    return false;
  }
  return backend.enabled;
}

function preferredOrderForWorkload(
  workload: QuadWorkloadKind,
  config: QuadBackendLabConfig
): QuadBackendId[] {
  if (config.schedulingMode === 'manual' && config.manualPreferredBackend) {
    return [
      config.manualPreferredBackend,
      ...config.fallbackOrder.filter((id) => id !== config.manualPreferredBackend)
    ];
  }

  // CPU-native deterministic/orchestration workloads stay on CPU by default.
  if (
    workload === 'reflex' ||
    workload === 'compilation' ||
    workload === 'agent-orchestration' ||
    workload === 'tokenization' ||
    workload === 'model-offloading' ||
    workload === 'deterministic-verification'
  ) {
    return ['intel-cpu'];
  }

  // Energy-efficient profile strongly favors NPU -> iGPU -> CPU -> NVIDIA.
  if (config.profile === 'energy-efficient') {
    if (
      workload === 'primary-coding-llm' ||
      workload === 'large-llm' ||
      workload === 'complex-reasoning'
    ) {
      return ['nvidia-dgpu', 'intel-igpu', 'intel-cpu'];
    }
    return ['intel-npu', 'intel-igpu', 'intel-cpu', 'nvidia-dgpu'];
  }

  // Max-performance profile favors RTX for heavy workloads while keeping NPU workloads off RTX.
  if (config.profile === 'max-performance') {
    if (
      workload === 'embeddings' ||
      workload === 'asr' ||
      workload === 'vad' ||
      workload === 'classification' ||
      workload === 'ocr' ||
      workload === 'background-intelligence'
    ) {
      return ['intel-npu', 'intel-igpu', 'nvidia-dgpu', 'intel-cpu'];
    }
    return ['nvidia-dgpu', 'intel-igpu', 'intel-npu', 'intel-cpu'];
  }

  // Balanced default routing aligned with hardware strengths.
  if (config.npuWorkloads.includes(workload)) {
    return ['intel-npu', 'intel-igpu', 'intel-cpu', 'nvidia-dgpu'];
  }
  if (workload === 'secondary-inference' || workload === 'vision') {
    return ['intel-igpu', 'nvidia-dgpu', 'intel-cpu'];
  }
  return ['nvidia-dgpu', 'intel-igpu', 'intel-npu', 'intel-cpu'];
}

export function scheduleQuadBackendWorkload(
  workload: QuadWorkloadKind,
  system: QuadSystemProfile,
  config: QuadBackendLabConfig
): WorkloadScheduleDecision {
  const candidates = preferredOrderForWorkload(workload, config);

  for (let i = 0; i < candidates.length; i += 1) {
    const id = candidates[i];
    const backend = system.backends[id];
    if (!isBackendUsable(system, config, id)) continue;
    if (!backend.supportedWorkloads.includes(workload)) continue;
    return {
      workload,
      assignedBackend: id,
      usedFallback: i > 0,
      reason:
        i === 0
          ? `Assigned to primary backend ${id} (${config.profile})`
          : `Fallback from ${candidates[0]} to ${id} (${config.profile})`,
      partitioningAllowed: false,
      provenance: backend.provenance
    };
  }

  return {
    workload,
    assignedBackend: 'intel-cpu',
    usedFallback: true,
    reason: 'All preferred accelerators unavailable or disabled; fell back safely to intel-cpu.',
    partitioningAllowed: false,
    provenance: system.backends['intel-cpu'].provenance
  };
}

export function scheduleConcurrentBatch(
  items: ReadonlyArray<{ requestId: string; workload: QuadWorkloadKind }>,
  system: QuadSystemProfile,
  config: QuadBackendLabConfig
): ConcurrentBatchResult {
  const activePerBackend: Record<QuadBackendId, number> = {
    'intel-cpu': 0,
    'intel-npu': 0,
    'intel-igpu': 0,
    'nvidia-dgpu': 0
  };
  const assignments: ConcurrentBatchResult['assignments'] = [];

  for (const item of items) {
    const decision = scheduleQuadBackendWorkload(item.workload, system, config);
    const limit = config.maxConcurrentPerBackend[decision.assignedBackend] ?? 1;
    const queued = activePerBackend[decision.assignedBackend] >= limit;
    if (!queued) {
      activePerBackend[decision.assignedBackend] += 1;
    }
    assignments.push({
      requestId: item.requestId,
      workload: item.workload,
      backend: decision.assignedBackend,
      queued,
      usedFallback: decision.usedFallback,
      reason: queued
        ? `${decision.reason} (queued: backend concurrency limit ${limit} reached)`
        : decision.reason
    });
  }

  const parallelBackendsUsed = (Object.values(activePerBackend) as number[]).filter(
    (count) => count > 0
  ).length;

  return { assignments, activePerBackend, parallelBackendsUsed };
}

export function validateQuadBackendConfig(config: QuadBackendLabConfig): string[] {
  const errors: string[] = [];
  if (!Number.isInteger(config.cpuThreads) || config.cpuThreads < 1 || config.cpuThreads > 128) {
    errors.push('cpuThreads must be an integer between 1 and 128.');
  }
  if (config.thermalCeilingC < 50 || config.thermalCeilingC > 105) {
    errors.push('thermalCeilingC must be between 50°C and 105°C.');
  }
  if (!config.ovCacheDir || config.ovCacheDir.trim().length === 0) {
    errors.push('ovCacheDir must be a non-empty path.');
  }
  if (!config.fallbackOrder.includes('intel-cpu')) {
    errors.push('fallbackOrder must include intel-cpu as a safe terminal fallback.');
  }
  for (const id of ['intel-cpu', 'intel-npu', 'intel-igpu', 'nvidia-dgpu'] as QuadBackendId[]) {
    const cap = config.maxConcurrentPerBackend[id];
    if (!Number.isInteger(cap) || cap < 1 || cap > 8) {
      errors.push(`maxConcurrentPerBackend.${id} must be between 1 and 8.`);
    }
  }
  return errors;
}

export function checkOpenVinoDeviceCompatibility(
  device: OpenVinoDeviceName,
  workload: QuadWorkloadKind,
  precision: string,
  discovery: OpenVinoDeviceDiscoveryResult
): OpenVinoCompatibilityResult {
  if (!discovery.runtimeAvailable) {
    return {
      compatible: false,
      device,
      reason: 'OpenVINO runtime is not installed or unavailable on this host.',
      fallbackDevice: 'intel-cpu'
    };
  }
  if (!discovery.devices.includes(device)) {
    return {
      compatible: false,
      device,
      reason: `OpenVINO device ${device} was not discovered.`,
      fallbackDevice: device === 'NPU' ? 'intel-igpu' : 'intel-cpu'
    };
  }
  if (device === 'NPU') {
    if (!discovery.npuDeviceNodePresent) {
      return {
        compatible: false,
        device,
        reason: 'Intel NPU device node (/dev/accel/accel0) is absent.',
        fallbackDevice: 'intel-igpu'
      };
    }
    if (!discovery.npuRenderGroupAccessible) {
      return {
        compatible: false,
        device,
        reason: 'User lacks read/write access to /dev/accel/accel0 (add user to render group).',
        fallbackDevice: 'intel-igpu'
      };
    }
    if (
      workload === 'primary-coding-llm' ||
      workload === 'large-llm' ||
      workload === 'complex-reasoning'
    ) {
      return {
        compatible: false,
        device,
        reason: `Workload ${workload} exceeds recommended NPU envelope.`,
        fallbackDevice: 'nvidia-dgpu'
      };
    }
    if (!['fp16', 'int8', 'int4'].includes(precision.toLowerCase())) {
      return {
        compatible: false,
        device,
        reason: `Precision ${precision} is unsupported on NPU (expected fp16, int8, or int4).`,
        fallbackDevice: 'intel-igpu'
      };
    }
  }
  return {
    compatible: true,
    device,
    reason: `Compatible with OpenVINO ${device} (${precision}).`,
    fallbackDevice: null
  };
}
