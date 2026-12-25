// Development & QA frame-interval probe.
// Note: rAF intervals are proxy timings, not physical GPU presentation or input-to-photon latency.
export interface FrameReport {
  samples: number[];
  median: number | null;
  p95: number | null;
  p99: number | null;
  estimatedMissed: number;
  refreshHz: number;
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
  signal?: AbortSignal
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
      if (prev !== undefined) samples.push(t - prev);
      prev = t;
      if (t - start >= durationMs) finish();
      else id = requestAnimationFrame(tick);
    };
    signal?.addEventListener('abort', abort, { once: true });
    if (signal?.aborted) abort();
    else id = requestAnimationFrame(tick);
  });
}
