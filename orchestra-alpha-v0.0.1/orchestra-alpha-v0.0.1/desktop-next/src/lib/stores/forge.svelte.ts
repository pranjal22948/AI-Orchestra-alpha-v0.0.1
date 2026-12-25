// SPDX-License-Identifier: Apache-2.0
// Svelte 5 reactive store wrapper over ForgeController (forge-controller.ts).

import {
  computeInMemoryDiff,
  createForgeController,
  type ForgeAuditEntry,
  type ForgeAuditEventKind,
  type ForgeControllerOptions,
  type ForgeNotice,
  type ForgePendingApproval,
  type ForgeTabBuffer,
  type ForgeUnifiedDiff,
  type ForgeViewMode
} from '../utils/forge-controller';

export function createForgeStore(options: ForgeControllerOptions = {}) {
  const controller = createForgeController(options);
  const initial = controller.getState();

  let openTabs = $state<string[]>(initial.openTabs);
  let activeFile = $state<string>(initial.activeFile);
  let buffers = $state<Record<string, ForgeTabBuffer>>(initial.buffers);
  let viewMode = $state<ForgeViewMode>(initial.viewMode);
  let tabIndentEnabled = $state<boolean>(initial.tabIndentEnabled);
  let selectedStageFiles = $state<string[]>(initial.selectedStageFiles);
  let commitMessage = $state<string>(initial.commitMessage);
  let pendingApproval = $state<ForgePendingApproval | null>(initial.pendingApproval);
  let notice = $state<ForgeNotice | null>(initial.notice);
  let auditLog = $state<ForgeAuditEntry[]>(initial.auditLog);
  let storageWarning = $state<string | null>(initial.storageWarning);
  let snapshotBytes = $state<number>(initial.snapshotBytes);

  controller.subscribe((next) => {
    openTabs = next.openTabs;
    activeFile = next.activeFile;
    buffers = next.buffers;
    viewMode = next.viewMode;
    tabIndentEnabled = next.tabIndentEnabled;
    selectedStageFiles = next.selectedStageFiles;
    commitMessage = next.commitMessage;
    pendingApproval = next.pendingApproval;
    notice = next.notice;
    auditLog = next.auditLog;
    storageWarning = next.storageWarning;
    snapshotBytes = next.snapshotBytes;
  });

  return {
    get maxOpenTabs() {
      return controller.maxOpenTabs;
    },
    get maxUndoHistory() {
      return controller.maxUndoHistory;
    },
    get maxAuditEntries() {
      return controller.maxAuditEntries;
    },
    get maxSnapshotBytes() {
      return controller.maxSnapshotBytes;
    },
    get openTabs() {
      return openTabs;
    },
    get activeFile() {
      return activeFile;
    },
    get buffers() {
      return buffers;
    },
    get viewMode() {
      return viewMode;
    },
    get tabIndentEnabled() {
      return tabIndentEnabled;
    },
    get selectedStageFiles() {
      return selectedStageFiles;
    },
    get commitMessage() {
      return commitMessage;
    },
    get pendingApproval() {
      return pendingApproval;
    },
    get notice() {
      return notice;
    },
    get auditLog() {
      return auditLog;
    },
    get storageWarning() {
      return storageWarning;
    },
    get snapshotBytes() {
      return snapshotBytes;
    },
    isTabDirty(relPath: string): boolean {
      const buf = buffers[relPath];
      return Boolean(buf && buf.draftContent !== buf.savedContent);
    },
    getActiveDiff(contextLines = 3): ForgeUnifiedDiff | null {
      const buf = buffers[activeFile];
      if (!buf || !buf.loadedFromTauri) return null;
      return computeInMemoryDiff(buf.path, buf.savedContent, buf.draftContent, contextLines);
    },
    openTab(relPath: string) {
      return controller.openTab(relPath);
    },
    closeTab(relPath: string) {
      return controller.closeTab(relPath);
    },
    setBufferLoaded(
      relPath: string,
      payload: { content: string; lineCount?: number; truncated?: boolean }
    ) {
      controller.setBufferLoaded(relPath, payload);
    },
    setBufferError(relPath: string, error: string) {
      controller.setBufferError(relPath, error);
    },
    updateDraft(nextContent: string, relPath?: string) {
      return controller.updateDraft(nextContent, relPath);
    },
    undoEdit(relPath?: string) {
      return controller.undoEdit(relPath);
    },
    redoEdit(relPath?: string) {
      return controller.redoEdit(relPath);
    },
    markBufferSaved(relPath: string, savedContent: string, sha256Prefix?: string) {
      controller.markBufferSaved(relPath, savedContent, sha256Prefix);
    },
    setViewMode(mode: ForgeViewMode) {
      controller.setViewMode(mode);
    },
    setTabIndentEnabled(enabled: boolean) {
      controller.setTabIndentEnabled(enabled);
    },
    toggleStageSelection(relPath: string) {
      controller.toggleStageSelection(relPath);
    },
    reconcileStageableFiles(changedFiles: readonly string[]) {
      return controller.reconcileStageableFiles(changedFiles);
    },
    clearStageSelection() {
      controller.clearStageSelection();
    },
    setCommitMessage(message: string) {
      controller.setCommitMessage(message);
    },
    setPendingApproval(approval: ForgePendingApproval | null) {
      controller.setPendingApproval(approval);
    },
    setNotice(next: ForgeNotice | null) {
      controller.setNotice(next);
    },
    clearNotice() {
      controller.clearNotice();
    },
    recordAudit(
      kind: ForgeAuditEventKind,
      detail: string,
      ok = true,
      path?: string,
      sha256Prefix?: string
    ) {
      controller.recordAudit(kind, detail, ok, path, sha256Prefix);
    },
    prepareWriteRequest(relPath?: string) {
      return controller.prepareWriteRequest(relPath);
    },
    prepareStageRequest(relPaths?: readonly string[]) {
      return controller.prepareStageRequest(relPaths);
    },
    prepareCommitRequest(rawMessage?: string) {
      return controller.prepareCommitRequest(rawMessage);
    },
    exportSnapshot() {
      return controller.exportSnapshot();
    },
    importSnapshot(rawJson: string) {
      return controller.importSnapshot(rawJson);
    },
    reset(clearStorage = true) {
      controller.reset(clearStorage);
    }
  };
}

export const forgeStore = createForgeStore();
