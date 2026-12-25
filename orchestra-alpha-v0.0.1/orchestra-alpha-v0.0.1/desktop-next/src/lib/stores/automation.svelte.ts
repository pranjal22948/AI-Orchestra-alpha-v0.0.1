// SPDX-License-Identifier: Apache-2.0
// Svelte 5 reactive store wrapper over AutomationController (automation-controller.ts).

import type { Connection } from '@xyflow/svelte';
import type { OrchestraWorkflowV21, WorkflowNodeData } from '../types/orchestra';
import type { WorkflowRunResult } from '../services/backend';
import {
  createAutomationController,
  filterCatalog,
  MAX_HISTORY_ENTRIES,
  MAX_UI_EDGES,
  MAX_UI_NODES,
  STORAGE_KEY,
  type AutomationControllerOptions,
  type CatalogNodeItem,
  type CoalescedHistoryEntry,
  type FlowEdge,
  type FlowNode,
  type GraphSnapshot
} from '../utils/automation-controller';

export { MAX_HISTORY_ENTRIES, MAX_UI_EDGES, MAX_UI_NODES, STORAGE_KEY };

export function createAutomationStore(options: AutomationControllerOptions = {}) {
  const controller = createAutomationController(options);
  const initial = controller.getState();

  let nodes = $state.raw<FlowNode[]>(initial.nodes);
  let edges = $state.raw<FlowEdge[]>(initial.edges);
  let payload = $state<string>(initial.payload);
  let libQuery = $state<string>(initial.libQuery);
  let selectedId = $state<string | null>(initial.selectedId);
  let selectedEdgeId = $state<string | null>(initial.selectedEdgeId);
  let undoStack = $state.raw<CoalescedHistoryEntry<GraphSnapshot>[]>(initial.undoStack);
  let redoStack = $state.raw<CoalescedHistoryEntry<GraphSnapshot>[]>(initial.redoStack);
  let runSummary = $state<string | null>(initial.runSummary);
  let notice = $state<string | null>(initial.notice);
  let running = $state<boolean>(initial.running);
  let storageWarning = $state<string | null>(initial.storageWarning);

  const filteredCatalog = $derived(filterCatalog(libQuery));
  const selectedNode = $derived(nodes.find((n) => n.id === selectedId) ?? null);
  const canUndo = $derived(undoStack.length > 0);
  const canRedo = $derived(redoStack.length > 0);

  controller.subscribe((next) => {
    nodes = next.nodes;
    edges = next.edges;
    payload = next.payload;
    libQuery = next.libQuery;
    selectedId = next.selectedId;
    selectedEdgeId = next.selectedEdgeId;
    undoStack = next.undoStack;
    redoStack = next.redoStack;
    runSummary = next.runSummary;
    notice = next.notice;
    running = next.running;
    storageWarning = next.storageWarning;
  });

  return {
    get storageKey() {
      return controller.storageKey;
    },
    get maxUiNodes() {
      return controller.maxUiNodes;
    },
    get maxUiEdges() {
      return controller.maxUiEdges;
    },
    get maxHistoryEntries() {
      return controller.maxHistoryEntries;
    },
    get nodes() {
      return nodes;
    },
    set nodes(next: FlowNode[]) {
      controller.setNodes(next);
    },
    get edges() {
      return edges;
    },
    set edges(next: FlowEdge[]) {
      controller.setEdges(next);
    },
    get payload() {
      return payload;
    },
    set payload(next: string) {
      controller.setPayload(next);
    },
    get libQuery() {
      return libQuery;
    },
    set libQuery(next: string) {
      controller.setLibQuery(next);
    },
    get selectedId() {
      return selectedId;
    },
    get selectedEdgeId() {
      return selectedEdgeId;
    },
    get selectedNode() {
      return selectedNode;
    },
    get filteredCatalog() {
      return filteredCatalog;
    },
    get undoStack() {
      return undoStack;
    },
    get redoStack() {
      return redoStack;
    },
    get canUndo() {
      return canUndo;
    },
    get canRedo() {
      return canRedo;
    },
    get runSummary() {
      return runSummary;
    },
    get notice() {
      return notice;
    },
    get running() {
      return running;
    },
    get storageWarning() {
      return storageWarning;
    },
    setSelectedNode(id: string | null) {
      controller.setSelectedNode(id);
    },
    setSelectedEdge(id: string | null) {
      controller.setSelectedEdge(id);
    },
    setNotice(next: string | null) {
      controller.setNotice(next);
    },
    pushHistory(coalesceKey?: string) {
      controller.pushHistory(coalesceKey);
    },
    undo() {
      return controller.undo();
    },
    redo() {
      return controller.redo();
    },
    isValidConnection(connection: { source: string; target: string }) {
      return controller.isValidConnection(connection);
    },
    onBeforeConnect(connection: Connection): FlowEdge | false {
      return controller.connect(connection);
    },
    addCatalogNodeAt(item: CatalogNodeItem, pos?: { x: number; y: number }) {
      return controller.addCatalogNodeAt(item, pos);
    },
    deleteSelected() {
      return controller.deleteSelected();
    },
    updateSelectedData(patch: Partial<WorkflowNodeData>, coalesceKey?: string) {
      return controller.updateSelectedData(patch, coalesceKey);
    },
    updateSelectedConfig(key: string, value: string) {
      return controller.updateSelectedConfig(key, value);
    },
    startBlankWorkflow() {
      controller.startBlankWorkflow();
    },
    loadBranchingTemplate() {
      controller.loadBranchingTemplate();
    },
    importWorkflowJson(rawJson: string) {
      return controller.importWorkflowJson(rawJson);
    },
    buildSchema(): OrchestraWorkflowV21 {
      return controller.buildSchema();
    },
    runWithExecutor(executor: (schema: OrchestraWorkflowV21) => Promise<WorkflowRunResult>) {
      return controller.runWithExecutor(executor);
    },
    persist() {
      return controller.persist();
    },
    reset(clearStorage = true) {
      controller.reset(clearStorage);
    }
  };
}

export type AutomationStore = ReturnType<typeof createAutomationStore>;
