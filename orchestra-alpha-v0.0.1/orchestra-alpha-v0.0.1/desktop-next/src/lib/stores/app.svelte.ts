import type {
  ApprovalRecord,
  Conversation,
  HardwareSummary,
  RoutingMode,
  ThemeMode,
  WorkspaceId
} from '../types/orchestra';
import {
  DEFAULT_PROJECT_FOLDER,
  OPERATIONAL_ROUTING_MODES,
  applyThemeToDocument,
  coerceOperationalRoutingMode,
  editUserMessageInList,
  filterConversations,
  groupConversationsByFolder,
  isOperationalRoutingMode,
  prepareRegenerateInList,
  sanitizeFolderName,
  type ThemeDomTarget
} from '../utils/sanitize';

export {
  OPERATIONAL_ROUTING_MODES,
  applyThemeToDocument,
  filterConversations,
  groupConversationsByFolder,
  isOperationalRoutingMode,
  sanitizeFolderName
};

const DEFAULT_FOLDERS = [DEFAULT_PROJECT_FOLDER, 'Engineering', 'Research'];
const FOLDERS_STORAGE_KEY = 'orchestra.projectFolders';
const CONV_FOLDERS_STORAGE_KEY = 'orchestra.conversationFolders';
const CONVERSATIONS_STORAGE_KEY = 'orchestra.conversations';

const DEFAULT_CONVERSATIONS: Conversation[] = [
  {
    id: 'default',
    title: 'General Workspace',
    pinned: true,
    updatedAt: new Date().toISOString(),
    messages: []
  }
];

export type MotionMode = 'full' | 'balanced' | 'reduced' | 'off';
export type UiMode = 'simple' | 'professional' | 'engineering';

function loadInitialUiMode(): UiMode {
  if (typeof localStorage !== 'undefined') {
    const saved = localStorage.getItem('orchestra.uiMode');
    if (saved === 'simple' || saved === 'professional' || saved === 'engineering') {
      return saved;
    }
  }
  return 'simple';
}

function loadFirstRunDone(): boolean {
  if (typeof localStorage !== 'undefined') {
    return localStorage.getItem('orchestra.firstRunDone') === '1';
  }
  return true;
}

function loadInitialMotion(): MotionMode {
  if (typeof localStorage !== 'undefined') {
    const saved = localStorage.getItem('orchestra.motion');
    if (saved === 'full' || saved === 'balanced' || saved === 'reduced' || saved === 'off') {
      return saved;
    }
  }
  return 'full';
}

function loadInitialTheme(): ThemeMode {
  if (typeof localStorage !== 'undefined') {
    const saved = localStorage.getItem('orchestra.theme');
    if (saved === 'light' || saved === 'dark') return saved;
  }
  return 'dark';
}

function loadConversations(): Conversation[] {
  if (typeof localStorage !== 'undefined') {
    try {
      const raw = localStorage.getItem(CONVERSATIONS_STORAGE_KEY);
      if (raw) {
        const parsed = JSON.parse(raw) as Conversation[];
        if (Array.isArray(parsed) && parsed.length > 0) return parsed;
      }
    } catch {
      // ignore corrupted local preview storage
    }
  }
  return structuredClone(DEFAULT_CONVERSATIONS);
}

function loadConversationFolders(convs: readonly Conversation[]): Record<string, string> {
  const map: Record<string, string> = {};
  if (typeof localStorage !== 'undefined') {
    try {
      const raw = localStorage.getItem(CONV_FOLDERS_STORAGE_KEY);
      if (raw) {
        const parsed = JSON.parse(raw) as Record<string, unknown>;
        if (parsed && typeof parsed === 'object') {
          for (const [k, v] of Object.entries(parsed)) {
            if (typeof v === 'string' && v.trim()) {
              map[k] = sanitizeFolderName(v);
            }
          }
        }
      }
    } catch {
      // ignore corrupted folder metadata
    }
  }
  for (const c of convs) {
    if (!map[c.id]) {
      const maybeLegacy = (c as Conversation & { projectFolder?: unknown }).projectFolder;
      map[c.id] = typeof maybeLegacy === 'string' && maybeLegacy.trim()
        ? sanitizeFolderName(maybeLegacy)
        : DEFAULT_PROJECT_FOLDER;
    }
  }
  return map;
}

function loadProjectFolders(folderMap: Readonly<Record<string, string>>): string[] {
  const set = new Set<string>(DEFAULT_FOLDERS);
  if (typeof localStorage !== 'undefined') {
    try {
      const raw = localStorage.getItem(FOLDERS_STORAGE_KEY);
      if (raw) {
        const parsed = JSON.parse(raw) as unknown;
        if (Array.isArray(parsed)) {
          for (const item of parsed) {
            if (typeof item === 'string' && item.trim()) {
              set.add(sanitizeFolderName(item));
            }
          }
        }
      }
    } catch {
      // ignore
    }
  }
  for (const folder of Object.values(folderMap)) {
    if (folder.trim()) set.add(sanitizeFolderName(folder));
  }
  return Array.from(set);
}

export function createAppStore() {
  const initialTheme = loadInitialTheme();
  applyThemeToDocument(initialTheme);

  let workspace = $state<WorkspaceId>('chat');
  let uiMode = $state<UiMode>(loadInitialUiMode());
  let firstRunDone = $state<boolean>(loadFirstRunDone());
  let theme = $state<ThemeMode>(initialTheme);
  let motionMode = $state<MotionMode>(loadInitialMotion());
  let paletteOpen = $state(false);
  let inspectorOpen = $state(false);
  let bottomPanelOpen = $state(false);
  let sidebarOpen = $state(true);

  const initialConversations = loadConversations();
  const initialFolderMap = loadConversationFolders(initialConversations);
  const initialFolders = loadProjectFolders(initialFolderMap);

  let conversations = $state<Conversation[]>(initialConversations);
  let conversationFolders = $state<Record<string, string>>(initialFolderMap);
  let projectFolders = $state<string[]>(initialFolders);
  let activeConversationId = $state(initialConversations[0]?.id ?? 'default');
  let routingMode = $state<RoutingMode>('automatic');
  let selectedModel = $state('qwen2.5:0.5b');
  let profile = $state<'eco' | 'balanced' | 'performance' | 'deep'>('balanced');

  let hardware = $state<HardwareSummary>({
    totalRamMib: 15707,
    availableRamMib: 7372,
    swapUsedMib: 4800,
    gpuName: null,
    vramFreeMib: null,
    tempC: null,
    measured: false
  });

  let approvals = $state<ApprovalRecord[]>([]);
  let statusText = $state('Ready');
  let busy = $state(false);

  function persistConversations() {
    if (typeof localStorage !== 'undefined') {
      try {
        localStorage.setItem(CONVERSATIONS_STORAGE_KEY, JSON.stringify(conversations));
      } catch {
        // ignore quota errors
      }
    }
  }

  function persistFolders() {
    if (typeof localStorage !== 'undefined') {
      try {
        localStorage.setItem(CONV_FOLDERS_STORAGE_KEY, JSON.stringify(conversationFolders));
        localStorage.setItem(FOLDERS_STORAGE_KEY, JSON.stringify(projectFolders));
      } catch {
        // ignore quota errors
      }
    }
  }

  return {
    get workspace() {
      return workspace;
    },
    set workspace(v: WorkspaceId) {
      workspace = v;
    },
    get uiMode() {
      return uiMode;
    },
    setUiMode(mode: UiMode) {
      uiMode = mode;
      if (typeof localStorage !== 'undefined') {
        try {
          localStorage.setItem('orchestra.uiMode', mode);
        } catch {
          // ignore
        }
      }
    },
    get firstRunDone() {
      return firstRunDone;
    },
    completeFirstRun() {
      firstRunDone = true;
      if (typeof localStorage !== 'undefined') {
        try {
          localStorage.setItem('orchestra.firstRunDone', '1');
        } catch {
          // ignore
        }
      }
    },
    get theme() {
      return theme;
    },
    setTheme(next: ThemeMode, root?: ThemeDomTarget | null) {
      theme = next;
      applyThemeToDocument(theme, root);
      if (typeof localStorage !== 'undefined') {
        try {
          localStorage.setItem('orchestra.theme', theme);
        } catch {
          // ignore
        }
      }
    },
    toggleTheme(root?: ThemeDomTarget | null) {
      const next: ThemeMode = theme === 'dark' ? 'light' : 'dark';
      theme = next;
      applyThemeToDocument(theme, root);
      if (typeof localStorage !== 'undefined') {
        try {
          localStorage.setItem('orchestra.theme', theme);
        } catch {
          // ignore
        }
      }
    },
    get motionMode() {
      return motionMode;
    },
    set motionMode(v: MotionMode) {
      motionMode = v;
      if (typeof document !== 'undefined') {
        document.documentElement.dataset.motion = v;
      }
      if (typeof localStorage !== 'undefined') {
        localStorage.setItem('orchestra.motion', v);
      }
    },
    get paletteOpen() {
      return paletteOpen;
    },
    set paletteOpen(v: boolean) {
      paletteOpen = v;
    },
    get inspectorOpen() {
      return inspectorOpen;
    },
    set inspectorOpen(v: boolean) {
      inspectorOpen = v;
    },
    get bottomPanelOpen() {
      return bottomPanelOpen;
    },
    set bottomPanelOpen(v: boolean) {
      bottomPanelOpen = v;
    },
    get sidebarOpen() {
      return sidebarOpen;
    },
    set sidebarOpen(v: boolean) {
      sidebarOpen = v;
    },
    get conversations() {
      return conversations;
    },
    get conversationFolders() {
      return conversationFolders;
    },
    get projectFolders() {
      return projectFolders;
    },
    getConversationFolder(id: string): string {
      return conversationFolders[id] ?? DEFAULT_PROJECT_FOLDER;
    },
    setConversationFolder(id: string, folder: string) {
      const clean = sanitizeFolderName(folder);
      if (!projectFolders.includes(clean)) {
        projectFolders = [...projectFolders, clean];
      }
      conversationFolders = { ...conversationFolders, [id]: clean };
      persistFolders();
    },
    createProjectFolder(name: string): string {
      const clean = sanitizeFolderName(name);
      if (!projectFolders.includes(clean)) {
        projectFolders = [...projectFolders, clean];
        persistFolders();
      }
      return clean;
    },
    get activeConversationId() {
      return activeConversationId;
    },
    set activeConversationId(id: string) {
      activeConversationId = id;
    },
    get activeConversation(): Conversation {
      return (
        conversations.find((c) => c.id === activeConversationId) ?? conversations[0]
      );
    },
    createConversation(title?: string, projectFolder?: string) {
      const id = `chat-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 5)}`;
      const folder = sanitizeFolderName(projectFolder ?? DEFAULT_PROJECT_FOLDER);
      if (!projectFolders.includes(folder)) {
        projectFolders = [...projectFolders, folder];
      }
      conversations = [
        {
          id,
          title: title?.trim() || `Conversation ${conversations.length + 1}`,
          updatedAt: new Date().toISOString(),
          messages: []
        },
        ...conversations
      ];
      conversationFolders = { ...conversationFolders, [id]: folder };
      activeConversationId = id;
      persistConversations();
      persistFolders();
    },
    renameConversation(id: string, title: string) {
      const c = conversations.find((x) => x.id === id);
      if (c && title.trim()) {
        c.title = title.trim();
        c.updatedAt = new Date().toISOString();
        persistConversations();
      }
    },
    togglePinConversation(id: string) {
      const c = conversations.find((x) => x.id === id);
      if (c) {
        c.pinned = !c.pinned;
        c.updatedAt = new Date().toISOString();
        persistConversations();
      }
    },
    deleteConversation(id: string) {
      if (conversations.length <= 1) {
        conversations[0].messages = [];
        persistConversations();
        return;
      }
      conversations = conversations.filter((c) => c.id !== id);
      const nextFolders = { ...conversationFolders };
      delete nextFolders[id];
      conversationFolders = nextFolders;
      if (activeConversationId === id) {
        activeConversationId = conversations[0].id;
      }
      persistConversations();
      persistFolders();
    },
    pushMessage(convId: string, msg: Conversation['messages'][number]) {
      const c = conversations.find((x) => x.id === convId);
      if (!c) return;
      c.messages = [...c.messages, msg];
      c.updatedAt = new Date().toISOString();
      if (msg.role === 'user' && c.messages.length === 1 && c.title.startsWith('Conversation')) {
        c.title = msg.content.slice(0, 36);
      }
      persistConversations();
    },
    editUserMessageForResend(convId: string, msgId: string, newContent: string): boolean {
      const c = conversations.find((x) => x.id === convId);
      if (!c) return false;
      const updated = editUserMessageInList(c.messages, msgId, newContent);
      if (!updated) return false;
      c.messages = updated;
      c.updatedAt = new Date().toISOString();
      persistConversations();
      return true;
    },
    prepareRegenerateAssistant(convId: string, assistantMsgId: string): string | null {
      const c = conversations.find((x) => x.id === convId);
      if (!c) return null;
      const res = prepareRegenerateInList(c.messages, assistantMsgId);
      if (!res) return null;
      c.messages = res.truncatedMessages;
      c.updatedAt = new Date().toISOString();
      persistConversations();
      return res.prompt;
    },
    reorderConversation(fromId: string, toId: string) {
      if (fromId === toId) return;
      const fromIdx = conversations.findIndex((c) => c.id === fromId);
      const toIdx = conversations.findIndex((c) => c.id === toId);
      if (fromIdx === -1 || toIdx === -1) return;
      const next = [...conversations];
      const [moved] = next.splice(fromIdx, 1);
      next.splice(toIdx, 0, moved);
      conversations = next;
      persistConversations();
    },
    get routingMode() {
      return routingMode;
    },
    set routingMode(v: RoutingMode) {
      routingMode = coerceOperationalRoutingMode(v);
    },
    get selectedModel() {
      return selectedModel;
    },
    set selectedModel(v: string) {
      selectedModel = v;
    },
    get profile() {
      return profile;
    },
    set profile(v: 'eco' | 'balanced' | 'performance' | 'deep') {
      profile = v;
    },
    get hardware() {
      return hardware;
    },
    set hardware(v: HardwareSummary) {
      hardware = v;
    },
    get approvals() {
      return approvals;
    },
    get statusText() {
      return statusText;
    },
    set statusText(v: string) {
      statusText = v;
    },
    get busy() {
      return busy;
    },
    set busy(v: boolean) {
      busy = v;
    }
  };
}

export const appStore = createAppStore();
