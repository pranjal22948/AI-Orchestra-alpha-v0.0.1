// Development & QA frame-interval probe & bounded telemetry ring buffer.
// Note: rAF intervals are proxy timings, not physical GPU presentation or input-to-photon latency.
export interface FrameReport {
  samples: number[];
  median: number | null;
  p95: number | null;
  p99: number | null;
  estimatedMissed: number;
  refreshHz: number;
}

export interface PresentationEnvironment {
  mode: 'software_proxy' | 'native_hardware_or_unknown';
  renderer: string | null;
  note: string;
}

export interface WorkloadFrameReport extends FrameReport {
  workload: 'idle' | 'interactive';
  environment: PresentationEnvironment;
  startedAt: string;
}

/**
 * Fixed-capacity ring buffer preventing unbounded telemetry memory growth.
 */
export class BoundedRingBuffer<T> {
  private readonly maxCapacity: number;
  private buffer: T[] = [];

  constructor(capacity: number) {
    if (!Number.isInteger(capacity) || capacity <= 0) {
      throw new Error('Ring buffer capacity must be a positive integer');
    }
    this.maxCapacity = capacity;
  }

  get capacity(): number {
    return this.maxCapacity;
  }

  get length(): number {
    return this.buffer.length;
  }

  push(item: T): void {
    if (this.buffer.length >= this.maxCapacity) {
      this.buffer.shift();
    }
    this.buffer.push(item);
  }

  items(): T[] {
    return [...this.buffer];
  }

  tail(limit: number): T[] {
    if (limit <= 0) return [];
    return this.buffer.slice(-limit);
  }

  clear(): void {
    this.buffer = [];
  }
}

export function classifyRendererString(renderer: string | null): PresentationEnvironment {
  if (!renderer) {
    return {
      mode: 'native_hardware_or_unknown',
      renderer: null,
      note: 'rAF timing measures browser compositor intervals only (hardware vs Xvfb scanout unverified from JS).'
    };
  }
  const lower = renderer.toLowerCase();
  const isSoftware =
    lower.includes('llvmpipe') ||
    lower.includes('softpipe') ||
    lower.includes('swiftshader') ||
    lower.includes('software') ||
    lower.includes('mesa x11');
  if (isSoftware) {
    return {
      mode: 'software_proxy',
      renderer,
      note: `Software GL proxy detected (${renderer}; e.g. Xvfb LIBGL_ALWAYS_SOFTWARE=1) — NOT native GPU presentation.`
    };
  }
  return {
    mode: 'native_hardware_or_unknown',
    renderer,
    note: `Compositor rAF proxy on ${renderer} (still measures JS/WebKit rAF intervals, not physical photon latency).`
  };
}

export function detectPresentationEnvironment(): PresentationEnvironment {
  if (typeof document === 'undefined') {
    return classifyRendererString(null);
  }
  try {
    const canvas = document.createElement('canvas');
    const gl = canvas.getContext('webgl') || canvas.getContext('experimental-webgl');
    if (gl && 'getParameter' in gl) {
      const ext = (gl as WebGLRenderingContext).getExtension('WEBGL_debug_renderer_info');
      const renderer = ext
        ? String((gl as WebGLRenderingContext).getParameter(ext.UNMASKED_RENDERER_WEBGL))
        : String((gl as WebGLRenderingContext).getParameter((gl as WebGLRenderingContext).RENDERER));
      return classifyRendererString(renderer || null);
    }
  } catch {
    // WebGL may be unavailable in headless environments
  }
  return classifyRendererString(null);
}

export function summarizeFrameSamples(samples: readonly number[], refreshHz = 60): FrameReport {
  if (!Number.isFinite(refreshHz) || refreshHz <= 0) {
    throw new Error('Invalid refreshHz bound');
  }
  const sorted = [...samples].sort((a, b) => a - b);
  const q = (p: number) => (sorted.length ? sorted[Math.ceil(p * sorted.length) - 1] : null);
  const budgetMs = 1000 / refreshHz;
  const estimatedMissed = sorted.reduce(
    (n, t) => n + Math.max(0, Math.round(t / budgetMs) - 1),
    0
  );
  return {
    samples: [...samples],
    median: q(0.5),
    p95: q(0.95),
    p99: q(0.99),
    estimatedMissed,
    refreshHz
  };
}

export function measureFrames(
  durationMs = 3000,
  refreshHz = 60,
  signal?: AbortSignal,
  onTick?: (frameIndex: number, dtMs: number) => void
): Promise<FrameReport> {
  if (
    !Number.isFinite(durationMs) ||
    durationMs <= 0 ||
    durationMs > 30000 ||
    !Number.isFinite(refreshHz) ||
    refreshHz <= 0
  ) {
    throw new Error('Invalid measurement bounds');
  }
  return new Promise((resolve, reject) => {
    const samples: number[] = [];
    let prev: number | undefined;
    let id = 0;
    let done = false;
    let frameIdx = 0;
    const start = performance.now();
    const cleanup = () => {
      cancelAnimationFrame(id);
      clearTimeout(timer);
      signal?.removeEventListener('abort', abort);
    };
    const abort = () => {
      if (done) return;
      done = true;
      cleanup();
      reject(new Error('Measurement cancelled or timed out'));
    };
    const timer = setTimeout(abort, durationMs + 2000);
    const finish = () => {
      if (done) return;
      done = true;
      cleanup();
      resolve(summarizeFrameSamples(samples, refreshHz));
    };
    const tick = (t: number) => {
      if (done) return;
      if (prev !== undefined) {
        const dt = t - prev;
        samples.push(dt);
        onTick?.(frameIdx, dt);
        frameIdx += 1;
      }
      prev = t;
      if (t - start >= durationMs) finish();
      else id = requestAnimationFrame(tick);
    };
    signal?.addEventListener('abort', abort, { once: true });
    if (signal?.aborted) abort();
    else id = requestAnimationFrame(tick);
  });
}

export async function measureWorkloadFrames(
  workload: 'idle' | 'interactive',
  durationMs = 2000,
  refreshHz = 60,
  onWorkloadTick?: (frameIndex: number) => void,
  signal?: AbortSignal
): Promise<WorkloadFrameReport> {
  const environment = detectPresentationEnvironment();
  const report = await measureFrames(
    durationMs,
    refreshHz,
    signal,
    workload === 'interactive' ? (idx) => onWorkloadTick?.(idx) : undefined
  );
  return {
    ...report,
    workload,
    environment,
    startedAt: new Date().toISOString()
  };
}
