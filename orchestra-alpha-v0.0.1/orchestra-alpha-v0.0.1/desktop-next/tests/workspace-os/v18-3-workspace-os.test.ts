// SPDX-License-Identifier: Apache-2.0
import { describe, it, expect } from "vitest";
import { projectAuthoritativeGraph, type AuthoritativeGraphNode, type AuthoritativeGraphEdge } from "../../src/lib/workspace-os/graphViews";
import { aggregateModelCallTraces } from "../../src/lib/workspace-os/burnModel";
import { validateSpatialCanvas, MAX_WINDOW_PROPS_BYTES } from "../../src/lib/workspace-os/canvasContract";

describe("V18.3 Phase 9: One Graph, Four Views", () => {
  const nodes: AuthoritativeGraphNode[] = [
    { id: "m1", label: "SQLite WAL", kind: "memory", verified: true },
    { id: "d1", label: "Spec Doc", kind: "document" },
    { id: "s1", label: "Context Fold", kind: "skill" },
    { id: "t1", label: "MCP Memory", kind: "tool" },
    { id: "mod1", label: "qwen2.5-coder:3b", kind: "model" },
    { id: "dev1", label: "Intel i5-1235U", kind: "device" },
    { id: "ag1", label: "Strategic Brain", kind: "agent" },
    { id: "tsk1", label: "Verify Patch", kind: "task", verified: true },
  ];
  const edges: AuthoritativeGraphEdge[] = [
    { source: "m1", target: "d1", relation: "cites" },
    { source: "s1", target: "t1", relation: "uses" },
    { source: "mod1", target: "dev1", relation: "runs_on" },
    { source: "ag1", target: "tsk1", relation: "executes" },
    { source: "ag1", target: "m1", relation: "reads" },
  ];

  it("projects all four authoritative views cleanly over one graph", () => {
    const k = projectAuthoritativeGraph("knowledge", nodes, edges);
    expect(k.nodes.map((n) => n.id)).toEqual(["m1", "d1"]);
    expect(k.edges).toHaveLength(1);

    const sk = projectAuthoritativeGraph("skills", nodes, edges);
    expect(sk.nodes.map((n) => n.id)).toEqual(["s1", "t1"]);
    expect(sk.edges).toHaveLength(1);

    const bp = projectAuthoritativeGraph("system_blueprint", nodes, edges);
    expect(bp.nodes.map((n) => n.id)).toEqual(["mod1", "dev1"]);
    expect(bp.edges).toHaveLength(1);

    const topo = projectAuthoritativeGraph("live_mission_topology", nodes, edges);
    expect(topo.nodes.map((n) => n.id)).toEqual(["ag1", "tsk1"]);
    expect(topo.edges).toHaveLength(1);
  });
});

describe("V18.3 Phase 10: Token Burn Telemetry Model", () => {
  it("aggregates real ModelCallTrace records by model, agent, mission, and overhead", () => {
    const summary = aggregateModelCallTraces([
      { mission_id: "m1", agent_id: "opic", role: "opic_compiler", model: "qwen2.5-coder:1.5b", prompt_tokens: 100, eval_tokens: 40, wall_ms: 420.5, context_budget_tokens: 500 },
      { mission_id: "m1", agent_id: "planner", role: "strategic_planner", model: "qwen2.5-coder:3b", prompt_tokens: 200, eval_tokens: 80, wall_ms: 1100.2, context_budget_tokens: 500 },
      { mission_id: "m1", agent_id: "verifier", role: "verifier", model: "qwen2.5-coder:3b", prompt_tokens: 150, eval_tokens: 30, wall_ms: 600.0, context_budget_tokens: 500 },
    ]);
    expect(summary.total_tokens).toBe(600);
    expect(summary.overhead_tokens.opic_compilation).toBe(140);
    expect(summary.overhead_tokens.strategic_planning).toBe(280);
    expect(summary.overhead_tokens.verification).toBe(180);
    expect(summary.by_model["qwen2.5-coder:3b"].calls).toBe(2);
    expect(summary.context_budget_utilization_pct).toBe(40.0);
  });
});

describe("V18.3 Phase 11: Spatial Canvas Contracts", () => {
  it("enforces window caps, <=8KiB props, safe ids, and blocks file:// embeds", () => {
    expect(
      validateSpatialCanvas({
        projectId: "orchestra-main",
        windows: [{ id: "win-1", kind: "chat", x: 0, y: 0, width: 640, height: 480, props: { tab: "main" } }],
      }),
    ).toEqual({ ok: true });

    const oversized = validateSpatialCanvas({
      projectId: "orchestra-main",
      windows: [{ id: "win-big", kind: "terminal", x: 0, y: 0, width: 640, height: 480, props: { blob: "a".repeat(MAX_WINDOW_PROPS_BYTES + 10) } }],
    });
    expect(oversized.ok).toBe(false);

    const fileEmbed = validateSpatialCanvas({
      projectId: "orchestra-main",
      windows: [{ id: "win-evil", kind: "research", x: 0, y: 0, width: 640, height: 480, embedUrl: "file:///etc/passwd", props: {} }],
    });
    expect(fileEmbed.ok).toBe(false);
  });
});
