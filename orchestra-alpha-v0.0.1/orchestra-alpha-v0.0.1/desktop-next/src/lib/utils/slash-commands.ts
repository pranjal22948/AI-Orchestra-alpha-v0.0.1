// SPDX-License-Identifier: Apache-2.0
// Singularity 16-command slash parser and fail-closed permission-scope guard.

export const SLASH_PERMISSION_SCOPES = [
  'read_only',
  'mission_write',
  'memory_write',
  'web_optional',
  'desktop_only',
  'confirmation_required',
  'safety'
] as const;

export type SlashPermissionScope = (typeof SLASH_PERMISSION_SCOPES)[number];

export type SingularityCommandName =
  | 'goal'
  | 'plan'
  | 'teamwork'
  | 'learn'
  | 'review'
  | 'test'
  | 'debug'
  | 'research'
  | 'build'
  | 'benchmark'
  | 'resume'
  | 'checkpoint'
  | 'rollback'
  | 'audit'
  | 'optimize'
  | 'stop';

export type SlashCommandCategory = 'mission' | 'execution' | 'quality' | 'knowledge' | 'safety';

export interface SlashCommandSpec {
  readonly name: SingularityCommandName;
  readonly command: `/${SingularityCommandName}`;
  readonly description: string;
  readonly category: SlashCommandCategory;
  readonly scopes: readonly SlashPermissionScope[];
  readonly requiresArgs: boolean;
  readonly argPlaceholder: string;
}

export const SINGULARITY_SLASH_COMMANDS: readonly SlashCommandSpec[] = [
  {
    name: 'goal',
    command: '/goal',
    description: 'Create a bounded mission objective in draft state',
    category: 'mission',
    scopes: ['mission_write'],
    requiresArgs: true,
    argPlaceholder: '<objective>'
  },
  {
    name: 'plan',
    command: '/plan',
    description: 'Draft or refine a structured mission execution plan',
    category: 'mission',
    scopes: ['mission_write'],
    requiresArgs: false,
    argPlaceholder: '[focus]'
  },
  {
    name: 'teamwork',
    command: '/teamwork',
    description: 'Coordinate bounded multi-agent task delegation',
    category: 'mission',
    scopes: ['mission_write', 'confirmation_required'],
    requiresArgs: true,
    argPlaceholder: '<objective>'
  },
  {
    name: 'learn',
    command: '/learn',
    description: 'Record verified findings into local memory fabric',
    category: 'knowledge',
    scopes: ['memory_write'],
    requiresArgs: true,
    argPlaceholder: '<note>'
  },
  {
    name: 'review',
    command: '/review',
    description: 'Inspect code changes, diffs, or mission deliverables',
    category: 'quality',
    scopes: ['read_only'],
    requiresArgs: false,
    argPlaceholder: '[target]'
  },
  {
    name: 'test',
    command: '/test',
    description: 'Run scoped verification test suite on desktop',
    category: 'quality',
    scopes: ['read_only', 'desktop_only'],
    requiresArgs: false,
    argPlaceholder: '[suite]'
  },
  {
    name: 'debug',
    command: '/debug',
    description: 'Analyze failures, logs, or stack traces without mutating state',
    category: 'quality',
    scopes: ['read_only'],
    requiresArgs: false,
    argPlaceholder: '[symptom]'
  },
  {
    name: 'research',
    command: '/research',
    description: 'Gather evidence from local corpus or optional web lookup',
    category: 'knowledge',
    scopes: ['read_only', 'web_optional'],
    requiresArgs: true,
    argPlaceholder: '<query>'
  },
  {
    name: 'build',
    command: '/build',
    description: 'Run a bounded desktop build step for the active scope',
    category: 'execution',
    scopes: ['mission_write', 'desktop_only'],
    requiresArgs: false,
    argPlaceholder: '[target]'
  },
  {
    name: 'benchmark',
    command: '/benchmark',
    description: 'Run bounded local performance benchmarks on desktop',
    category: 'quality',
    scopes: ['read_only', 'desktop_only'],
    requiresArgs: false,
    argPlaceholder: '[profile]'
  },
  {
    name: 'resume',
    command: '/resume',
    description: 'Resume a paused or ready mission from its last checkpoint',
    category: 'mission',
    scopes: ['mission_write'],
    requiresArgs: false,
    argPlaceholder: '[mission-id]'
  },
  {
    name: 'checkpoint',
    command: '/checkpoint',
    description: 'Save a safe recovery checkpoint note for the active mission',
    category: 'mission',
    scopes: ['mission_write'],
    requiresArgs: false,
    argPlaceholder: '[note]'
  },
  {
    name: 'rollback',
    command: '/rollback',
    description: 'Roll back mission state to a prior checkpoint (requires approval)',
    category: 'safety',
    scopes: ['mission_write', 'desktop_only', 'confirmation_required'],
    requiresArgs: false,
    argPlaceholder: '[checkpoint-id]'
  },
  {
    name: 'audit',
    command: '/audit',
    description: 'Inspect permission scopes, Shield decisions, and audit history',
    category: 'quality',
    scopes: ['read_only'],
    requiresArgs: false,
    argPlaceholder: '[scope]'
  },
  {
    name: 'optimize',
    command: '/optimize',
    description: 'Propose or apply bounded optimization steps (requires approval)',
    category: 'execution',
    scopes: ['mission_write', 'confirmation_required'],
    requiresArgs: false,
    argPlaceholder: '[target]'
  },
  {
    name: 'stop',
    command: '/stop',
    description: 'Immediately halt active mission execution',
    category: 'safety',
    scopes: ['safety'],
    requiresArgs: false,
    argPlaceholder: '[reason]'
  }
] as const;

const COMMAND_BY_NAME: ReadonlyMap<string, SlashCommandSpec> = new Map(
  SINGULARITY_SLASH_COMMANDS.map((spec) => [spec.name, spec])
);

const VALID_COMMAND_TOKEN = /^[a-z]+$/;

export type SlashParseErrorReason =
  | 'not_a_slash_command'
  | 'empty_command'
  | 'invalid_syntax'
  | 'unknown_command';

export interface ParsedSlashCommand {
  ok: true;
  command: SlashCommandSpec;
  name: SingularityCommandName;
  rawCommand: string;
  args: string;
  scopes: readonly SlashPermissionScope[];
  requiresApproval: boolean;
  requiresDesktop: boolean;
  isSafety: boolean;
}

export interface RejectedSlashCommand {
  ok: false;
  reason: SlashParseErrorReason;
  rawCommand: string;
}

export type SlashParseResult = ParsedSlashCommand | RejectedSlashCommand;

export interface SlashExecutionContext {
  online?: boolean;
  isDesktop?: boolean;
  approvalGranted?: boolean;
  readOnlyMode?: boolean;
  allowOfflineLocal?: boolean;
}

export type SlashBlockCode =
  | 'DESKTOP_ONLY_REQUIRED'
  | 'APPROVAL_REQUIRED'
  | 'OFFLINE_BLOCKED'
  | 'READ_ONLY_MODE'
  | 'MISSING_ARGS';

export type SlashExecutionCheck =
  | {
      allowed: true;
      command: SlashCommandSpec;
      args: string;
      scopes: readonly SlashPermissionScope[];
    }
  | {
      allowed: false;
      code: SlashBlockCode;
      command: SlashCommandSpec;
      reason: string;
    };

export function isSlashCommandInput(input: string): boolean {
  return input.trimStart().startsWith('/');
}

/**
 * Look up a Singularity slash command by name (with or without leading `/`, case-insensitive).
 */
export function getSlashCommand(name: string): SlashCommandSpec | null {
  const normalized = name.trim().replace(/^\/+/, '').toLowerCase();
  return COMMAND_BY_NAME.get(normalized) ?? null;
}

/**
 * Parse a raw input line into a validated Singularity slash command.
 * Case-insensitive on the command token, trims outer whitespace and arguments.
 */
export function parseSlashCommand(input: string): SlashParseResult {
  const trimmed = input.trim();
  if (!trimmed.startsWith('/')) {
    return {
      ok: false,
      reason: 'not_a_slash_command',
      rawCommand: ''
    };
  }

  const withoutSlash = trimmed.slice(1);
  if (withoutSlash.length === 0) {
    return {
      ok: false,
      reason: 'empty_command',
      rawCommand: '/'
    };
  }

  const firstWhitespace = withoutSlash.search(/\s/);
  const rawToken = firstWhitespace === -1 ? withoutSlash : withoutSlash.slice(0, firstWhitespace);
  const rawArgs = firstWhitespace === -1 ? '' : withoutSlash.slice(firstWhitespace + 1);
  const normalized = rawToken.toLowerCase();
  const rawCommand = `/${rawToken}`;

  if (normalized.length === 0) {
    return {
      ok: false,
      reason: 'empty_command',
      rawCommand: '/'
    };
  }

  if (!VALID_COMMAND_TOKEN.test(normalized)) {
    return {
      ok: false,
      reason: 'invalid_syntax',
      rawCommand
    };
  }

  const spec = COMMAND_BY_NAME.get(normalized);
  if (!spec) {
    return {
      ok: false,
      reason: 'unknown_command',
      rawCommand
    };
  }

  return {
    ok: true,
    command: spec,
    name: spec.name,
    rawCommand,
    args: rawArgs.trim(),
    scopes: spec.scopes,
    requiresApproval: spec.scopes.includes('confirmation_required'),
    requiresDesktop: spec.scopes.includes('desktop_only'),
    isSafety: spec.scopes.includes('safety')
  };
}

/**
 * Fail-closed execution guard evaluating permission scopes, offline mode,
 * desktop runtime availability, explicit approval, and required arguments.
 * Safety commands (`/stop`) always pass so emergency halts remain unblocked.
 */
export function evaluateSlashCommand(
  parsed: ParsedSlashCommand,
  context: SlashExecutionContext = {}
): SlashExecutionCheck {
  const { command, args, scopes } = parsed;

  if (scopes.includes('safety')) {
    return { allowed: true, command, args, scopes };
  }

  if (scopes.includes('desktop_only') && context.isDesktop !== true) {
    return {
      allowed: false,
      code: 'DESKTOP_ONLY_REQUIRED',
      command,
      reason: `${command.command} requires the local desktop runtime`
    };
  }

  if (scopes.includes('confirmation_required') && context.approvalGranted !== true) {
    return {
      allowed: false,
      code: 'APPROVAL_REQUIRED',
      command,
      reason: `${command.command} requires explicit user approval`
    };
  }

  if (
    scopes.includes('web_optional') &&
    context.online !== true &&
    context.allowOfflineLocal !== true
  ) {
    return {
      allowed: false,
      code: 'OFFLINE_BLOCKED',
      command,
      reason: `${command.command} requires network access or explicit local-only mode`
    };
  }

  if (
    context.readOnlyMode === true &&
    (scopes.includes('mission_write') || scopes.includes('memory_write'))
  ) {
    return {
      allowed: false,
      code: 'READ_ONLY_MODE',
      command,
      reason: `${command.command} is blocked in read-only mode`
    };
  }

  if (command.requiresArgs && args.length === 0) {
    return {
      allowed: false,
      code: 'MISSING_ARGS',
      command,
      reason: `${command.command} requires ${command.argPlaceholder}`
    };
  }

  return { allowed: true, command, args, scopes };
}

/**
 * Filter slash commands for command palette discovery (read-only).
 */
export function filterSlashCommands(query: string): SlashCommandSpec[] {
  const normalized = query.trim().replace(/^\/+/, '').toLowerCase();
  if (!normalized) {
    return [...SINGULARITY_SLASH_COMMANDS];
  }
  const token = normalized.split(/\s+/)[0] ?? '';
  return SINGULARITY_SLASH_COMMANDS.filter(
    (cmd) =>
      cmd.name.includes(token) ||
      cmd.description.toLowerCase().includes(normalized) ||
      cmd.category.includes(token)
  );
}
