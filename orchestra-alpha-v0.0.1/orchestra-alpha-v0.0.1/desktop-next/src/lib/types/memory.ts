import {
  searchVexExperiences,
  type ChronicleSnapshot,
  type VexExperience
} from '../services/backend';

export type AtlasProvenance = 'observed' | 'extracted' | 'confirmed' | 'simulated';

export interface VexExperienceDetailed extends VexExperience {
  strategy?: string;
  evidence?: string;
  tokens?: number | null;
  latencyMs?: number | null;
  prevHash?: string;
  entryHash?: string;
  status?: 'active' | 'expired' | 'quarantined' | 'superseded' | string;
  statusReason?: string;
  projectId?: string | null;
  supersedesId?: number | string | null;
  revision?: number;
}

export interface VexSearchFilter {
  query: string;
  outcome?: string;
  model?: string;
  projectId?: string;
  limit?: number;
}

export interface VexStatsReport {
  available: boolean;
  total: number;
  verified_success: number;
  failed: number;
  unverified: number;
  verified_success_rate: number;
  by_status: {
    active: number;
    superseded: number;
    quarantined: number;
    expired: number;
  };
  distinct_projects: number;
  journal_mode: string;
  busy_timeout_ms: number;
  chain: {
    valid: boolean;
    entries?: number;
    last_hash?: string | null;
    error?: string;
  };
  note?: string;
}

export interface MemoryFabricVerifyResult {
  available: boolean;
  valid_entries: number;
  invalid_entries: Array<{ key_hash: string; reason: string }>;
  all_valid: boolean;
  unique_blobs?: number;
  note?: string;
}

export interface MemoryFabricEvictResult {
  available: boolean;
  evicted: number;
  remaining_entries: number;
  total_bytes: number;
  budget_bytes: number;
  note?: string;
}

export type MemoryScopeBreakdown = Record<string, { entries: number; bytes: number }>;

export interface ChronicleLinkRecord {
  id: string;
  section: 'decision' | 'checkpoint';
  title: string;
  summary: string;
  forgeFiles: string[];
  atlasNodeIds: string[];
  memoryTiers: string[];
}

const isTauriRuntime = (): boolean =>
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

function normalizeVexItem(raw: Record<string, unknown>): VexExperienceDetailed {
  return {
    id: String(raw.id ?? ''),
    task: String(raw.task ?? ''),
    model: String(raw.model ?? ''),
    outcome: String(raw.outcome ?? ''),
    verifier: String(raw.verifier ?? ''),
    createdAt: String(
      raw.createdAt ??
        raw.created_at ??
        (typeof raw.created_at_unix === 'number' ? `unix:${raw.created_at_unix}` : '')
    ),
    strategy: typeof raw.strategy === 'string' ? raw.strategy : undefined,
    evidence: typeof raw.evidence === 'string' ? raw.evidence : undefined,
    tokens: typeof raw.tokens === 'number' ? raw.tokens : null,
    latencyMs:
      typeof raw.latencyMs === 'number'
        ? raw.latencyMs
        : typeof raw.latency_ms === 'number'
          ? raw.latency_ms
          : null,
    prevHash:
      typeof raw.prevHash === 'string'
        ? raw.prevHash
        : typeof raw.prev_hash === 'string'
          ? raw.prev_hash
          : undefined,
    entryHash:
      typeof raw.entryHash === 'string'
        ? raw.entryHash
        : typeof raw.entry_hash === 'string'
          ? raw.entry_hash
          : undefined,
    status: typeof raw.status === 'string' ? raw.status : 'active',
    statusReason:
      typeof raw.statusReason === 'string'
        ? raw.statusReason
        : typeof raw.status_reason === 'string'
          ? raw.status_reason
          : undefined,
    projectId:
      typeof raw.projectId === 'string'
        ? raw.projectId
        : typeof raw.project_id === 'string'
          ? raw.project_id
          : null,
    supersedesId:
      raw.supersedesId !== undefined
        ? (raw.supersedesId as number | string | null)
        : raw.supersedes_id !== undefined
          ? (raw.supersedes_id as number | string | null)
          : null,
    revision: typeof raw.revision === 'number' ? raw.revision : 1
  };
}

export function applyVexClientFilters(
  rows: readonly VexExperienceDetailed[],
  filter: VexSearchFilter
): VexExperienceDetailed[] {
  const outcome = filter.outcome?.trim().toLowerCase();
  const model = filter.model?.trim().toLowerCase();
  const project = filter.projectId?.trim().toLowerCase();
  const limit = Math.max(1, Math.min(200, filter.limit ?? 50));

  return rows
    .filter((r) => {
      if (outcome && outcome !== 'all' && r.outcome.toLowerCase() !== outcome) return false;
      if (model && model !== 'all' && !r.model.toLowerCase().includes(model)) return false;
      if (project && project !== 'all') {
        const pid = (r.projectId ?? '').toLowerCase();
        if (!pid.includes(project)) return false;
      }
      return true;
    })
    .slice(0, limit);
}

export async function invokeVexSearchFiltered(
  filter: VexSearchFilter
): Promise<VexExperienceDetailed[]> {
  if (isTauriRuntime()) {
    const { invoke } = await import('@tauri-apps/api/core');
    const raw = await invoke<Array<Record<string, unknown>>>('search_vex_experiences', {
      query: filter.query,
      ...(filter.outcome && filter.outcome !== 'all' ? { outcome: filter.outcome } : {}),
      ...(filter.model && filter.model !== 'all' ? { model: filter.model } : {}),
      ...(filter.projectId && filter.projectId !== 'all' ? { projectId: filter.projectId } : {}),
      ...(filter.limit ? { limit: filter.limit } : {})
    });
    const normalized = Array.isArray(raw) ? raw.map(normalizeVexItem) : [];
    return applyVexClientFilters(normalized, filter);
  }
  const fallback = await searchVexExperiences(filter.query);
  return applyVexClientFilters(
    fallback.map((r) => ({ ...r, status: 'active', revision: 1 })),
    filter
  );
}

export async function invokeGetVexStats(): Promise<VexStatsReport> {
  if (isTauriRuntime()) {
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      const res = await invoke<Partial<VexStatsReport>>('get_vex_stats');
      return {
        available: true,
        total: Number(res.total ?? 0),
        verified_success: Number(res.verified_success ?? 0),
        failed: Number(res.failed ?? 0),
        unverified: Number(res.unverified ?? 0),
        verified_success_rate: Number(res.verified_success_rate ?? 0),
        by_status: res.by_status ?? { active: 0, superseded: 0, quarantined: 0, expired: 0 },
        distinct_projects: Number(res.distinct_projects ?? 0),
        journal_mode: String(res.journal_mode ?? 'wal'),
        busy_timeout_ms: Number(res.busy_timeout_ms ?? 5000),
        chain: res.chain ?? { valid: true, entries: Number(res.total ?? 0), last_hash: null }
      };
    } catch (e) {
      return {
        available: false,
        total: 0,
        verified_success: 0,
        failed: 0,
        unverified: 0,
        verified_success_rate: 0,
        by_status: { active: 0, superseded: 0, quarantined: 0, expired: 0 },
        distinct_projects: 0,
        journal_mode: 'unavailable',
        busy_timeout_ms: 0,
        chain: { valid: false, error: e instanceof Error ? e.message : String(e) },
        note: 'get_vex_stats IPC unavailable or VEX database not initialized.'
      };
    }
  }
  return {
    available: false,
    total: 0,
    verified_success: 0,
    failed: 0,
    unverified: 0,
    verified_success_rate: 0,
    by_status: { active: 0, superseded: 0, quarantined: 0, expired: 0 },
    distinct_projects: 0,
    journal_mode: 'preview',
    busy_timeout_ms: 0,
    chain: { valid: true, entries: 0, last_hash: null },
    note: 'Standalone browser preview — attach Tauri runtime for SQLite VEX stats.'
  };
}

export async function invokeVerifyMemoryFabric(): Promise<MemoryFabricVerifyResult> {
  if (isTauriRuntime()) {
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      const res = await invoke<Partial<MemoryFabricVerifyResult>>('verify_memory_fabric');
      return {
        available: true,
        valid_entries: Number(res.valid_entries ?? 0),
        invalid_entries: Array.isArray(res.invalid_entries) ? res.invalid_entries : [],
        all_valid: Boolean(res.all_valid ?? true),
        unique_blobs: typeof res.unique_blobs === 'number' ? res.unique_blobs : undefined
      };
    } catch (e) {
      return {
        available: false,
        valid_entries: 0,
        invalid_entries: [],
        all_valid: false,
        note: e instanceof Error ? e.message : String(e)
      };
    }
  }
  return {
    available: false,
    valid_entries: 0,
    invalid_entries: [],
    all_valid: true,
    note: 'Memory Fabric SHA-256 verification requires native Tauri IPC.'
  };
}

export async function invokeEvictMemoryFabric(): Promise<MemoryFabricEvictResult> {
  if (isTauriRuntime()) {
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      const res = await invoke<Partial<MemoryFabricEvictResult>>('evict_memory_fabric');
      return {
        available: true,
        evicted: Number(res.evicted ?? 0),
        remaining_entries: Number(res.remaining_entries ?? 0),
        total_bytes: Number(res.total_bytes ?? 0),
        budget_bytes: Number(res.budget_bytes ?? 0)
      };
    } catch (e) {
      return {
        available: false,
        evicted: 0,
        remaining_entries: 0,
        total_bytes: 0,
        budget_bytes: 0,
        note: e instanceof Error ? e.message : String(e)
      };
    }
  }
  return {
    available: false,
    evicted: 0,
    remaining_entries: 0,
    total_bytes: 0,
    budget_bytes: 0,
    note: 'Memory Fabric eviction requires native Tauri IPC.'
  };
}

const ATLAS_KEYWORDS: Array<{ id: string; terms: string[] }> = [
  { id: 'governor', terms: ['governor', 'routing', 'admission', 'deterministic'] },
  { id: 'shield', terms: ['shield', 'policy', 'audit', 'approval', 'sandbox', 'security'] },
  { id: 'ollama', terms: ['ollama', 'qwen', 'gguf', 'inference', 'stream', 'llm'] },
  { id: 'vex', terms: ['vex', 'fts5', 'experience', 'sqlite', 'hash-chain'] },
  { id: 'aie', terms: ['aie', 'vram', 'kv', 'memory', 'planner', 'speculative', 'moe'] },
  { id: 'studio', terms: ['workflow', 'dag', 'automation', 'graph_studio', 'svelte flow'] },
  { id: 'app', terms: ['desktop-next', 'tauri', 'svelte', 'ui', 'ipc'] }
];

export function parseChronicleRecords(
  chronicle: ChronicleSnapshot,
  forgeFiles: readonly string[],
  availableNodeIds: readonly string[]
): ChronicleLinkRecord[] {
  const records: ChronicleLinkRecord[] = [];
  const nodeSet = new Set(availableNodeIds);

  const ingest = (rawText: string, section: 'decision' | 'checkpoint') => {
    const lines = rawText
      .split('\n')
      .map((l) => l.trim())
      .filter((l) => l.length > 4 && !l.startsWith('---'));

    let idx = 0;
    for (const line of lines) {
      if (line.startsWith('#') && line.replace(/^#+\s*/, '').length < 4) continue;
      const clean = line.replace(/^[-*#]+\s*/, '').trim();
      if (!clean) continue;
      const low = clean.toLowerCase();

      const matchedFiles = forgeFiles
        .filter((fp) => {
          const base = fp.split('/').pop()?.toLowerCase() ?? '';
          return (base.length > 3 && low.includes(base)) || low.includes(fp.toLowerCase());
        })
        .slice(0, 4);

      const matchedNodes = ATLAS_KEYWORDS.filter(
        ({ id, terms }) => nodeSet.has(id) && terms.some((t) => low.includes(t))
      ).map((k) => k.id);

      const memoryTiers: string[] = [];
      if (low.includes('vram') || low.includes('l1')) memoryTiers.push('L1');
      if (low.includes('ram') || low.includes('l2') || low.includes('kv')) memoryTiers.push('L2');
      if (low.includes('vex') || low.includes('memory fabric') || low.includes('memory-fabric') || low.includes('l3') || low.includes('sqlite')) {
        memoryTiers.push('L3');
      }
      if (low.includes('remote') || low.includes('l4')) memoryTiers.push('L4');

      const splitIdx = clean.indexOf(':');
      const title =
        splitIdx > 2 && splitIdx < 64 ? clean.slice(0, splitIdx).trim() : clean.slice(0, 72);
      records.push({
        id: `${section}-${idx++}`,
        section,
        title,
        summary: clean,
        forgeFiles: matchedFiles,
        atlasNodeIds: matchedNodes,
        memoryTiers: Array.from(new Set(memoryTiers))
      });
      if (records.length >= 40) break;
    }
  };

  if (chronicle.decisions) ingest(chronicle.decisions, 'decision');
  if (chronicle.completed) ingest(chronicle.completed, 'checkpoint');
  return records;
}
