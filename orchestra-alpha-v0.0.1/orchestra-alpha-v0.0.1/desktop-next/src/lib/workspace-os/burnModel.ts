// SPDX-License-Identifier: Apache-2.0
/**
 * V18.3 Phase 10 — Token Consumption & Overhead Telemetry Model.
 * Pure mathematical aggregation adapted from FounderOS Apache-2.0 burn math
 * (https://github.com/Bennettxai/FounderOS, commit f44c33bc, web/src/modules/burn/model.ts)
 * with ZERO proprietary Glass dependencies.
 * Wired strictly to real Orchestra `ModelCallTrace` records.
 */

export interface ModelCallTraceRecord {
  mission_id: string;
  agent_id: string;
  role: "opic_compiler" | "strategic_planner" | "worker" | "verifier" | "strategic_synthesis" | "direct";
  model: string;
  prompt_tokens: number;
  eval_tokens: number;
  wall_ms: number;
  context_budget_tokens?: number;
}

export interface BurnSummary {
  total_prompt_tokens: number;
  total_eval_tokens: number;
  total_tokens: number;
  total_wall_ms: number;
  by_model: Record<string, { prompt_tokens: number; eval_tokens: number; calls: number; wall_ms: number }>;
  by_agent: Record<string, { prompt_tokens: number; eval_tokens: number; calls: number; wall_ms: number }>;
  by_mission: Record<string, { prompt_tokens: number; eval_tokens: number; calls: number; wall_ms: number }>;
  overhead_tokens: {
    opic_compilation: number;
    strategic_planning: number;
    verification: number;
  };
  context_budget_utilization_pct: number;
}

export function aggregateModelCallTraces(traces: readonly ModelCallTraceRecord[]): BurnSummary {
  const by_model: BurnSummary["by_model"] = {};
  const by_agent: BurnSummary["by_agent"] = {};
  const by_mission: BurnSummary["by_mission"] = {};
  const overhead = { opic_compilation: 0, strategic_planning: 0, verification: 0 };

  let total_prompt_tokens = 0;
  let total_eval_tokens = 0;
  let total_wall_ms = 0;
  let budgetSum = 0;
  let usedUnderBudget = 0;

  for (const t of traces) {
    const p = Math.max(0, Math.floor(t.prompt_tokens));
    const e = Math.max(0, Math.floor(t.eval_tokens));
    const w = Math.max(0, t.wall_ms);
    total_prompt_tokens += p;
    total_eval_tokens += e;
    total_wall_ms += w;

    for (const [bucket, key] of [
      [by_model, t.model],
      [by_agent, t.agent_id],
      [by_mission, t.mission_id],
    ] as const) {
      bucket[key] ??= { prompt_tokens: 0, eval_tokens: 0, calls: 0, wall_ms: 0 };
      bucket[key].prompt_tokens += p;
      bucket[key].eval_tokens += e;
      bucket[key].calls += 1;
      bucket[key].wall_ms += w;
    }

    if (t.role === "opic_compiler") overhead.opic_compilation += p + e;
    else if (t.role === "strategic_planner") overhead.strategic_planning += p + e;
    else if (t.role === "verifier") overhead.verification += p + e;

    if (t.context_budget_tokens && t.context_budget_tokens > 0) {
      budgetSum += t.context_budget_tokens;
      usedUnderBudget += p + e;
    }
  }

  return {
    total_prompt_tokens,
    total_eval_tokens,
    total_tokens: total_prompt_tokens + total_eval_tokens,
    total_wall_ms: Math.round(total_wall_ms * 10) / 10,
    by_model,
    by_agent,
    by_mission,
    overhead_tokens: overhead,
    context_budget_utilization_pct:
      budgetSum > 0 ? Math.round((usedUnderBudget / budgetSum) * 1000) / 10 : 0,
  };
}
