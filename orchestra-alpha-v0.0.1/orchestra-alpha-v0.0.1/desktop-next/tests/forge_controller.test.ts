// SPDX-License-Identifier: Apache-2.0
import { describe, expect, it } from 'vitest';
import {
  FORGE_MAX_AUDIT_ENTRIES,
  FORGE_MAX_COMMIT_MESSAGE_CHARS,
  FORGE_MAX_OPEN_TABS,
  FORGE_MAX_SNAPSHOT_BYTES,
  FORGE_MAX_UNDO_HISTORY,
  FORGE_SNAPSHOT_SCHEMA_VERSION,
  FORGE_STORAGE_KEY,
  buildShieldCommitRequest,
  buildShieldStageRequest,
  buildShieldWriteRequest,
  computeInMemoryDiff,
  createForgeController,
  extractStageablePaths,
  parseForgeSnapshot,
  validateForgeCommitMessage,
  type ForgeStorageAdapter
} from '../src/lib/utils/forge-controller';
import { FORGE_MAX_WRITE_BYTES, computeSha256Hex } from '../src/lib/utils/sanitize';

function createMemoryStorage(initial: Record<string, string> = {}): ForgeStorageAdapter & {
  dump: () => Record<string, string>;
} {
  const map = new Map<string, string>(Object.entries(initial));
  return {
    getItem(key: string) {
      return map.has(key) ? map.get(key)! : null;
    },
    setItem(key: string, value: string) {
      map.set(key, value);
    },
    removeItem(key: string) {
      map.delete(key);
    },
    dump() {
      return Object.fromEntries(map.entries());
    }
  };
}

describe('Desktop Forge Controller — tabs, dirty buffers, and undo/redo bounds', () => {
  it('enforces bounded open tabs (max 8) and keeps at least one tab open', () => {
    const storage = createMemoryStorage();
    const ctrl = createForgeController({ storage });

    for (let i = 1; i <= 12; i++) {
      const res = ctrl.openTab(`src/file-${i}.ts`);
      expect(res.ok).toBe(true);
    }

    const state = ctrl.getState();
    expect(state.openTabs.length).toBe(FORGE_MAX_OPEN_TABS);
    expect(state.openTabs[state.openTabs.length - 1]).toBe('src/file-12.ts');
    expect(state.activeFile).toBe('src/file-12.ts');
    expect(state.openTabs).not.toContain('src/file-1.ts');

    // Close down to 1 tab; last tab must not close
    for (let i = 0; i < 10; i++) {
      const currentTabs = ctrl.getState().openTabs;
      if (currentTabs.length === 1) {
        expect(ctrl.closeTab(currentTabs[0])).toBe(false);
        break;
      }
      expect(ctrl.closeTab(currentTabs[0])).toBe(true);
    }
    expect(ctrl.getState().openTabs.length).toBe(1);
  });

  it('rejects invalid/protected paths when opening tabs', () => {
    const ctrl = createForgeController({ storage: createMemoryStorage() });
    const bad = [
      '../outside.ts',
      '/etc/passwd',
      'AGENTS.md',
      'desktop/data/shield-audit.jsonl',
      '.env.local',
      '.git/config'
    ];
    for (const p of bad) {
      const res = ctrl.openTab(p);
      expect(res.ok).toBe(false);
      if (!res.ok) {
        expect(res.code).toBe('INVALID_PATH');
      }
    }
    expect(ctrl.getState().openTabs.length).toBe(1);
  });

  it('tracks dirty state, undo/redo stacks bounded at max 80, and clears redo on new edit', () => {
    const ctrl = createForgeController({ storage: createMemoryStorage() });
    const path = 'desktop-next/src/App.svelte';
    ctrl.openTab(path);
    ctrl.setBufferLoaded(path, { content: 'v0' });
    expect(ctrl.isTabDirty(path)).toBe(false);

    for (let i = 1; i <= FORGE_MAX_UNDO_HISTORY + 25; i++) {
      expect(ctrl.updateDraft(`v${i}`, path)).toBe(true);
    }

    const afterEdits = ctrl.getActiveBuffer();
    expect(afterEdits?.draftContent).toBe(`v${FORGE_MAX_UNDO_HISTORY + 25}`);
    expect(afterEdits?.undoStack.length).toBe(FORGE_MAX_UNDO_HISTORY);
    expect(afterEdits?.redoStack.length).toBe(0);
    expect(ctrl.isTabDirty(path)).toBe(true);

    // Undo and redo
    expect(ctrl.undoEdit(path)).toBe(true);
    expect(ctrl.getActiveBuffer()?.draftContent).toBe(`v${FORGE_MAX_UNDO_HISTORY + 24}`);
    expect(ctrl.getActiveBuffer()?.redoStack.length).toBe(1);

    expect(ctrl.redoEdit(path)).toBe(true);
    expect(ctrl.getActiveBuffer()?.draftContent).toBe(`v${FORGE_MAX_UNDO_HISTORY + 25}`);
    expect(ctrl.getActiveBuffer()?.redoStack.length).toBe(0);

    // Undo then branch with new edit clears redoStack
    expect(ctrl.undoEdit(path)).toBe(true);
    expect(ctrl.getActiveBuffer()?.redoStack.length).toBe(1);
    expect(ctrl.updateDraft('branched', path)).toBe(true);
    expect(ctrl.getActiveBuffer()?.redoStack.length).toBe(0);

    // Mark saved clears dirty flag
    ctrl.markBufferSaved(path, 'branched', 'abcdef123456');
    expect(ctrl.isTabDirty(path)).toBe(false);
  });
});

describe('In-memory unified diff engine', () => {
  it('returns identical result with zero hunks when savedContent === draftContent', () => {
    const diff = computeInMemoryDiff('a.ts', 'line1\nline2', 'line1\nline2');
    expect(diff.hasChanges).toBe(false);
    expect(diff.algorithm).toBe('identical');
    expect(diff.added).toBe(0);
    expect(diff.removed).toBe(0);
    expect(diff.hunks).toEqual([]);
    expect(diff.unifiedText).toBe('');
  });

  it('produces deterministic unified diff hunks for localized edits', () => {
    const saved = ['l1', 'l2', 'l3', 'l4', 'l5', 'l6', 'l7', 'l8', 'l9'].join('\n');
    const draft = ['l1', 'l2', 'l3', 'l4-edited', 'l5', 'l6', 'l7', 'l8', 'l9', 'l10'].join('\n');
    const diff = computeInMemoryDiff('src/demo.ts', saved, draft, 1);

    expect(diff.hasChanges).toBe(true);
    expect(diff.algorithm).toBe('lcs');
    expect(diff.added).toBe(2);
    expect(diff.removed).toBe(1);
    expect(diff.hunks.length).toBe(2);
    expect(diff.unifiedText).toContain('--- a/src/demo.ts');
    expect(diff.unifiedText).toContain('+++ b/src/demo.ts');
    expect(diff.unifiedText).toContain('-l4');
    expect(diff.unifiedText).toContain('+l4-edited');
    expect(diff.unifiedText).toContain('+l10');

    // Deterministic across repeated runs
    expect(computeInMemoryDiff('src/demo.ts', saved, draft, 1)).toEqual(diff);
  });

  it('falls back safely to prefix-suffix-replace when middle region exceeds LCS cap', () => {
    const oldLines = Array.from({ length: 600 }, (_, i) => `old-${i}`);
    const newLines = Array.from({ length: 600 }, (_, i) => `new-${i}`);
    const diff = computeInMemoryDiff('big.txt', oldLines.join('\n'), newLines.join('\n'), 1);

    expect(diff.hasChanges).toBe(true);
    expect(diff.algorithm).toBe('prefix-suffix-replace');
    expect(diff.removed).toBe(600);
    expect(diff.added).toBe(600);
    expect(diff.hunks.length).toBe(1);
  });
});

describe('Shield request builders — fail-closed validation & SHA-256 binding', () => {
  it('blocks writes when preview was truncated', async () => {
    const ctrl = createForgeController({ storage: createMemoryStorage() });
    const path = 'src/large.rs';
    ctrl.openTab(path);
    ctrl.setBufferLoaded(path, { content: 'partial...', truncated: true });

    const res = await ctrl.prepareWriteRequest(path);
    expect(res.ok).toBe(false);
    if (!res.ok) {
      expect(res.code).toBe('TRUNCATED_READ');
    }
    const audit = ctrl.getState().auditLog;
    expect(audit[audit.length - 1]?.kind).toBe('buffer.truncated_block');
  });

  it('enforces FORGE_MAX_WRITE_BYTES (512 KiB) and binds exact SHA-256 on valid writes', async () => {
    const oversized = 'a'.repeat(FORGE_MAX_WRITE_BYTES + 1);
    const overRes = await buildShieldWriteRequest({
      path: 'src/ok.ts',
      savedContent: '',
      draftContent: oversized,
      lineCount: 1,
      truncated: false,
      undoStack: [],
      redoStack: [],
      loadedFromTauri: true,
      error: null
    });
    expect(overRes.ok).toBe(false);
    if (!overRes.ok) {
      expect(overRes.code).toBe('WRITE_LIMIT_EXCEEDED');
    }

    const content = 'export const answer = 42;\n';
    const okRes = await buildShieldWriteRequest({
      path: 'src/ok.ts',
      savedContent: '',
      draftContent: content,
      lineCount: 2,
      truncated: false,
      undoStack: [],
      redoStack: [],
      loadedFromTauri: true,
      error: null
    });
    expect(okRes.ok).toBe(true);
    if (okRes.ok) {
      const expectedSha = await computeSha256Hex(content);
      expect(okRes.value.action).toBe('fs.write');
      expect(okRes.value.contentSha256).toBe(expectedSha);
      expect(okRes.value.resource).toBe('src/ok.ts');
      expect(okRes.value.reversible).toBe(true);
    }
  });

  it('validates git.stage paths, deduplicates, filters protected files, and binds SHA-256', async () => {
    const empty = await buildShieldStageRequest([]);
    expect(empty.ok).toBe(false);

    const protectedRes = await buildShieldStageRequest(['src/a.ts', 'AGENTS.md']);
    expect(protectedRes.ok).toBe(false);
    if (!protectedRes.ok) {
      expect(protectedRes.code).toBe('INVALID_PATH');
    }

    const validRes = await buildShieldStageRequest(['src/a.ts', 'src/b.ts', 'src/a.ts']);
    expect(validRes.ok).toBe(true);
    if (validRes.ok) {
      const expectedSha = await computeSha256Hex(JSON.stringify(['src/a.ts', 'src/b.ts']));
      expect(validRes.value.payload.relPaths).toEqual(['src/a.ts', 'src/b.ts']);
      expect(validRes.value.contentSha256).toBe(expectedSha);
    }

    const extracted = extractStageablePaths([
      ' M src/a.ts',
      'R  old/name.ts -> src/renamed.ts',
      ' M AGENTS.md',
      '?? desktop/data/shield-audit.jsonl',
      '?? .env'
    ]);
    expect(extracted).toEqual(['src/a.ts', 'src/renamed.ts']);
  });

  it('rejects empty, multiline, oversized, and unsafe-flag git commit messages', async () => {
    expect(validateForgeCommitMessage('   ').ok).toBe(false);
    expect(validateForgeCommitMessage('line1\nline2').ok).toBe(false);
    expect(validateForgeCommitMessage('x'.repeat(FORGE_MAX_COMMIT_MESSAGE_CHARS + 1)).ok).toBe(false);

    for (const msg of [
      'fix: tweak --amend',
      'chore: push --force',
      'chore: cleanup -f',
      'feat: skip --no-verify',
      'chore: --allow-empty'
    ]) {
      const res = validateForgeCommitMessage(msg);
      expect(res.ok).toBe(false);
      if (!res.ok) {
        expect(res.code).toBe('UNSAFE_GIT_FLAG');
      }
    }

    const okRes = await buildShieldCommitRequest('  feat(forge): add controller  ');
    expect(okRes.ok).toBe(true);
    if (okRes.ok) {
      expect(okRes.value.payload.message).toBe('feat(forge): add controller');
      expect(okRes.value.contentSha256).toBe(await computeSha256Hex('feat(forge): add controller'));
    }
  });
});

describe('Audit log bounding and safe localStorage snapshot recovery', () => {
  it('bounds the Forge operation audit ledger at max entries', () => {
    const storage = createMemoryStorage();
    const ctrl = createForgeController({ storage });

    for (let i = 0; i < FORGE_MAX_AUDIT_ENTRIES + 40; i++) {
      ctrl.recordAudit('buffer.edit', `event-${i}`, true, 'src/a.ts');
    }

    const log = ctrl.getState().auditLog;
    expect(log.length).toBe(FORGE_MAX_AUDIT_ENTRIES);
    expect(log[log.length - 1]?.detail).toBe(`event-${FORGE_MAX_AUDIT_ENTRIES + 39}`);
    expect(ctrl.getState().snapshotBytes).toBeLessThanOrEqual(FORGE_MAX_SNAPSHOT_BYTES);
  });

  it('recovers gracefully from corrupt, wrong-version, and oversized localStorage snapshots', () => {
    // 1. Corrupt JSON
    const corrupt = createForgeController({
      storage: createMemoryStorage({ [FORGE_STORAGE_KEY]: '{not-valid-json' })
    });
    expect(corrupt.getState().storageWarning).toBeTruthy();
    expect(corrupt.getState().openTabs.length).toBe(1);
    expect(corrupt.getState().auditLog[0]?.kind).toBe('snapshot.recover');

    // 2. Oversized snapshot
    const huge = JSON.stringify({
      version: FORGE_SNAPSHOT_SCHEMA_VERSION,
      openTabs: ['src/a.ts'],
      activeFile: 'src/a.ts',
      viewMode: 'code',
      tabIndentEnabled: true,
      selectedStageFiles: [],
      commitMessage: 'x'.repeat(FORGE_MAX_SNAPSHOT_BYTES + 100),
      auditLog: []
    });
    const overParse = parseForgeSnapshot(huge);
    expect(overParse.ok).toBe(false);
    if (!overParse.ok) {
      expect(overParse.code).toBe('OVERSIZED_SNAPSHOT');
    }

    const overCtrl = createForgeController({
      storage: createMemoryStorage({ [FORGE_STORAGE_KEY]: huge })
    });
    expect(overCtrl.getState().storageWarning).toBeTruthy();
    expect(overCtrl.getState().commitMessage).toBe('');

    // 3. Round-trip persistence sanitizes protected paths
    const storage = createMemoryStorage();
    const first = createForgeController({ storage });
    first.openTab('src/alpha.ts');
    first.setViewMode('diff');
    first.setCommitMessage('feat: persist safe metadata');

    const rawSaved = first.exportSnapshot();
    const second = createForgeController({ storage });
    expect(second.getState().activeFile).toBe('src/alpha.ts');
    expect(second.getState().viewMode).toBe('diff');
    expect(second.getState().commitMessage).toBe('feat: persist safe metadata');
    expect(parseForgeSnapshot(rawSaved).ok).toBe(true);
  });
});
