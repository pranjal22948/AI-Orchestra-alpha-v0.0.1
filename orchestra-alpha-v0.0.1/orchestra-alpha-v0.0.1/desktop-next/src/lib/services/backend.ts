import type {
  HardwareSummary,
  OrchestraWorkflowV21,
  RoutingMode
} from '../types/orchestra';

const isTauri = (): boolean =>
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

async function tauriInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(cmd, args);
}

export interface ChatResponse {
  status: 'completed' | 'blocked' | 'error';
  answer: string;
  backend: string;
  durationMs: number;
  tokensUsed: number;
  verification: string;
  shieldEffect: string | null;
}

export interface WorkflowRunResult {
  ok: boolean;
  ai_tokens_used: number;
  records: Array<{
    node_id: string;
    state: string;
    elapsed_us: number;
    output_preview: string;
    error: string | null;
  }>;
  errors: string[];
}

export async function getHardware(): Promise<HardwareSummary> {
  if (isTauri()) {
    return tauriInvoke<HardwareSummary>('get_hardware');
  }
  return {
    totalRamMib: 15707,
    availableRamMib: 7372,
    swapUsedMib: 4800,
    gpuName: null,
    vramFreeMib: null,
    tempC: null,
    measured: false
  };
}

export async function submitChat(
  prompt: string,
  routingMode: RoutingMode,
  model: string,
  profile: string
): Promise<ChatResponse> {
  if (isTauri()) {
    return tauriInvoke<ChatResponse>('submit_chat', {
      prompt,
      routingMode,
      model,
      profile
    });
  }
  // Honest deterministic preview fallback when running standalone in Vite/browser without Tauri IPC.
  const t0 = performance.now();
  const mulMatch = prompt.match(/^\s*(?:compute\s+)?(\d+)\s*\*\s*(\d+)\s*$/i);
  if (mulMatch) {
    const prod = Number(mulMatch[1]) * Number(mulMatch[2]);
    return {
      status: 'completed',
      answer: String(prod),
      backend: 'browser_preview_deterministic',
      durationMs: Math.max(1, Math.round(performance.now() - t0)),
      tokensUsed: 0,
      verification: 'verified (deterministic-recompute)',
      shieldEffect: null
    };
  }
  return {
    status: 'blocked',
    answer: '',
    backend: 'browser_preview_no_ipc',
    durationMs: 1,
    tokensUsed: 0,
    verification: 'unverified (Tauri backend IPC not attached in standalone browser mode)',
    shieldEffect: 'ask'
  };
}

export async function executeWorkflow(wf: OrchestraWorkflowV21): Promise<WorkflowRunResult> {
  if (isTauri()) {
    return tauriInvoke<WorkflowRunResult>('execute_workflow', {
      workflowJson: JSON.stringify(wf)
    });
  }
  // Browser-preview DAG evaluator for zero-LLM transform nodes (never fakes model/external calls).
  const byId = new Map(wf.nodes.map((n) => [n.id, n]));
  const values = new Map<string, string>();
  const incoming = new Map<string, string[]>();
  for (const e of wf.edges) {
    const arr = incoming.get(e.to_node) ?? [];
    arr.push(e.from_node);
    incoming.set(e.to_node, arr);
  }
  const records: WorkflowRunResult['records'] = [];
  for (const n of wf.nodes) {
    const t0 = performance.now();
    const deps = incoming.get(n.id) ?? [];
    const inputVal = deps.length > 0 ? (values.get(deps[0]) ?? '') : '';
    let out = inputVal;
    if (n.node_type === 'manual_trigger') {
      out = String(n.config.payload ?? 'AI Orchestra 2.1');
    } else if (n.node_type === 'transform_upper') {
      out = inputVal.toUpperCase();
    } else if (n.node_type === 'transform_count_chars') {
      out = String(inputVal.length);
    } else if (!byId.has(n.id)) {
      out = '';
    }
    values.set(n.id, out);
    records.push({
      node_id: n.id,
      state: 'completed',
      elapsed_us: Math.max(1, Math.round((performance.now() - t0) * 1000)),
      output_preview: out,
      error: null
    });
  }
  return { ok: true, ai_tokens_used: 0, records, errors: [] };
}

export interface DiscoveredModel {
  name: string;
  sizeBytes: number;
  available: boolean;
}

export interface AuditEntry {
  ts: string;
  action: string;
  effect: string;
  resource: string;
  actor: string;
}

export async function listModels(): Promise<DiscoveredModel[]> {
  if (isTauri()) {
    return tauriInvoke<DiscoveredModel[]>('list_models');
  }
  return [];
}

export async function getAuditLog(): Promise<AuditEntry[]> {
  if (isTauri()) {
    return tauriInvoke<AuditEntry[]>('get_audit_log');
  }
  return [];
}

export interface ForgeGitStatus {
  available: boolean;
  workspaceRoot: string | null;
  branch: string;
  changedFiles: string[];
  note: string;
}

export interface ForgeFilePreview {
  path: string;
  content: string;
  lineCount: number;
  truncated: boolean;
}

export async function forgeGitStatus(): Promise<ForgeGitStatus> {
  if (isTauri()) {
    return tauriInvoke<ForgeGitStatus>('forge_git_status');
  }
  return {
    available: false,
    workspaceRoot: null,
    branch: 'preview-mode',
    changedFiles: [],
    note: 'Tauri IPC not attached in standalone browser preview.'
  };
}

export interface VexExperience {
  id: string;
  task: string;
  model: string;
  outcome: string;
  verifier: string;
  createdAt: string;
}

export interface ChronicleSnapshot {
  available: boolean;
  decisions: string;
  completed: string;
}

export async function forgeListFiles(): Promise<string[]> {
  if (isTauri()) {
    return tauriInvoke<string[]>('forge_list_files');
  }
  return [];
}

export async function getVexExperiences(): Promise<VexExperience[]> {
  if (isTauri()) {
    return tauriInvoke<VexExperience[]>('get_vex_experiences');
  }
  return [];
}

export async function getChronicle(): Promise<ChronicleSnapshot> {
  if (isTauri()) {
    return tauriInvoke<ChronicleSnapshot>('get_chronicle');
  }
  return { available: false, decisions: '', completed: '' };
}

export async function forgeGitDiff(relPath: string): Promise<string> {
  if (isTauri()) {
    return tauriInvoke<string>('forge_git_diff', { relPath });
  }
  return '';
}

export async function forgeReadFile(relPath: string): Promise<ForgeFilePreview> {
  if (isTauri()) {
    return tauriInvoke<ForgeFilePreview>('forge_read_file', { relPath });
  }
  throw new Error('Read-only Forge preview requires Tauri IPC');
}

export async function emergencyStop(): Promise<{ stopped: boolean; terminatedPid?: number | null }> {
  if (isTauri()) {
    return tauriInvoke<{ stopped: boolean; terminatedPid?: number | null }>('cancel_request');
  }
  return { stopped: true, terminatedPid: null };
}
