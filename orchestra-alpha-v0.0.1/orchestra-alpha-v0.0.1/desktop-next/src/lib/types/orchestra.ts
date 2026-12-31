export type WorkspaceId =
  | 'home'
  | 'chat'
  | 'jarvis'
  | 'agents'
  | 'automation'
  | 'knowledge'
  | 'compute'
  | 'observatory'
  | 'developer'
  | 'security'
  | 'settings';

export type ThemeMode = 'dark' | 'light';

export type RoutingMode =
  | 'automatic'
  | 'local_only'
  | 'local_first'
  | 'cloud_only'
  | 'cloud_supervised';

export interface ChatToolCallRecord {
  tool: string;
  status: string;
  detail: string;
  duration_ms?: number;
}

export interface ChatSourceCitation {
  title: string;
  url: string;
  snippet?: string;
  provider?: string;
  verified?: boolean;
}

export interface ChatMessage {
  id: string;
  role: 'user' | 'assistant';
  content: string;
  timestamp: string;
  backend?: string;
  status?: 'completed' | 'blocked' | 'error' | 'cancelled';
  durationMs?: number;
  tokensUsed?: number | null;
  verification?: string;
  shieldEffect?: string | null;
  intent?: string;
  tokenBudget?: number;
  truncated?: boolean;
  toolCalls?: ChatToolCallRecord[];
  sources?: ChatSourceCitation[];
  admission?: {
    admitted?: boolean;
    workload_class?: string;
    available_ram_mib?: number;
    required_floor_mib?: number;
    reason?: string;
  };
  memoriesUsed?: string[];
}

export interface Conversation {
  id: string;
  title: string;
  pinned?: boolean;
  messages: ChatMessage[];
  updatedAt: string;
}

export interface HardwareSummary {
  totalRamMib: number;
  availableRamMib: number;
  swapUsedMib: number;
  diskFreeGib?: number | null;
  cpuThreads?: number | null;
  cpuUsagePct?: number | null;
  gpuName: string | null;
  vramFreeMib: number | null;
  tempC: number | null;
  measured: boolean;
}

export interface WorkflowNodeData {
  label: string;
  category: 'trigger' | 'intelligence' | 'logic' | 'memory' | 'security' | 'tool' | 'output';
  nodeType: string;
  description: string;
  status: 'idle' | 'running' | 'completed' | 'failed';
  outputPreview?: string;
  elapsedUs?: number;
  [key: string]: unknown;
}

export interface OrchestraWorkflowV21 {
  schema: 'orchestra-workflow/2.1';
  id: string;
  name: string;
  permissions_granted: boolean;
  nodes: Array<{
    id: string;
    label: string;
    node_type: string;
    category: string;
    x: number;
    y: number;
    input_port: string | null;
    output_port: string | null;
    enabled: boolean;
    requires_approval: boolean;
    config: Record<string, unknown>;
  }>;
  edges: Array<{
    id: string;
    from_node: string;
    to_node: string;
  }>;
}

export interface ApprovalRecord {
  id: string;
  action: string;
  target: string;
  scope: string;
  duration: string;
  risk: 'low' | 'medium' | 'high';
  status: 'pending' | 'approved' | 'denied';
}

export interface ProcessChildTelemetry {
  pid: number;
  name: string;
  rssMib: number | null;
  pssMib: number | null;
}

export interface ProcessTelemetry {
  rootPid: number | null;
  processCount: number | null;
  rssMib: number | null;
  pssMib: number | null;
  children: ProcessChildTelemetry[];
}

export interface RelayHandoffRequest {
  objective: string;
  task_state: string;
  git_commit?: string | null;
  changed_files?: string[];
  test_summary?: string;
  known_defects?: string[];
  remaining_work?: string[];
  pending_approvals?: string[];
  remaining_request_budget?: number | null;
}
