import type {
  HardwareSummary,
  OrchestraWorkflowV21,
  ProcessTelemetry,
  RelayHandoffRequest,
  RoutingMode
} from '../types/orchestra';

const isTauri = (): boolean =>
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

async function tauriInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(cmd, args);
}

export interface ChatTokenEvent {
  requestId?: string;
  conversationId?: string | null;
  text: string;
}

export interface ChatResponse {
  status: 'completed' | 'blocked' | 'error' | 'cancelled';
  answer: string;
  backend: string;
  durationMs: number;
  tokensUsed: number | null;
  verification: string;
  shieldEffect: string | null;
  requestId?: string;
  conversationId?: string | null;
  intent?: string;
  tokenBudget?: number;
  truncated?: boolean;
  toolCalls?: Array<{ tool: string; status: string; detail: string; duration_ms?: number }>;
  sources?: Array<{ title: string; url: string; snippet?: string; provider?: string; verified?: boolean }>;
  admission?: {
    admitted?: boolean;
    workload_class?: string;
    available_ram_mib?: number;
    required_floor_mib?: number;
    reason?: string;
  };
  memoriesUsed?: string[];
}

export interface CancelRequestResult {
  stopped: boolean;
  terminatedPid?: number | null;
  terminatedPids?: number[];
  remainingActive?: number;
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
  valid?: boolean;
  cancelled?: boolean;
  timed_out?: boolean;
  workflow_id?: string;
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
  profile: string,
  options?: {
    requestId?: string;
    conversationId?: string;
    history?: Array<{ role: string; content: string }>;
  }
): Promise<ChatResponse> {
  if (isTauri()) {
    return tauriInvoke<ChatResponse>('submit_chat', {
      prompt,
      routingMode,
      model,
      profile,
      ...(options?.requestId ? { requestId: options.requestId } : {}),
      ...(options?.conversationId ? { conversationId: options.conversationId } : {}),
      ...(options?.history ? { history: options.history } : {})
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

export async function executeWorkflow(
  wf: OrchestraWorkflowV21,
  options?: { requestId?: string; deadlineMs?: number; approvalToken?: string }
): Promise<WorkflowRunResult> {
  if (isTauri()) {
    return tauriInvoke<WorkflowRunResult>('execute_workflow', {
      workflowJson: JSON.stringify(wf),
      ...(options?.requestId ? { requestId: options.requestId } : {}),
      ...(options?.deadlineMs !== undefined ? { deadlineMs: options.deadlineMs } : {}),
      ...(options?.approvalToken ? { approvalToken: options.approvalToken } : {})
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
  strategy?: string;
  evidence?: string;
  tokens?: number | null;
  latencyMs?: number | null;
  prevHash?: string;
  entryHash?: string;
  status?: string;
  statusReason?: string;
  projectId?: string | null;
  supersedesId?: number | string | null;
  revision?: number;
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

export interface MemoryTierStatus {
  tier: string;
  label: string;
  owner: string;
  status: string;
  bytesUsed: number | null;
  detail: string;
}

export interface GgufMetadata {
  modelName: string;
  ggufVersion: number;
  architecture: string | null;
  name: string | null;
  tensorCount: number;
  blockCount: number | null;
  contextLength: number | null;
  embeddingLength: number | null;
  kvHeads: number | null;
  headDim?: number | null;
  expertCount: number | null;
  expertUsedCount: number | null;
  tokenizerModel: string | null;
  fileTypeId?: number | null;
  fileType?: string | null;
  blobBytes: number;
}

export interface SentinelDiagnostics {
  runningAsRoot: boolean;
  sentinelMode: string;
  strictSandboxMode: boolean;
  bwrapInstalled: boolean;
  bwrapVersion: string | null;
  bwrapProbeOk: boolean;
  podmanInstalled: boolean;
  polkitPresent: boolean;
  auditChainPresent: boolean;
  matrix?: Array<{
    id: string;
    layer: string;
    state: string;
    enforced: boolean;
    note: string;
  }>;
  note: string;
}

export async function getVexExperiences(): Promise<VexExperience[]> {
  if (isTauri()) {
    return tauriInvoke<VexExperience[]>('get_vex_experiences');
  }
  return [];
}

export async function searchVexExperiences(
  query: string,
  options?: { outcome?: string; model?: string; projectId?: string; limit?: number }
): Promise<VexExperience[]> {
  if (isTauri()) {
    return tauriInvoke<VexExperience[]>('search_vex_experiences', {
      query,
      ...(options?.outcome && options.outcome !== 'all' ? { outcome: options.outcome } : {}),
      ...(options?.model && options.model !== 'all' ? { model: options.model } : {}),
      ...(options?.projectId && options.projectId !== 'all' ? { projectId: options.projectId } : {}),
      ...(options?.limit ? { limit: options.limit } : {})
    });
  }
  return [];
}

export async function getVexStats(): Promise<Record<string, unknown>> {
  if (isTauri()) {
    return tauriInvoke<Record<string, unknown>>('get_vex_stats');
  }
  return { available: false, total: 0 };
}

export async function evictMemoryFabric(): Promise<Record<string, unknown>> {
  if (isTauri()) {
    return tauriInvoke<Record<string, unknown>>('evict_memory_fabric');
  }
  return { available: false, evicted: 0, remaining_entries: 0, total_bytes: 0, budget_bytes: 0 };
}

export async function verifyMemoryFabric(): Promise<Record<string, unknown>> {
  if (isTauri()) {
    return tauriInvoke<Record<string, unknown>>('verify_memory_fabric');
  }
  return { available: false, valid_entries: 0, invalid_entries: [], all_valid: true };
}

export async function computeAiePlan(req: Record<string, unknown>): Promise<Record<string, unknown>> {
  if (isTauri()) {
    return tauriInvoke<Record<string, unknown>>('compute_aie_plan', { req });
  }
  throw new Error('compute_aie_plan requires native Tauri IPC');
}

export async function buildRelayHandoff(req: RelayHandoffRequest): Promise<Record<string, unknown>> {
  if (isTauri()) {
    return tauriInvoke<Record<string, unknown>>('build_relay_handoff', { req });
  }
  throw new Error('build_relay_handoff requires native Tauri IPC');
}

export async function getProcessTelemetry(): Promise<ProcessTelemetry> {
  if (isTauri()) {
    return tauriInvoke<ProcessTelemetry>('get_process_telemetry');
  }
  return { rootPid: null, processCount: null, rssMib: null, pssMib: null, children: [] };
}

export async function forgeWriteFile(
  relPath: string,
  content: string,
  approvalId: string,
  nonce?: string
): Promise<{ written: boolean; path: string; bytes: number; sha256: string }> {
  if (isTauri()) {
    return tauriInvoke('forge_write_file', {
      relPath,
      content,
      approvalId,
      ...(nonce ? { nonce } : {})
    });
  }
  throw new Error('Shield-gated Forge write requires native Tauri IPC');
}

export async function forgeGitStage(
  relPaths: string[],
  approvalId: string,
  nonce?: string
): Promise<{ staged: boolean; paths: string[] }> {
  if (isTauri()) {
    return tauriInvoke('forge_git_stage', {
      relPaths,
      approvalId,
      ...(nonce ? { nonce } : {})
    });
  }
  throw new Error('Shield-gated git stage requires native Tauri IPC');
}

export async function forgeGitCommit(
  message: string,
  approvalId: string,
  nonce?: string
): Promise<{ committed: boolean; message: string }> {
  if (isTauri()) {
    return tauriInvoke('forge_git_commit', {
      message,
      approvalId,
      ...(nonce ? { nonce } : {})
    });
  }
  throw new Error('Shield-gated git commit requires native Tauri IPC');
}

export async function requestShieldApproval(
  action: string,
  resource: string,
  scope: string,
  contentSha256: string | null,
  reversible: boolean
): Promise<Record<string, unknown>> {
  if (isTauri()) {
    return tauriInvoke('request_shield_approval', {
      action,
      resource,
      scope,
      contentSha256,
      reversible
    });
  }
  throw new Error('Shield approval requests require native Tauri IPC');
}

export async function resolveShieldApproval(
  approvalId: string,
  decision: 'approve' | 'deny',
  reason?: string
): Promise<Record<string, unknown>> {
  if (isTauri()) {
    return tauriInvoke('resolve_shield_approval', {
      approvalId,
      decision,
      ...(reason ? { reason } : {})
    });
  }
  throw new Error('Shield approval resolution requires native Tauri IPC');
}

export async function listShieldApprovals(): Promise<Record<string, unknown>> {
  if (isTauri()) {
    return tauriInvoke('list_shield_approvals');
  }
  return { emergency_stopped: false, records: [] };
}

export async function revokeShieldApproval(
  approvalId: string,
  reason?: string
): Promise<Record<string, unknown>> {
  if (isTauri()) {
    return tauriInvoke('revoke_shield_approval', {
      approvalId,
      ...(reason ? { reason } : {})
    });
  }
  throw new Error('Shield approval revocation requires native Tauri IPC');
}

export async function vaultListHandles(): Promise<Record<string, unknown>> {
  if (isTauri()) {
    return tauriInvoke('vault_list_handles');
  }
  return { handles: [], leases: [] };
}

export async function vaultIssueLease(
  handle: string,
  scope: string,
  sessionId: string,
  operation: string,
  ttlSecs = 60
): Promise<Record<string, unknown>> {
  if (isTauri()) {
    return tauriInvoke('vault_issue_lease', { handle, scope, sessionId, operation, ttlSecs });
  }
  throw new Error('Vault IPC requires native Tauri runtime');
}

export async function vaultVerifyLease(
  leaseId: string,
  scope: string,
  sessionId: string,
  operation: string,
  nonce: string
): Promise<Record<string, unknown>> {
  if (isTauri()) {
    return tauriInvoke('vault_verify_lease', { leaseId, scope, sessionId, operation, nonce });
  }
  throw new Error('Vault IPC requires native Tauri runtime');
}

export async function vaultRevokeLease(leaseId: string): Promise<Record<string, unknown>> {
  if (isTauri()) {
    return tauriInvoke('vault_revoke_lease', { leaseId });
  }
  throw new Error('Vault IPC requires native Tauri runtime');
}

export async function getNexusStatus(): Promise<Record<string, unknown>> {
  if (isTauri()) {
    return tauriInvoke('get_nexus_status');
  }
  return { nexus: 'orchestra-nexus/2.0', verified_end_to_end: false };
}

export async function getEchoLensCapabilities(): Promise<Record<string, unknown>> {
  if (isTauri()) {
    return tauriInvoke('get_echo_lens_capabilities');
  }
  return { echo: { enabled: false }, lens: { enabled: false } };
}

export async function getMemoryFabricSummary(): Promise<MemoryTierStatus[]> {
  if (isTauri()) {
    return tauriInvoke<MemoryTierStatus[]>('get_memory_fabric_summary');
  }
  return [
    { tier: 'L1', label: 'GPU VRAM', owner: 'Inference Runtime', status: 'engine-owned', bytesUsed: null, detail: 'Engine-managed.' },
    { tier: 'L2', label: 'System RAM', owner: 'Host & Runtime', status: 'engine-owned', bytesUsed: null, detail: 'Governor-guarded.' },
    { tier: 'L3', label: 'Local NVMe / Data Root', owner: 'VEX + Shield', status: 'preview', bytesUsed: 0, detail: 'Browser preview mode.' },
    { tier: 'L4', label: 'Remote Object Tier', owner: 'External Sync', status: 'disabled', bytesUsed: 0, detail: 'Disabled by default.' }
  ];
}

export async function inspectOllamaGguf(modelName: string): Promise<GgufMetadata> {
  if (isTauri()) {
    return tauriInvoke<GgufMetadata>('inspect_ollama_gguf', { modelName });
  }
  throw new Error('GGUF inspection requires native Tauri IPC');
}

export async function getSentinelDiagnostics(): Promise<SentinelDiagnostics> {
  if (isTauri()) {
    return tauriInvoke<SentinelDiagnostics>('get_sentinel_diagnostics');
  }
  return {
    runningAsRoot: false,
    sentinelMode: 'observer',
    strictSandboxMode: false,
    bwrapInstalled: false,
    bwrapVersion: null,
    bwrapProbeOk: false,
    podmanInstalled: false,
    polkitPresent: false,
    auditChainPresent: false,
    note: 'Standalone browser preview (Tauri IPC not attached).'
  };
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

export async function emergencyStop(requestId?: string): Promise<CancelRequestResult> {
  if (isTauri()) {
    return tauriInvoke<CancelRequestResult>(
      'cancel_request',
      requestId ? { requestId } : {}
    );
  }
  return { stopped: true, terminatedPid: null, terminatedPids: [], remainingActive: 0 };
}

export async function triggerShieldEmergencyStop(reason?: string): Promise<{
  stopped: boolean;
  terminatedPids?: number[];
  remainingActive?: number;
  shield?: Record<string, unknown>;
}> {
  if (isTauri()) {
    return tauriInvoke('shield_emergency_stop', reason ? { reason } : {});
  }
  return {
    stopped: true,
    terminatedPids: [],
    remainingActive: 0,
    shield: { emergency_stopped: true, revoked_count: 0 }
  };
}

// --- Omega Infinity Typed Production IPC (zero hardcoded live state) ---

export interface PersistedGovernorConfig {
  active_tier: string;
  budget: {
    max_wall_clock_ms: number;
    max_cumulative_tokens: number;
    max_reasoning_iterations: number;
    max_harness_probes: number;
    max_model_recurrence_depth: number;
    max_concurrent_agents: number;
    min_available_ram_mb: number;
    thermal_cutoff_celsius: number | null;
  };
  clamped_by_backend: boolean;
  updated_ms: number;
}

export interface PairedDeviceRecord {
  device_id: string;
  display_name: string;
  capabilities: string[];
  revoked: boolean;
  paired_ms: number;
}

export interface OmegaCloudStatus {
  transport: string;
  crdt: string;
  public_ports_exposed: boolean;
  paired_devices: PairedDeviceRecord[];
  allowed_namespaces: string[];
  forbidden_namespaces: string[];
}

export async function omegaGovernorGet(): Promise<PersistedGovernorConfig> {
  if (isTauri()) return tauriInvoke<PersistedGovernorConfig>('omega_governor_get');
  throw new Error('Governor config requires native Tauri IPC');
}

export async function omegaGovernorSet(
  tier: string,
  maxTokens?: number,
  maxWallMs?: number,
  maxAgents?: number
): Promise<PersistedGovernorConfig> {
  if (isTauri()) {
    return tauriInvoke<PersistedGovernorConfig>('omega_governor_set', {
      tier,
      maxTokens: maxTokens ?? null,
      maxWallMs: maxWallMs ?? null,
      maxAgents: maxAgents ?? null
    });
  }
  throw new Error('Governor update requires native Tauri IPC');
}

export async function omegaWikiUpsert(
  title: string,
  category: string,
  body: string,
  citationUri?: string,
  citationPassage?: string
): Promise<Record<string, unknown>> {
  if (isTauri()) {
    return tauriInvoke('omega_wiki_upsert', {
      title,
      category,
      body,
      citationUri: citationUri ?? null,
      citationPassage: citationPassage ?? null
    });
  }
  throw new Error('Orchestra Wiki SQLite upsert requires native Tauri IPC');
}

export async function omegaWikiSearch(query: string): Promise<Record<string, unknown>> {
  if (isTauri()) return tauriInvoke('omega_wiki_search', { query });
  throw new Error('Orchestra Wiki FTS5 search requires native Tauri IPC');
}

export async function omegaWikiCanvas(): Promise<Record<string, unknown>> {
  if (isTauri()) return tauriInvoke('omega_wiki_canvas');
  throw new Error('Orchestra Wiki JSON Canvas export requires native Tauri IPC');
}

export async function omegaScoutGithub(repoSlug: string): Promise<Record<string, unknown>> {
  if (isTauri()) return tauriInvoke('omega_scout_github', { repoSlug });
  throw new Error('Technology Scout live GitHub retrieval requires native Tauri IPC');
}

export async function omegaCodeModeRun(
  scenario: 'authorized' | 'denied' | 'fuel-trap'
): Promise<Record<string, unknown>> {
  if (isTauri()) return tauriInvoke('omega_codemode_run', { scenario });
  throw new Error('Wasmtime Code Mode execution requires native Tauri IPC');
}

export async function omegaCloudStatus(): Promise<OmegaCloudStatus> {
  if (isTauri()) return tauriInvoke<OmegaCloudStatus>('omega_cloud_status');
  throw new Error('Personal Orchestra Cloud status requires native Tauri IPC');
}

export async function omegaCloudPair(deviceId: string, displayName: string): Promise<OmegaCloudStatus> {
  if (isTauri()) return tauriInvoke<OmegaCloudStatus>('omega_cloud_pair', { deviceId, displayName });
  throw new Error('Device pairing requires native Tauri IPC');
}

export async function omegaCloudRevoke(deviceId: string): Promise<OmegaCloudStatus> {
  if (isTauri()) return tauriInvoke<OmegaCloudStatus>('omega_cloud_revoke', { deviceId });
  throw new Error('Device revocation requires native Tauri IPC');
}

export async function omegaGovernorAdmit(
  objective: string,
  reqTokens: number,
  reqWallMs: number,
  reqAgents: number
): Promise<Record<string, unknown>> {
  if (isTauri()) {
    return tauriInvoke('omega_governor_admit', { objective, reqTokens, reqWallMs, reqAgents });
  }
  throw new Error('Governor mission admission requires native Tauri IPC');
}

export async function omegaScoutHuggingface(modelId: string): Promise<Record<string, unknown>> {
  if (isTauri()) return tauriInvoke('omega_scout_huggingface', { modelId });
  throw new Error('Hugging Face discovery requires native Tauri IPC');
}

export async function omegaScoutArxiv(arxivId: string): Promise<Record<string, unknown>> {
  if (isTauri()) return tauriInvoke('omega_scout_arxiv', { arxivId });
  throw new Error('arXiv discovery requires native Tauri IPC');
}

export async function omegaCodeModeWorkflow(workflowJson: string): Promise<Record<string, unknown>> {
  if (isTauri()) return tauriInvoke('omega_codemode_workflow', { workflowJson });
  throw new Error('Custom Wasmtime Code Mode workflow requires native Tauri IPC');
}

export async function omegaCloudVerifySession(sessionId: string): Promise<Record<string, unknown>> {
  if (isTauri()) return tauriInvoke('omega_cloud_verify_session', { sessionId });
  throw new Error('Cloud session verification requires native Tauri IPC');
}

export async function omegaBlackwellAdmit(
  gpuName: string,
  probedVramMib: number,
  probedRamMib: number,
  modelMib: number,
  kvCacheMib: number
): Promise<Record<string, unknown>> {
  if (isTauri()) {
    return tauriInvoke('omega_blackwell_admit', {
      gpuName,
      probedVramMib,
      probedRamMib,
      modelMib,
      kvCacheMib,
    });
  }
  throw new Error('Blackwell admission check requires native Tauri IPC');
}

export async function omegaToolSelect(
  intent: string,
  maxTools = 3
): Promise<Record<string, unknown>> {
  if (isTauri()) {
    return tauriInvoke('omega_tool_select', { intent, maxTools });
  }
  throw new Error('V13 Nexus tool selection requires native Tauri IPC');
}

export async function omegaToolValidate(rawCall: string): Promise<Record<string, unknown>> {
  if (isTauri()) {
    return tauriInvoke('omega_tool_validate', { rawCall });
  }
  throw new Error('V13 Nexus tool-call validation requires native Tauri IPC');
}

export async function omegaToolStats(): Promise<Record<string, unknown>> {
  if (isTauri()) {
    return tauriInvoke('omega_tool_stats');
  }
  throw new Error('V13 Nexus tool reliability stats require native Tauri IPC');
}
