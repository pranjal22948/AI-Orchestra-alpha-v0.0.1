// SPDX-License-Identifier: Apache-2.0
// Unit tests for the Mission Engine 12-state lifecycle and 16 Singularity slash commands.

import { describe, expect, it } from 'vitest';
import {
  MISSION_STATES,
  MISSION_TRANSITIONS,
  TERMINAL_MISSION_STATES,
  MAX_CHECKPOINT_NOTE_LENGTH,
  MAX_REQUEST_BUDGET,
  MAX_TOKEN_BUDGET,
  MAX_MISSION_ID_LENGTH,
  canTransitionMission,
  evaluateMissionTransition,
  isMissionState,
  isTerminalMissionState,
  isValidMissionId,
  requiresApprovalForTransition,
  validateCheckpointNote,
  validateMissionBudget,
  type MissionState
} from '../src/lib/types/mission';
import {
  SINGULARITY_SLASH_COMMANDS,
  SLASH_PERMISSION_SCOPES,
  evaluateSlashCommand,
  filterSlashCommands,
  getSlashCommand,
  isSlashCommandInput,
  parseSlashCommand,
  type SingularityCommandName
} from '../src/lib/utils/slash-commands';

const EXPECTED_STATES: readonly MissionState[] = [
  'draft',
  'planning',
  'ready',
  'running',
  'waiting_approval',
  'waiting_dependency',
  'paused',
  'verifying',
  'completed',
  'failed',
  'cancelled',
  'blocked'
];

const EXPECTED_COMMANDS: readonly SingularityCommandName[] = [
  'goal',
  'plan',
  'teamwork',
  'learn',
  'review',
  'test',
  'debug',
  'research',
  'build',
  'benchmark',
  'resume',
  'checkpoint',
  'rollback',
  'audit',
  'optimize',
  'stop'
];

describe('Mission Engine 12-state lifecycle', () => {
  it('defines exactly the 12 authoritative states', () => {
    expect(MISSION_STATES).toHaveLength(12);
    expect([...MISSION_STATES]).toEqual([...EXPECTED_STATES]);
    for (const state of EXPECTED_STATES) {
      expect(isMissionState(state)).toBe(true);
    }
    expect(isMissionState('unknown_state')).toBe(false);
    expect(isMissionState('DRAFT')).toBe(false);
  });

  it('rejects all self-transitions', () => {
    for (const state of MISSION_STATES) {
      expect(canTransitionMission(state, state)).toBe(false);
      const res = evaluateMissionTransition(state, state, { approvalGranted: true });
      expect(res.ok).toBe(false);
      if (!res.ok) {
        expect(res.code).toBe('SELF_TRANSITION');
      }
    }
  });

  it('rejects all outgoing transitions from terminal states', () => {
    expect([...TERMINAL_MISSION_STATES]).toEqual(['completed', 'cancelled']);
    for (const terminal of TERMINAL_MISSION_STATES) {
      expect(isTerminalMissionState(terminal)).toBe(true);
      expect(MISSION_TRANSITIONS[terminal]).toEqual([]);
      for (const target of MISSION_STATES) {
        expect(canTransitionMission(terminal, target)).toBe(false);
      }
    }
    expect(isTerminalMissionState('failed')).toBe(false);
    expect(isTerminalMissionState('running')).toBe(false);
  });

  it('matches rust-core/src/mission.rs transition matrix exhaustively', () => {
    const allowedPairs = new Set<string>();
    for (const from of MISSION_STATES) {
      for (const to of MISSION_TRANSITIONS[from]) {
        allowedPairs.add(`${from}->${to}`);
      }
    }

    for (const from of MISSION_STATES) {
      for (const to of MISSION_STATES) {
        const expected = from !== to && allowedPairs.has(`${from}->${to}`);
        expect(canTransitionMission(from, to)).toBe(expected);
      }
    }

    // Specific invalid jumps
    expect(canTransitionMission('draft', 'completed')).toBe(false);
    expect(canTransitionMission('draft', 'running')).toBe(false);
    expect(canTransitionMission('planning', 'running')).toBe(false);
    expect(canTransitionMission('blocked', 'running')).toBe(false);
    expect(canTransitionMission('failed', 'completed')).toBe(false);
    expect(canTransitionMission('unknown', 'ready')).toBe(false);
    expect(canTransitionMission('ready', 'unknown')).toBe(false);
  });

  it('enforces fail-closed approval for waiting_approval forward transitions', () => {
    expect(requiresApprovalForTransition('waiting_approval', 'running')).toBe(true);
    expect(requiresApprovalForTransition('waiting_approval', 'ready')).toBe(true);
    expect(requiresApprovalForTransition('waiting_approval', 'cancelled')).toBe(false);
    expect(requiresApprovalForTransition('waiting_approval', 'paused')).toBe(false);
    expect(requiresApprovalForTransition('waiting_approval', 'blocked')).toBe(false);
    expect(requiresApprovalForTransition('running', 'waiting_approval')).toBe(false);

    // Without explicit approval -> blocked
    const deniedRun = evaluateMissionTransition('waiting_approval', 'running');
    expect(deniedRun.ok).toBe(false);
    if (!deniedRun.ok) expect(deniedRun.code).toBe('APPROVAL_REQUIRED');

    const deniedReady = evaluateMissionTransition('waiting_approval', 'ready', {
      approvalGranted: false
    });
    expect(deniedReady.ok).toBe(false);
    if (!deniedReady.ok) expect(deniedReady.code).toBe('APPROVAL_REQUIRED');

    // With explicit approval -> allowed
    const approvedRun = evaluateMissionTransition('waiting_approval', 'running', {
      approvalGranted: true,
      approverId: 'owner'
    });
    expect(approvedRun).toEqual({
      ok: true,
      from: 'waiting_approval',
      to: 'running',
      requiresApproval: true
    });

    // Safety exits remain unblocked without approval
    for (const safeExit of ['paused', 'cancelled', 'blocked'] as const) {
      const res = evaluateMissionTransition('waiting_approval', safeExit);
      expect(res.ok).toBe(true);
    }
  });

  it('reports INVALID_STATE for unknown source or target states', () => {
    const badFrom = evaluateMissionTransition('bogus', 'ready');
    expect(badFrom.ok).toBe(false);
    if (!badFrom.ok) expect(badFrom.code).toBe('INVALID_STATE');

    const badTo = evaluateMissionTransition('draft', 'bogus');
    expect(badTo.ok).toBe(false);
    if (!badTo.ok) expect(badTo.code).toBe('INVALID_STATE');
  });

  it('validates mission IDs, budgets, and checkpoint notes within boundaries', () => {
    expect(isValidMissionId('gen-001_a.1')).toBe(true);
    expect(isValidMissionId('')).toBe(false);
    expect(isValidMissionId('   ')).toBe(false);
    expect(isValidMissionId('bad id!')).toBe(false);
    expect(isValidMissionId('a'.repeat(MAX_MISSION_ID_LENGTH))).toBe(true);
    expect(isValidMissionId('a'.repeat(MAX_MISSION_ID_LENGTH + 1))).toBe(false);

    // Budget ok + exact boundary
    expect(
      validateMissionBudget({
        request_budget: MAX_REQUEST_BUDGET,
        requests_used: MAX_REQUEST_BUDGET,
        token_budget: MAX_TOKEN_BUDGET,
        tokens_used: 0
      })
    ).toEqual({
      ok: true,
      remainingRequests: 0,
      remainingTokens: MAX_TOKEN_BUDGET
    });

    // Exceeded request budget
    const reqExceeded = validateMissionBudget({
      request_budget: 10,
      requests_used: 11,
      token_budget: 1000,
      tokens_used: 500
    });
    expect(reqExceeded.ok).toBe(false);
    if (!reqExceeded.ok) expect(reqExceeded.code).toBe('REQUEST_BUDGET_EXCEEDED');

    // Exceeded token budget
    const tokExceeded = validateMissionBudget({
      request_budget: 10,
      requests_used: 2,
      token_budget: 1000,
      tokens_used: 1001
    });
    expect(tokExceeded.ok).toBe(false);
    if (!tokExceeded.ok) expect(tokExceeded.code).toBe('TOKEN_BUDGET_EXCEEDED');

    // Invalid budget (negative, over cap, non-integer)
    for (const bad of [
      { request_budget: -1, requests_used: 0, token_budget: 10, tokens_used: 0 },
      { request_budget: MAX_REQUEST_BUDGET + 1, requests_used: 0, token_budget: 10, tokens_used: 0 },
      { request_budget: 10, requests_used: 0, token_budget: MAX_TOKEN_BUDGET + 1, tokens_used: 0 },
      { request_budget: 1.5, requests_used: 0, token_budget: 10, tokens_used: 0 }
    ]) {
      const res = validateMissionBudget(bad);
      expect(res.ok).toBe(false);
      if (!res.ok) expect(res.code).toBe('INVALID_BUDGET');
    }

    // Checkpoint notes
    expect(validateCheckpointNote('')).toMatchObject({ ok: false, code: 'EMPTY_NOTE' });
    expect(validateCheckpointNote('   ')).toMatchObject({ ok: false, code: 'EMPTY_NOTE' });
    expect(validateCheckpointNote('  step 1 verified  ')).toEqual({
      ok: true,
      note: 'step 1 verified',
      byteLength: 15
    });
    expect(validateCheckpointNote('x'.repeat(MAX_CHECKPOINT_NOTE_LENGTH))).toMatchObject({
      ok: true,
      byteLength: MAX_CHECKPOINT_NOTE_LENGTH
    });
    expect(validateCheckpointNote('x'.repeat(MAX_CHECKPOINT_NOTE_LENGTH + 1))).toMatchObject({
      ok: false,
      code: 'NOTE_TOO_LONG'
    });
    // Multi-byte UTF-8 boundary check (2-byte char * 1001 = 2002 bytes > 2000)
    expect(validateCheckpointNote('é'.repeat(1001))).toMatchObject({
      ok: false,
      code: 'NOTE_TOO_LONG'
    });
  });
});

describe('Singularity 16 slash commands', () => {
  it('defines all 16 commands with valid permission scopes', () => {
    expect(SINGULARITY_SLASH_COMMANDS).toHaveLength(16);
    const names = SINGULARITY_SLASH_COMMANDS.map((c) => c.name);
    expect(names).toEqual([...EXPECTED_COMMANDS]);

    const scopeSet = new Set<string>(SLASH_PERMISSION_SCOPES);
    for (const cmd of SINGULARITY_SLASH_COMMANDS) {
      expect(cmd.command).toBe(`/${cmd.name}`);
      expect(cmd.scopes.length).toBeGreaterThan(0);
      for (const scope of cmd.scopes) {
        expect(scopeSet.has(scope)).toBe(true);
      }
      expect(getSlashCommand(cmd.name)).toBe(cmd);
      expect(getSlashCommand(`/${cmd.name.toUpperCase()}`)).toBe(cmd);
    }
    expect(getSlashCommand('/nonexistent')).toBeNull();
  });

  it('parses all 16 commands case-insensitively and trims arguments', () => {
    for (const name of EXPECTED_COMMANDS) {
      const parsed = parseSlashCommand(`  /${name.toUpperCase()}   arg one  two   `);
      expect(parsed.ok).toBe(true);
      if (parsed.ok) {
        expect(parsed.name).toBe(name);
        expect(parsed.command.command).toBe(`/${name}`);
        expect(parsed.args).toBe('arg one  two');
      }
    }
  });

  it('rejects non-slash, empty, malformed, and unknown commands', () => {
    expect(isSlashCommandInput('hello')).toBe(false);
    expect(isSlashCommandInput('  /goal test')).toBe(true);

    expect(parseSlashCommand('')).toMatchObject({ ok: false, reason: 'not_a_slash_command' });
    expect(parseSlashCommand('plain text /goal')).toMatchObject({
      ok: false,
      reason: 'not_a_slash_command'
    });
    expect(parseSlashCommand('/')).toMatchObject({ ok: false, reason: 'empty_command' });
    expect(parseSlashCommand('  /   ')).toMatchObject({ ok: false, reason: 'empty_command' });
    expect(parseSlashCommand('/goal:fast')).toMatchObject({ ok: false, reason: 'invalid_syntax' });
    expect(parseSlashCommand('/123')).toMatchObject({ ok: false, reason: 'invalid_syntax' });
    expect(parseSlashCommand('/deploy')).toMatchObject({
      ok: false,
      reason: 'unknown_command',
      rawCommand: '/deploy'
    });
  });

  it('enforces fail-closed offline, desktop, approval, read-only, and arg guards', () => {
    // /rollback requires desktop AND explicit approval (fail-closed by default)
    const rollback = parseSlashCommand('/rollback cp-1');
    expect(rollback.ok).toBe(true);
    if (rollback.ok) {
      expect(rollback.requiresDesktop).toBe(true);
      expect(rollback.requiresApproval).toBe(true);
      expect(evaluateSlashCommand(rollback)).toMatchObject({
        allowed: false,
        code: 'DESKTOP_ONLY_REQUIRED'
      });
      expect(evaluateSlashCommand(rollback, { isDesktop: true })).toMatchObject({
        allowed: false,
        code: 'APPROVAL_REQUIRED'
      });
      expect(
        evaluateSlashCommand(rollback, { isDesktop: true, approvalGranted: true })
      ).toMatchObject({ allowed: true });
    }

    // /research has web_optional -> fail-closed offline unless online or allowOfflineLocal
    const research = parseSlashCommand('/research rust sqlite wal');
    expect(research.ok).toBe(true);
    if (research.ok) {
      expect(evaluateSlashCommand(research, { online: false })).toMatchObject({
        allowed: false,
        code: 'OFFLINE_BLOCKED'
      });
      expect(evaluateSlashCommand(research, { online: true })).toMatchObject({ allowed: true });
      expect(
        evaluateSlashCommand(research, { online: false, allowOfflineLocal: true })
      ).toMatchObject({ allowed: true });
    }

    // /stop is safety -> always allowed even offline, non-desktop, read-only, no approval
    const stop = parseSlashCommand('/stop emergency');
    expect(stop.ok).toBe(true);
    if (stop.ok) {
      expect(stop.isSafety).toBe(true);
      expect(
        evaluateSlashCommand(stop, {
          online: false,
          isDesktop: false,
          approvalGranted: false,
          readOnlyMode: true
        })
      ).toMatchObject({ allowed: true });
    }

    // /goal requires args and respects read-only mode
    const goalNoArgs = parseSlashCommand('/goal');
    expect(goalNoArgs.ok).toBe(true);
    if (goalNoArgs.ok) {
      expect(evaluateSlashCommand(goalNoArgs)).toMatchObject({
        allowed: false,
        code: 'MISSING_ARGS'
      });
      expect(evaluateSlashCommand(goalNoArgs, { readOnlyMode: true })).toMatchObject({
        allowed: false,
        code: 'READ_ONLY_MODE'
      });
    }

    // /learn respects read-only mode
    const learn = parseSlashCommand('/learn keep btrfs clean');
    expect(learn.ok).toBe(true);
    if (learn.ok) {
      expect(evaluateSlashCommand(learn, { readOnlyMode: true })).toMatchObject({
        allowed: false,
        code: 'READ_ONLY_MODE'
      });
      expect(evaluateSlashCommand(learn, { readOnlyMode: false })).toMatchObject({
        allowed: true
      });
    }

    // /review is read_only -> allowed offline in read-only mode
    const review = parseSlashCommand('/review');
    expect(review.ok).toBe(true);
    if (review.ok) {
      expect(
        evaluateSlashCommand(review, { online: false, isDesktop: false, readOnlyMode: true })
      ).toMatchObject({ allowed: true });
    }

    // filterSlashCommands
    expect(filterSlashCommands('/')).toHaveLength(16);
    expect(filterSlashCommands('/roll').map((c) => c.name)).toEqual(['rollback']);
    expect(filterSlashCommands('/safety').map((c) => c.name)).toEqual(['rollback', 'stop']);
  });
});
