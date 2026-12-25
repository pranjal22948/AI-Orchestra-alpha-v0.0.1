import type {
  ApprovalRecord,
  Conversation,
  HardwareSummary,
  RoutingMode,
  ThemeMode,
  WorkspaceId
} from '../types/orchestra';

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
      const raw = localStorage.getItem('orchestra.conversations');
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

export function createAppStore() {
  let workspace = $state<WorkspaceId>('home');
  let theme = $state<ThemeMode>(loadInitialTheme());
  let motionMode = $state<MotionMode>(loadInitialMotion());
  let paletteOpen = $state(false);
  let inspectorOpen = $state(false);
  let bottomPanelOpen = $state(false);
  let sidebarOpen = $state(true);

  const initialConversations = loadConversations();
  let conversations = $state<Conversation[]>(initialConversations);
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
        localStorage.setItem('orchestra.conversations', JSON.stringify(conversations));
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
    get theme() {
      return theme;
    },
    toggleTheme() {
      const apply = () => {
        theme = theme === 'dark' ? 'light' : 'dark';
        if (typeof document !== 'undefined') {
          document.documentElement.classList.toggle('dark', theme === 'dark');
          document.documentElement.classList.toggle('light', theme === 'light');
        }
        if (typeof localStorage !== 'undefined') {
          localStorage.setItem('orchestra.theme', theme);
        }
      };
      const doc = typeof document !== 'undefined' ? (document as Document & { startViewTransition?: (cb: () => void) => unknown }) : null;
      if (doc?.startViewTransition && motionMode !== 'reduced' && motionMode !== 'off') {
        doc.startViewTransition(apply);
      } else {
        apply();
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
    createConversation(title?: string) {
      const id = `chat-${Date.now().toString(36)}`;
      conversations = [
        {
          id,
          title: title?.trim() || `Conversation ${conversations.length + 1}`,
          updatedAt: new Date().toISOString(),
          messages: []
        },
        ...conversations
      ];
      activeConversationId = id;
      persistConversations();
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
      if (activeConversationId === id) {
        activeConversationId = conversations[0].id;
      }
      persistConversations();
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
    get routingMode() {
      return routingMode;
    },
    set routingMode(v: RoutingMode) {
      routingMode = v;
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
