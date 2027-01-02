// SPDX-License-Identifier: Apache-2.0
/**
 * V18.3 Phase 11 — Workspace OS Spatial Canvas Contracts.
 * Adapted from FounderOS Apache-2.0 contracts/canvas/*.json
 * (https://github.com/Bennettxai/FounderOS, commit f44c33bc).
 * Rendered exclusively with Orchestra's Svelte 5 + V17.5 optical liquid glass.
 * Enforces window caps, <=8 KiB props, safe identifiers, and restricted embeds.
 */

export const MAX_CANVAS_WINDOWS = 24;
export const MAX_WINDOW_PROPS_BYTES = 8192;
const SAFE_ID_RE = /^[a-zA-Z0-9][a-zA-Z0-9._-]{0,63}$/;
const BLOCKED_EMBED_SCHEMES = ["file:", "javascript:", "data:", "vbscript:"];

export type CanvasWindowKind =
  | "chat"
  | "jarvis"
  | "terminal"
  | "agent_monitor"
  | "memory"
  | "research"
  | "mission_topology"
  | "burn_telemetry";

export interface SpatialWindowSpec {
  id: string;
  kind: CanvasWindowKind;
  x: number;
  y: number;
  width: number;
  height: number;
  embedUrl?: string;
  props: Record<string, unknown>;
}

export interface SpatialCanvasState {
  projectId: string;
  windows: SpatialWindowSpec[];
}

export function validateSpatialCanvas(state: SpatialCanvasState): { ok: true } | { ok: false; error: string } {
  if (!SAFE_ID_RE.test(state.projectId)) {
    return { ok: false, error: `Invalid projectId '${state.projectId}'` };
  }
  if (state.windows.length > MAX_CANVAS_WINDOWS) {
    return { ok: false, error: `Window count ${state.windows.length} exceeds cap ${MAX_CANVAS_WINDOWS}` };
  }
  const seen = new Set<string>();
  for (const w of state.windows) {
    if (!SAFE_ID_RE.test(w.id) || seen.has(w.id)) {
      return { ok: false, error: `Invalid or duplicate window id '${w.id}'` };
    }
    seen.add(w.id);
    if (w.width < 160 || w.height < 120) {
      return { ok: false, error: `Window '${w.id}' below minimum dimensions` };
    }
    const propBytes = new TextEncoder().encode(JSON.stringify(w.props ?? {})).length;
    if (propBytes > MAX_WINDOW_PROPS_BYTES) {
      return { ok: false, error: `Window '${w.id}' props ${propBytes}B exceeds ${MAX_WINDOW_PROPS_BYTES}B` };
    }
    if (w.embedUrl) {
      const lower = w.embedUrl.trim().toLowerCase();
      if (BLOCKED_EMBED_SCHEMES.some((s) => lower.startsWith(s))) {
        return { ok: false, error: `Window '${w.id}' blocked embed scheme` };
      }
    }
  }
  return { ok: true };
}
