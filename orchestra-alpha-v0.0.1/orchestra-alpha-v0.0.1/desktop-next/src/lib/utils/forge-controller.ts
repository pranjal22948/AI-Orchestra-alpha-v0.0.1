// SPDX-License-Identifier: Apache-2.0
// Pure TypeScript controller, in-memory unified diff engine, and fail-closed Shield
// request builder for Desktop Forge. Zero Svelte rune imports so it can be unit-tested
// directly in Node Vitest.

import {
  FORGE_MAX_WRITE_BYTES,
  computeSha256Hex,
  validateForgePath
} from './sanitize';

export const FORGE_STORAGE_KEY = 'orchestra.forge.v1';
export const FORGE_SNAPSHOT_SCHEMA_VERSION = 1;
export const FORGE_MAX_OPEN_TABS = 8;
export const FORGE_MAX_UNDO_HISTORY = 80;
export const FORGE_MAX_AUDIT_ENTRIES = 120;
export const FORGE_MAX_SNAPSHOT_BYTES = 16 * 1024; // 16 KiB bounded metadata snapshot
export const FORGE_MAX_COMMIT_MESSAGE_CHARS = 240;
export const FORGE_MAX_LCS_CELLS = 250_000;

export const FORGE_DEFAULT_FILES: readonly string[] = [
  'rust-core/src/governor.rs',
  'desktop-next/src-tauri/src/main.rs',
  'desktop-next/src/App.svelte',
  'desktop-next/src/lib/utils/workflow.ts',
  'desktop-next/src/workspaces/Knowledge.svelte',
  'engineering/continuum/NEXT-SESSION.md',
  'engineering/continuum/MASTER-BACKLOG.md'
];

const UTF8_ENCODER = new TextEncoder();

const UNSAFE_GIT_FLAG_PATTERNS: ReadonlyArray<{ pattern: RegExp; label: string }> = [
  { pattern: /(^|\s)--amend(\s|$)/i, label: '--amend' },
  { pattern: /(^|\s)--force(-with-lease)?(\s|$)/i, label: '--force' },
  { pattern: /(^|\s)-f(\s|$)/, label: '-f' },
  { pattern: /(^|\s)--no-verify(\s|$)/i, label: '--no-verify' },
  { pattern: /(^|\s)--no-gpg-sign(\s|$)/i, label: '--no-gpg-sign' },
  { pattern: /(^|\s)--allow-empty(\s|$)/i, label: '--allow-empty' },
  { pattern: /(^|\s)--reset-author(\s|$)/i, label: '--reset-author' },
  { pattern: /(^|\s)--exec(\s|=|$)/i, label: '--exec' }
];

export type ForgeViewMode = 'code' | 'diff';
export type ForgeNoticeTone = 'info' | 'success' | 'error';

export interface ForgeNotice {
  tone: ForgeNoticeTone;
  text: string;
}

export interface ForgeTabBuffer {
  path: string;
  savedContent: string;
  draftContent: string;
  lineCount: number;
  truncated: boolean;
  undoStack: string[];
  redoStack: string[];
  loadedFromTauri: boolean;
  error: string | null;
}

export interface ForgePendingApproval {
  approvalId: string;
  action: 'fs.write' | 'git.stage' | 'git.commit';
  resource: string;
  scope: string;
  contentSha256: string;
  reversible: boolean;
  risk: string;
  status: string;
  payload:
    | { kind: 'write'; relPath: string; content: string }
    | { kind: 'stage'; relPaths: string[] }
    | { kind: 'commit'; message: string };
}

export type ForgeAuditEventKind =
  | 'tab.open'
  | 'tab.close'
  | 'buffer.edit'
  | 'buffer.save'
  | 'buffer.truncated_block'
  | 'shield.request'
  | 'shield.approve'
  | 'shield.deny'
  | 'shield.reject'
  | 'git.stage'
  | 'git.commit'
  | 'snapshot.recover'
  | 'snapshot.error';

export interface ForgeAuditEntry {
  id: string;
  timestampIso: string;
  kind: ForgeAuditEventKind;
  path?: string;
  detail: string;
  sha256Prefix?: string;
  ok: boolean;
}

export type ForgeErrorCode =
  | 'NO_BUFFER'
  | 'TRUNCATED_READ'
  | 'INVALID_PATH'
  | 'WRITE_LIMIT_EXCEEDED'
  | 'EMPTY_SELECTION'
  | 'INVALID_COMMIT_MESSAGE'
  | 'UNSAFE_GIT_FLAG'
  | 'OVERSIZED_SNAPSHOT'
  | 'INVALID_SNAPSHOT';

export type ForgeResult<T> =
  | { ok: true; value: T }
  | { ok: false; code: ForgeErrorCode; reason: string };

export interface ForgeShieldWriteRequest {
  action: 'fs.write';
  resource: string;
  scope: 'workspace:forge';
  contentSha256: string;
  reversible: true;
  bytes: number;
  payload: { kind: 'write'; relPath: string; content: string };
}

export interface ForgeShieldStageRequest {
  action: 'git.stage';
  resource: string;
  scope: 'workspace:git-stage';
  contentSha256: string;
  reversible: true;
  payload: { kind: 'stage'; relPaths: string[] };
}

export interface ForgeShieldCommitRequest {
  action: 'git.commit';
  resource: string;
  scope: 'workspace:git-commit';
  contentSha256: string;
  reversible: true;
  payload: { kind: 'commit'; message: string };
}

export interface ForgeDiffHunk {
  oldStart: number;
  oldCount: number;
  newStart: number;
  newCount: number;
  header: string;
  lines: string[];
}

export interface ForgeUnifiedDiff {
  relPath: string;
  hasChanges: boolean;
  added: number;
  removed: number;
  hunks: ForgeDiffHunk[];
  unifiedText: string;
  algorithm: 'identical' | 'lcs' | 'prefix-suffix-replace';
}

export interface ForgeStorageAdapter {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem?(key: string): void;
}

export interface ForgeSnapshot {
  version: number;
  openTabs: string[];
  activeFile: string;
  viewMode: ForgeViewMode;
  tabIndentEnabled: boolean;
  selectedStageFiles: string[];
  commitMessage: string;
  auditLog: ForgeAuditEntry[];
}

export interface ForgeControllerState {
  openTabs: string[];
  activeFile: string;
  buffers: Record<string, ForgeTabBuffer>;
  viewMode: ForgeViewMode;
  tabIndentEnabled: boolean;
  selectedStageFiles: string[];
  commitMessage: string;
  pendingApproval: ForgePendingApproval | null;
  notice: ForgeNotice | null;
  auditLog: ForgeAuditEntry[];
  storageWarning: string | null;
  snapshotBytes: number;
}

export interface ForgeControllerOptions {
  storage?: ForgeStorageAdapter | null;
  storageKey?: string;
  maxOpenTabs?: number;
  maxUndoHistory?: number;
  maxAuditEntries?: number;
  maxSnapshotBytes?: number;
  defaultFiles?: readonly string[];
  now?: () => Date;
  onChange?: (state: ForgeControllerState) => void;
}

export function countUtf8Bytes(text: string): number {
  return UTF8_ENCODER.encode(text).length;
}

export function countLines(text: string): number {
  if (text.length === 0) return 1;
  let count = 1;
  for (let i = 0; i < text.length; i++) {
    if (text.charCodeAt(i) === 10) count++;
  }
  return count;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function splitLinesForDiff(text: string): string[] {
  if (text.length === 0) return [];
  return text.split('\n');
}

function cloneBuffer(buf: ForgeTabBuffer): ForgeTabBuffer {
  return {
    ...buf,
    undoStack: [...buf.undoStack],
    redoStack: [...buf.redoStack]
  };
}

function cloneState(state: ForgeControllerState): ForgeControllerState {
  const buffers: Record<string, ForgeTabBuffer> = {};
  for (const [k, v] of Object.entries(state.buffers)) {
    buffers[k] = cloneBuffer(v);
  }
  return {
    ...state,
    openTabs: [...state.openTabs],
    buffers,
    selectedStageFiles: [...state.selectedStageFiles],
    pendingApproval: state.pendingApproval
      ? {
          ...state.pendingApproval,
          payload:
            state.pendingApproval.payload.kind === 'stage'
              ? { kind: 'stage', relPaths: [...state.pendingApproval.payload.relPaths] }
              : { ...state.pendingApproval.payload }
        }
      : null,
    notice: state.notice ? { ...state.notice } : null,
    auditLog: state.auditLog.map((entry) => ({ ...entry }))
  };
}

export function getSafeForgeLocalStorage(): ForgeStorageAdapter | null {
  try {
    if (typeof globalThis === 'undefined' || !('localStorage' in globalThis)) {
      return null;
    }
    const store = globalThis.localStorage;
    if (
      !store ||
      typeof store.getItem !== 'function' ||
      typeof store.setItem !== 'function'
    ) {
      return null;
    }
    return store;
  } catch {
    return null;
  }
}

export function extractStageablePaths(changedFiles: readonly string[]): string[] {
  const out: string[] = [];
  const seen = new Set<string>();
  for (const line of changedFiles) {
    const trimmed = line.length > 3 ? line.slice(3).trim() : line.trim();
    const arrowIdx = trimmed.indexOf(' -> ');
    const candidate = arrowIdx >= 0 ? trimmed.slice(arrowIdx + 4).trim() : trimmed;
    const validation = validateForgePath(candidate);
    if (validation.ok && !seen.has(validation.normalized)) {
      seen.add(validation.normalized);
      out.push(validation.normalized);
    }
  }
  return out;
}

export function validateForgeCommitMessage(rawMessage: string): ForgeResult<string> {
  const trimmed = rawMessage.trim();
  if (!trimmed) {
    return {
      ok: false,
      code: 'INVALID_COMMIT_MESSAGE',
      reason: 'Commit message must not be empty.'
    };
  }
  if (trimmed.includes('\0') || /[\r\n\t]/.test(trimmed)) {
    return {
      ok: false,
      code: 'INVALID_COMMIT_MESSAGE',
      reason: 'Commit message must be a single line without control characters.'
    };
  }
  if (trimmed.length > FORGE_MAX_COMMIT_MESSAGE_CHARS) {
    return {
      ok: false,
      code: 'INVALID_COMMIT_MESSAGE',
      reason: `Commit message exceeds ${FORGE_MAX_COMMIT_MESSAGE_CHARS} characters.`
    };
  }
  for (const { pattern, label } of UNSAFE_GIT_FLAG_PATTERNS) {
    if (pattern.test(trimmed)) {
      return {
        ok: false,
        code: 'UNSAFE_GIT_FLAG',
        reason: `Unsafe Git flag (${label}) is forbidden in Shield-gated Forge commits.`
      };
    }
  }
  return { ok: true, value: trimmed };
}

type DiffOp = {
  type: 'equal' | 'delete' | 'insert';
  line: string;
  oldLine: number;
  newLine: number;
};

/**
 * Deterministic in-memory unified diff generator comparing savedContent vs draftContent.
 * Uses trimmed common prefix/suffix and a bounded LCS matrix; falls back to
 * prefix-suffix-replace if the middle region exceeds FORGE_MAX_LCS_CELLS.
 */
export function computeInMemoryDiff(
  relPath: string,
  savedContent: string,
  draftContent: string,
  contextLines = 3
): ForgeUnifiedDiff {
  if (savedContent === draftContent) {
    return {
      relPath,
      hasChanges: false,
      added: 0,
      removed: 0,
      hunks: [],
      unifiedText: '',
      algorithm: 'identical'
    };
  }

  const oldLines = splitLinesForDiff(savedContent);
  const newLines = splitLinesForDiff(draftContent);

  let prefix = 0;
  const minLen = Math.min(oldLines.length, newLines.length);
  while (prefix < minLen && oldLines[prefix] === newLines[prefix]) {
    prefix++;
  }

  let suffix = 0;
  while (
    suffix < minLen - prefix &&
    oldLines[oldLines.length - 1 - suffix] === newLines[newLines.length - 1 - suffix]
  ) {
    suffix++;
  }

  const ops: DiffOp[] = [];
  for (let i = 0; i < prefix; i++) {
    ops.push({ type: 'equal', line: oldLines[i], oldLine: i + 1, newLine: i + 1 });
  }

  const midOldEnd = oldLines.length - suffix;
  const midNewEnd = newLines.length - suffix;
  const midOld = oldLines.slice(prefix, midOldEnd);
  const midNew = newLines.slice(prefix, midNewEnd);

  let algorithm: 'lcs' | 'prefix-suffix-replace' = 'lcs';
  let added = 0;
  let removed = 0;

  if (midOld.length * midNew.length <= FORGE_MAX_LCS_CELLS) {
    const m = midOld.length;
    const n = midNew.length;
    const width = n + 1;
    const dp = new Int32Array((m + 1) * width);

    for (let i = m - 1; i >= 0; i--) {
      for (let j = n - 1; j >= 0; j--) {
        if (midOld[i] === midNew[j]) {
          dp[i * width + j] = dp[(i + 1) * width + (j + 1)] + 1;
        } else {
          const down = dp[(i + 1) * width + j];
          const right = dp[i * width + (j + 1)];
          dp[i * width + j] = down >= right ? down : right;
        }
      }
    }

    let i = 0;
    let j = 0;
    while (i < m && j < n) {
      if (midOld[i] === midNew[j]) {
        ops.push({
          type: 'equal',
          line: midOld[i],
          oldLine: prefix + i + 1,
          newLine: prefix + j + 1
        });
        i++;
        j++;
      } else if (dp[(i + 1) * width + j] >= dp[i * width + (j + 1)]) {
        ops.push({
          type: 'delete',
          line: midOld[i],
          oldLine: prefix + i + 1,
          newLine: prefix + j + 1
        });
        removed++;
        i++;
      } else {
        ops.push({
          type: 'insert',
          line: midNew[j],
          oldLine: prefix + i + 1,
          newLine: prefix + j + 1
        });
        added++;
        j++;
      }
    }
    while (i < m) {
      ops.push({
        type: 'delete',
        line: midOld[i],
        oldLine: prefix + i + 1,
        newLine: prefix + j + 1
      });
      removed++;
      i++;
    }
    while (j < n) {
      ops.push({
        type: 'insert',
        line: midNew[j],
        oldLine: prefix + i + 1,
        newLine: prefix + j + 1
      });
      added++;
      j++;
    }
  } else {
    algorithm = 'prefix-suffix-replace';
    for (let i = 0; i < midOld.length; i++) {
      ops.push({
        type: 'delete',
        line: midOld[i],
        oldLine: prefix + i + 1,
        newLine: prefix + 1
      });
      removed++;
    }
    for (let j = 0; j < midNew.length; j++) {
      ops.push({
        type: 'insert',
        line: midNew[j],
        oldLine: midOldEnd + 1,
        newLine: prefix + j + 1
      });
      added++;
    }
  }

  for (let i = 0; i < suffix; i++) {
    ops.push({
      type: 'equal',
      line: oldLines[midOldEnd + i],
      oldLine: midOldEnd + i + 1,
      newLine: midNewEnd + i + 1
    });
  }

  // Group changed indices into unified diff hunks with context
  const changedIndices: number[] = [];
  for (let idx = 0; idx < ops.length; idx++) {
    if (ops[idx].type !== 'equal') changedIndices.push(idx);
  }

  const hunks: ForgeDiffHunk[] = [];
  const ctx = Math.max(0, Math.floor(contextLines));
  let cursor = 0;
  while (cursor < changedIndices.length) {
    let start = Math.max(0, changedIndices[cursor] - ctx);
    let end = Math.min(ops.length - 1, changedIndices[cursor] + ctx);
    cursor++;
    while (cursor < changedIndices.length && changedIndices[cursor] - ctx <= end + 1) {
      end = Math.min(ops.length - 1, changedIndices[cursor] + ctx);
      cursor++;
    }

    const slice = ops.slice(start, end + 1);
    let oldCount = 0;
    let newCount = 0;
    const lines: string[] = [];
    for (const op of slice) {
      if (op.type === 'equal') {
        oldCount++;
        newCount++;
        lines.push(` ${op.line}`);
      } else if (op.type === 'delete') {
        oldCount++;
        lines.push(`-${op.line}`);
      } else {
        newCount++;
        lines.push(`+${op.line}`);
      }
    }

    const oldStart = oldCount === 0 ? Math.max(0, slice[0].oldLine - 1) : slice[0].oldLine;
    const newStart = newCount === 0 ? Math.max(0, slice[0].newLine - 1) : slice[0].newLine;
    const header = `@@ -${oldStart},${oldCount} +${newStart},${newCount} @@`;

    hunks.push({
      oldStart,
      oldCount,
      newStart,
      newCount,
      header,
      lines
    });
  }

  const headerLines = [`--- a/${relPath}`, `+++ b/${relPath}`];
  const bodyLines = hunks.flatMap((h) => [h.header, ...h.lines]);

  return {
    relPath,
    hasChanges: true,
    added,
    removed,
    hunks,
    unifiedText: [...headerLines, ...bodyLines].join('\n'),
    algorithm
  };
}

export async function buildShieldWriteRequest(
  buf: ForgeTabBuffer | null | undefined
): Promise<ForgeResult<ForgeShieldWriteRequest>> {
  if (!buf) {
    return { ok: false, code: 'NO_BUFFER', reason: 'No active buffer loaded for Shield write.' };
  }
  if (buf.truncated) {
    return {
      ok: false,
      code: 'TRUNCATED_READ',
      reason: 'Refused: preview was truncated above read cap; full file write is blocked to prevent data loss.'
    };
  }
  const validation = validateForgePath(buf.path);
  if (!validation.ok) {
    return { ok: false, code: 'INVALID_PATH', reason: validation.reason };
  }
  const bytes = countUtf8Bytes(buf.draftContent);
  if (bytes > FORGE_MAX_WRITE_BYTES) {
    return {
      ok: false,
      code: 'WRITE_LIMIT_EXCEEDED',
      reason: `File size (${bytes} B) exceeds Shield write cap (${FORGE_MAX_WRITE_BYTES} B).`
    };
  }
  const contentSha256 = await computeSha256Hex(buf.draftContent);
  return {
    ok: true,
    value: {
      action: 'fs.write',
      resource: validation.normalized,
      scope: 'workspace:forge',
      contentSha256,
      reversible: true,
      bytes,
      payload: {
        kind: 'write',
        relPath: validation.normalized,
        content: buf.draftContent
      }
    }
  };
}

export async function buildShieldStageRequest(
  relPaths: readonly string[]
): Promise<ForgeResult<ForgeShieldStageRequest>> {
  if (relPaths.length === 0) {
    return {
      ok: false,
      code: 'EMPTY_SELECTION',
      reason: 'Select at least one valid file to stage.'
    };
  }
  const normalizedList: string[] = [];
  const seen = new Set<string>();
  for (const raw of relPaths) {
    const validation = validateForgePath(raw);
    if (!validation.ok) {
      return {
        ok: false,
        code: 'INVALID_PATH',
        reason: `${raw}: ${validation.reason}`
      };
    }
    if (!seen.has(validation.normalized)) {
      seen.add(validation.normalized);
      normalizedList.push(validation.normalized);
    }
  }
  const contentSha256 = await computeSha256Hex(JSON.stringify(normalizedList));
  return {
    ok: true,
    value: {
      action: 'git.stage',
      resource: normalizedList.join(', '),
      scope: 'workspace:git-stage',
      contentSha256,
      reversible: true,
      payload: {
        kind: 'stage',
        relPaths: normalizedList
      }
    }
  };
}

export async function buildShieldCommitRequest(
  rawMessage: string
): Promise<ForgeResult<ForgeShieldCommitRequest>> {
  const valid = validateForgeCommitMessage(rawMessage);
  if (!valid.ok) {
    return valid;
  }
  const msg = valid.value;
  const contentSha256 = await computeSha256Hex(msg);
  return {
    ok: true,
    value: {
      action: 'git.commit',
      resource: msg.slice(0, 120),
      scope: 'workspace:git-commit',
      contentSha256,
      reversible: true,
      payload: {
        kind: 'commit',
        message: msg
      }
    }
  };
}

function sanitizeAuditEntry(raw: unknown): ForgeAuditEntry | null {
  if (!isRecord(raw)) return null;
  if (
    typeof raw.id !== 'string' ||
    typeof raw.timestampIso !== 'string' ||
    typeof raw.kind !== 'string' ||
    typeof raw.detail !== 'string' ||
    typeof raw.ok !== 'boolean'
  ) {
    return null;
  }
  const entry: ForgeAuditEntry = {
    id: raw.id.slice(0, 64),
    timestampIso: raw.timestampIso.slice(0, 40),
    kind: raw.kind as ForgeAuditEventKind,
    detail: raw.detail.slice(0, 240),
    ok: raw.ok
  };
  if (typeof raw.path === 'string' && raw.path.length > 0) {
    entry.path = raw.path.slice(0, 240);
  }
  if (typeof raw.sha256Prefix === 'string' && raw.sha256Prefix.length > 0) {
    entry.sha256Prefix = raw.sha256Prefix.slice(0, 16);
  }
  return entry;
}

export function parseForgeSnapshot(
  rawJson: string,
  maxBytes = FORGE_MAX_SNAPSHOT_BYTES,
  maxOpenTabs = FORGE_MAX_OPEN_TABS,
  maxAuditEntries = FORGE_MAX_AUDIT_ENTRIES
): ForgeResult<ForgeSnapshot> {
  const bytes = countUtf8Bytes(rawJson);
  if (bytes > maxBytes) {
    return {
      ok: false,
      code: 'OVERSIZED_SNAPSHOT',
      reason: `Forge snapshot (${bytes} B) exceeds maximum size (${maxBytes} B).`
    };
  }
  let parsed: unknown;
  try {
    parsed = JSON.parse(rawJson);
  } catch {
    return {
      ok: false,
      code: 'INVALID_SNAPSHOT',
      reason: 'Forge snapshot JSON is malformed.'
    };
  }
  if (!isRecord(parsed) || parsed.version !== FORGE_SNAPSHOT_SCHEMA_VERSION) {
    return {
      ok: false,
      code: 'INVALID_SNAPSHOT',
      reason: 'Forge snapshot schema version is missing or unsupported.'
    };
  }

  const rawTabs = Array.isArray(parsed.openTabs) ? parsed.openTabs : [];
  const openTabs: string[] = [];
  const seenTabs = new Set<string>();
  for (const item of rawTabs) {
    if (typeof item !== 'string') continue;
    const v = validateForgePath(item);
    if (v.ok && !seenTabs.has(v.normalized)) {
      seenTabs.add(v.normalized);
      openTabs.push(v.normalized);
    }
  }
  const boundedTabs = openTabs.slice(-maxOpenTabs);
  if (boundedTabs.length === 0) {
    boundedTabs.push(FORGE_DEFAULT_FILES[0]);
  }

  const rawActive = typeof parsed.activeFile === 'string' ? validateForgePath(parsed.activeFile) : null;
  const activeFile =
    rawActive && rawActive.ok && boundedTabs.includes(rawActive.normalized)
      ? rawActive.normalized
      : boundedTabs[0];

  const viewMode: ForgeViewMode = parsed.viewMode === 'diff' ? 'diff' : 'code';
  const tabIndentEnabled = typeof parsed.tabIndentEnabled === 'boolean' ? parsed.tabIndentEnabled : true;

  const rawStage = Array.isArray(parsed.selectedStageFiles) ? parsed.selectedStageFiles : [];
  const selectedStageFiles: string[] = [];
  const seenStage = new Set<string>();
  for (const item of rawStage) {
    if (typeof item !== 'string') continue;
    const v = validateForgePath(item);
    if (v.ok && !seenStage.has(v.normalized)) {
      seenStage.add(v.normalized);
      selectedStageFiles.push(v.normalized);
    }
  }

  const commitMessage =
    typeof parsed.commitMessage === 'string'
      ? parsed.commitMessage.slice(0, FORGE_MAX_COMMIT_MESSAGE_CHARS)
      : '';

  const rawAudit = Array.isArray(parsed.auditLog) ? parsed.auditLog : [];
  const auditLog: ForgeAuditEntry[] = [];
  for (const item of rawAudit) {
    const clean = sanitizeAuditEntry(item);
    if (clean) auditLog.push(clean);
  }

  return {
    ok: true,
    value: {
      version: FORGE_SNAPSHOT_SCHEMA_VERSION,
      openTabs: boundedTabs,
      activeFile,
      viewMode,
      tabIndentEnabled,
      selectedStageFiles: selectedStageFiles.slice(0, 64),
      commitMessage,
      auditLog: auditLog.slice(-maxAuditEntries)
    }
  };
}

export function createForgeController(options: ForgeControllerOptions = {}) {
  const storage = options.storage === undefined ? getSafeForgeLocalStorage() : options.storage;
  const storageKey = options.storageKey ?? FORGE_STORAGE_KEY;
  const maxOpenTabs = Math.max(1, options.maxOpenTabs ?? FORGE_MAX_OPEN_TABS);
  const maxUndoHistory = Math.max(1, options.maxUndoHistory ?? FORGE_MAX_UNDO_HISTORY);
  const maxAuditEntries = Math.max(1, options.maxAuditEntries ?? FORGE_MAX_AUDIT_ENTRIES);
  const maxSnapshotBytes = Math.max(512, options.maxSnapshotBytes ?? FORGE_MAX_SNAPSHOT_BYTES);
  const defaultFiles = options.defaultFiles?.length ? options.defaultFiles : FORGE_DEFAULT_FILES;
  const now = options.now ?? (() => new Date());

  let auditCounter = 0;
  const listeners = new Set<(state: ForgeControllerState) => void>();
  if (options.onChange) {
    listeners.add(options.onChange);
  }

  function makeAuditId(): string {
    auditCounter += 1;
    return `forge-${now().getTime().toString(36)}-${auditCounter}`;
  }

  let state: ForgeControllerState = {
    openTabs: [defaultFiles[0]],
    activeFile: defaultFiles[0],
    buffers: {},
    viewMode: 'code',
    tabIndentEnabled: true,
    selectedStageFiles: [],
    commitMessage: '',
    pendingApproval: null,
    notice: null,
    auditLog: [],
    storageWarning: null,
    snapshotBytes: 0
  };

  function pushAudit(
    kind: ForgeAuditEventKind,
    detail: string,
    ok = true,
    path?: string,
    sha256Prefix?: string
  ): void {
    const entry: ForgeAuditEntry = {
      id: makeAuditId(),
      timestampIso: now().toISOString(),
      kind,
      detail: detail.slice(0, 240),
      ok
    };
    if (path) entry.path = path;
    if (sha256Prefix) entry.sha256Prefix = sha256Prefix.slice(0, 16);
    state.auditLog = [...state.auditLog.slice(-(maxAuditEntries - 1)), entry];
  }

  function buildSnapshot(): ForgeSnapshot {
    return {
      version: FORGE_SNAPSHOT_SCHEMA_VERSION,
      openTabs: [...state.openTabs],
      activeFile: state.activeFile,
      viewMode: state.viewMode,
      tabIndentEnabled: state.tabIndentEnabled,
      selectedStageFiles: [...state.selectedStageFiles],
      commitMessage: state.commitMessage,
      auditLog: state.auditLog.map((e) => ({ ...e }))
    };
  }

  function serializeBoundedSnapshot(): string {
    let snap = buildSnapshot();
    let raw = JSON.stringify(snap);
    while (countUtf8Bytes(raw) > maxSnapshotBytes && snap.auditLog.length > 0) {
      snap = { ...snap, auditLog: snap.auditLog.slice(Math.max(1, Math.floor(snap.auditLog.length / 4))) };
      raw = JSON.stringify(snap);
    }
    if (countUtf8Bytes(raw) > maxSnapshotBytes) {
      snap = {
        ...snap,
        commitMessage: snap.commitMessage.slice(0, 80),
        selectedStageFiles: snap.selectedStageFiles.slice(0, 8),
        auditLog: []
      };
      raw = JSON.stringify(snap);
    }
    return raw;
  }

  function persistSnapshot(): void {
    const raw = serializeBoundedSnapshot();
    state.snapshotBytes = countUtf8Bytes(raw);
    if (!storage) return;
    try {
      storage.setItem(storageKey, raw);
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      state.storageWarning = `Failed to persist Forge snapshot: ${msg}`;
    }
  }

  function emit(shouldPersist = true): void {
    if (shouldPersist) {
      persistSnapshot();
    }
    const snap = cloneState(state);
    for (const listener of listeners) {
      listener(snap);
    }
  }

  // Recover snapshot safely on initialization
  if (storage) {
    try {
      const savedRaw = storage.getItem(storageKey);
      if (savedRaw !== null) {
        const parsed = parseForgeSnapshot(savedRaw, maxSnapshotBytes, maxOpenTabs, maxAuditEntries);
        if (parsed.ok) {
          state.openTabs = parsed.value.openTabs;
          state.activeFile = parsed.value.activeFile;
          state.viewMode = parsed.value.viewMode;
          state.tabIndentEnabled = parsed.value.tabIndentEnabled;
          state.selectedStageFiles = parsed.value.selectedStageFiles;
          state.commitMessage = parsed.value.commitMessage;
          state.auditLog = parsed.value.auditLog;
          state.snapshotBytes = countUtf8Bytes(savedRaw);
        } else {
          state.storageWarning = `Recovered from invalid Forge snapshot: ${parsed.reason}`;
          pushAudit('snapshot.recover', parsed.reason, false);
        }
      }
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      state.storageWarning = `Recovered from unreadable Forge storage: ${msg}`;
      pushAudit('snapshot.error', msg, false);
    }
  }

  return {
    maxOpenTabs,
    maxUndoHistory,
    maxAuditEntries,
    maxSnapshotBytes,

    getState(): ForgeControllerState {
      return cloneState(state);
    },

    subscribe(listener: (next: ForgeControllerState) => void): () => void {
      listeners.add(listener);
      listener(cloneState(state));
      return () => {
        listeners.delete(listener);
      };
    },

    isTabDirty(relPath: string): boolean {
      const buf = state.buffers[relPath];
      return Boolean(buf && buf.draftContent !== buf.savedContent);
    },

    getActiveBuffer(): ForgeTabBuffer | null {
      const buf = state.buffers[state.activeFile];
      return buf ? cloneBuffer(buf) : null;
    },

    getActiveDiff(contextLines = 3): ForgeUnifiedDiff | null {
      const buf = state.buffers[state.activeFile];
      if (!buf || !buf.loadedFromTauri) return null;
      return computeInMemoryDiff(buf.path, buf.savedContent, buf.draftContent, contextLines);
    },

    openTab(relPath: string): ForgeResult<string> {
      const valid = validateForgePath(relPath);
      if (!valid.ok) {
        state.notice = { tone: 'error', text: valid.reason };
        pushAudit('tab.open', `Blocked invalid path: ${valid.reason}`, false, relPath);
        emit(false);
        return { ok: false, code: 'INVALID_PATH', reason: valid.reason };
      }
      const norm = valid.normalized;
      if (!state.openTabs.includes(norm)) {
        state.openTabs = [...state.openTabs.slice(-(maxOpenTabs - 1)), norm];
      }
      state.activeFile = norm;
      pushAudit('tab.open', `Opened ${norm}`, true, norm);
      emit();
      return { ok: true, value: norm };
    },

    closeTab(relPath: string): boolean {
      if (state.openTabs.length <= 1) return false;
      if (!state.openTabs.includes(relPath)) return false;
      state.openTabs = state.openTabs.filter((t) => t !== relPath);
      if (state.activeFile === relPath) {
        state.activeFile = state.openTabs[0];
      }
      pushAudit('tab.close', `Closed ${relPath}`, true, relPath);
      emit();
      return true;
    },

    setBufferLoaded(
      relPath: string,
      payload: { content: string; lineCount?: number; truncated?: boolean }
    ): void {
      state.buffers = {
        ...state.buffers,
        [relPath]: {
          path: relPath,
          savedContent: payload.content,
          draftContent: payload.content,
          lineCount: payload.lineCount ?? countLines(payload.content),
          truncated: Boolean(payload.truncated),
          undoStack: [],
          redoStack: [],
          loadedFromTauri: true,
          error: null
        }
      };
      emit(false);
    },

    setBufferError(relPath: string, error: string): void {
      state.buffers = {
        ...state.buffers,
        [relPath]: {
          path: relPath,
          savedContent: '',
          draftContent: '',
          lineCount: 0,
          truncated: false,
          undoStack: [],
          redoStack: [],
          loadedFromTauri: false,
          error
        }
      };
      emit(false);
    },

    updateDraft(nextContent: string, relPath = state.activeFile): boolean {
      const buf = state.buffers[relPath];
      if (!buf || buf.draftContent === nextContent) return false;
      const nextUndo = [...buf.undoStack.slice(-(maxUndoHistory - 1)), buf.draftContent];
      state.buffers = {
        ...state.buffers,
        [relPath]: {
          ...buf,
          draftContent: nextContent,
          lineCount: countLines(nextContent),
          undoStack: nextUndo,
          redoStack: []
        }
      };
      emit(false);
      return true;
    },

    undoEdit(relPath = state.activeFile): boolean {
      const buf = state.buffers[relPath];
      if (!buf || buf.undoStack.length === 0) return false;
      const previous = buf.undoStack[buf.undoStack.length - 1];
      state.buffers = {
        ...state.buffers,
        [relPath]: {
          ...buf,
          draftContent: previous,
          lineCount: countLines(previous),
          undoStack: buf.undoStack.slice(0, -1),
          redoStack: [...buf.redoStack.slice(-(maxUndoHistory - 1)), buf.draftContent]
        }
      };
      emit(false);
      return true;
    },

    redoEdit(relPath = state.activeFile): boolean {
      const buf = state.buffers[relPath];
      if (!buf || buf.redoStack.length === 0) return false;
      const next = buf.redoStack[buf.redoStack.length - 1];
      state.buffers = {
        ...state.buffers,
        [relPath]: {
          ...buf,
          draftContent: next,
          lineCount: countLines(next),
          undoStack: [...buf.undoStack.slice(-(maxUndoHistory - 1)), buf.draftContent],
          redoStack: buf.redoStack.slice(0, -1)
        }
      };
      emit(false);
      return true;
    },

    markBufferSaved(relPath: string, savedContent: string, sha256Prefix?: string): void {
      const existing = state.buffers[relPath];
      if (existing) {
        state.buffers = {
          ...state.buffers,
          [relPath]: {
            ...existing,
            savedContent
          }
        };
      }
      pushAudit('buffer.save', `Saved ${relPath}`, true, relPath, sha256Prefix);
      emit();
    },

    setViewMode(mode: ForgeViewMode): void {
      if (state.viewMode === mode) return;
      state.viewMode = mode;
      emit();
    },

    setTabIndentEnabled(enabled: boolean): void {
      if (state.tabIndentEnabled === enabled) return;
      state.tabIndentEnabled = enabled;
      emit();
    },

    toggleStageSelection(relPath: string): void {
      if (state.selectedStageFiles.includes(relPath)) {
        state.selectedStageFiles = state.selectedStageFiles.filter((p) => p !== relPath);
      } else {
        const valid = validateForgePath(relPath);
        if (!valid.ok) {
          state.notice = { tone: 'error', text: valid.reason };
          emit(false);
          return;
        }
        state.selectedStageFiles = [...state.selectedStageFiles, valid.normalized];
      }
      emit();
    },

    reconcileStageableFiles(changedFiles: readonly string[]): string[] {
      const stageable = extractStageablePaths(changedFiles);
      const validSet = new Set(stageable);
      const nextSelected = state.selectedStageFiles.filter((f) => validSet.has(f));
      if (nextSelected.length !== state.selectedStageFiles.length) {
        state.selectedStageFiles = nextSelected;
        emit();
      }
      return stageable;
    },

    clearStageSelection(): void {
      state.selectedStageFiles = [];
      emit();
    },

    setCommitMessage(message: string): void {
      state.commitMessage = message;
      emit();
    },

    setPendingApproval(approval: ForgePendingApproval | null): void {
      state.pendingApproval = approval;
      emit(false);
    },

    setNotice(notice: ForgeNotice | null): void {
      state.notice = notice;
      emit(false);
    },

    clearNotice(): void {
      state.notice = null;
      emit(false);
    },

    recordAudit(
      kind: ForgeAuditEventKind,
      detail: string,
      ok = true,
      path?: string,
      sha256Prefix?: string
    ): void {
      pushAudit(kind, detail, ok, path, sha256Prefix);
      emit();
    },

    async prepareWriteRequest(relPath = state.activeFile): Promise<ForgeResult<ForgeShieldWriteRequest>> {
      const buf = state.buffers[relPath];
      const res = await buildShieldWriteRequest(buf);
      if (!res.ok) {
        const auditKind: ForgeAuditEventKind =
          res.code === 'TRUNCATED_READ' ? 'buffer.truncated_block' : 'shield.reject';
        pushAudit(auditKind, res.reason, false, relPath);
        state.notice = { tone: 'error', text: res.reason };
        emit();
        return res;
      }
      pushAudit(
        'shield.request',
        `Prepared fs.write (${res.value.bytes} B)`,
        true,
        res.value.resource,
        res.value.contentSha256
      );
      emit();
      return res;
    },

    async prepareStageRequest(
      relPaths: readonly string[] = state.selectedStageFiles
    ): Promise<ForgeResult<ForgeShieldStageRequest>> {
      const res = await buildShieldStageRequest(relPaths);
      if (!res.ok) {
        pushAudit('shield.reject', res.reason, false);
        state.notice = { tone: 'error', text: res.reason };
        emit();
        return res;
      }
      pushAudit(
        'shield.request',
        `Prepared git.stage (${res.value.payload.relPaths.length} file(s))`,
        true,
        res.value.resource,
        res.value.contentSha256
      );
      emit();
      return res;
    },

    async prepareCommitRequest(
      rawMessage: string = state.commitMessage
    ): Promise<ForgeResult<ForgeShieldCommitRequest>> {
      const res = await buildShieldCommitRequest(rawMessage);
      if (!res.ok) {
        pushAudit('shield.reject', res.reason, false);
        state.notice = { tone: 'error', text: res.reason };
        emit();
        return res;
      }
      pushAudit(
        'shield.request',
        `Prepared git.commit (${res.value.payload.message.slice(0, 60)})`,
        true,
        undefined,
        res.value.contentSha256
      );
      emit();
      return res;
    },

    exportSnapshot(): string {
      return serializeBoundedSnapshot();
    },

    importSnapshot(rawJson: string): ForgeResult<ForgeSnapshot> {
      const parsed = parseForgeSnapshot(rawJson, maxSnapshotBytes, maxOpenTabs, maxAuditEntries);
      if (!parsed.ok) {
        state.storageWarning = parsed.reason;
        pushAudit('snapshot.error', parsed.reason, false);
        emit();
        return parsed;
      }
      state.openTabs = parsed.value.openTabs;
      state.activeFile = parsed.value.activeFile;
      state.viewMode = parsed.value.viewMode;
      state.tabIndentEnabled = parsed.value.tabIndentEnabled;
      state.selectedStageFiles = parsed.value.selectedStageFiles;
      state.commitMessage = parsed.value.commitMessage;
      state.auditLog = parsed.value.auditLog;
      state.storageWarning = null;
      emit();
      return parsed;
    },

    reset(clearStorage = true): void {
      state = {
        openTabs: [defaultFiles[0]],
        activeFile: defaultFiles[0],
        buffers: {},
        viewMode: 'code',
        tabIndentEnabled: true,
        selectedStageFiles: [],
        commitMessage: '',
        pendingApproval: null,
        notice: null,
        auditLog: [],
        storageWarning: null,
        snapshotBytes: 0
      };
      if (clearStorage && storage && typeof storage.removeItem === 'function') {
        try {
          storage.removeItem(storageKey);
        } catch {
          // ignore storage cleanup errors
        }
      }
      emit(!clearStorage);
    }
  };
}

export type ForgeController = ReturnType<typeof createForgeController>;
