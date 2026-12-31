// SPDX-License-Identifier: Apache-2.0
// AI Orchestra Omega Infinity — V17 Premium Theme, Background & Adaptive Quality Engine
// Incorporates standard MIT-licensed community palettes (Catppuccin, Nord, Dracula, Gruvbox, Solarized)
// alongside Orchestra Omega's original visual identity.

export type ThemePresetId =
  | 'orchestra-omega'
  | 'obsidian-glass'
  | 'aurora'
  | 'midnight-amoled'
  | 'minimal-light'
  | 'arctic'
  | 'cyberpunk'
  | 'catppuccin-mocha'
  | 'catppuccin-latte'
  | 'nord'
  | 'dracula'
  | 'solarized-dark'
  | 'gruvbox-dark'
  | 'forest'
  | 'system';

export type BackgroundMode =
  | 'solid'
  | 'aurora'
  | 'liquid'
  | 'mesh'
  | 'nebula'
  | 'neural'
  | 'orbs'
  | 'starfield'
  | 'particles'
  | 'waves'
  | 'silk'
  | 'geometric'
  | 'noise'
  | 'wallpaper'
  | 'custom-gradient'
  | 'custom-image';

export interface GradientStop {
  color: string;
  pos: number; // 0..100
}

export type GraphicsQuality = 'eco' | 'balanced' | 'ultra';
export type DensityMode = 'compact' | 'comfortable' | 'spacious';
export type FontFamilyChoice = 'system' | 'sans' | 'mono';
export type SidebarPosition = 'left' | 'right';

export interface ThemeTokens {
  id: Exclude<ThemePresetId, 'system'>;
  name: string;
  base: 'dark' | 'light';
  attribution?: string;
  bg: string;
  sidebar: string;
  surface: string;
  elevated: string;
  hover: string;
  border: string;
  text: string;
  textSecondary: string;
  textMuted: string;
  accent: string;
  onAccent: string;
  accentSoft: string;
  success: string;
  warning: string;
  error: string;
  codeBg: string;
  gradientA: string;
  gradientB: string;
}

export const THEME_PRESETS: Record<Exclude<ThemePresetId, 'system'>, ThemeTokens> = {
  'orchestra-omega': {
    id: 'orchestra-omega',
    name: 'Orchestra Omega',
    base: 'dark',
    bg: '#0b0c0f',
    sidebar: '#101116',
    surface: '#15171d',
    elevated: '#1c1f27',
    hover: '#252832',
    border: '#2e323e',
    text: '#f3f4f7',
    textSecondary: '#b6bcc9',
    textMuted: '#9399a8',
    accent: '#a78bfa',
    onAccent: '#0b0c0f',
    accentSoft: 'rgba(167, 139, 250, 0.16)',
    success: '#34d399',
    warning: '#fbbf24',
    error: '#f87171',
    codeBg: '#0d0f14',
    gradientA: '#7c3aed',
    gradientB: '#06b6d4'
  },
  'obsidian-glass': {
    id: 'obsidian-glass',
    name: 'Obsidian Glass',
    base: 'dark',
    attribution: 'Inspired by Obsidian Minimal (MIT)',
    bg: '#0e0f12',
    sidebar: '#13151a',
    surface: '#181a20',
    elevated: '#20232b',
    hover: '#282c36',
    border: '#323642',
    text: '#eceef2',
    textSecondary: '#aeb5c2',
    textMuted: '#868e9e',
    accent: '#8b5cf6',
    onAccent: '#ffffff',
    accentSoft: 'rgba(139, 92, 246, 0.16)',
    success: '#2dd4bf',
    warning: '#f59e0b',
    error: '#ef4444',
    codeBg: '#101217',
    gradientA: '#6366f1',
    gradientB: '#a855f7'
  },
  aurora: {
    id: 'aurora',
    name: 'Aurora',
    base: 'dark',
    bg: '#070b14',
    sidebar: '#0b1220',
    surface: '#101a2e',
    elevated: '#16233d',
    hover: '#1e2f4f',
    border: '#273b61',
    text: '#eff6ff',
    textSecondary: '#b4c6e7',
    textMuted: '#7f97be',
    accent: '#38bdf8',
    onAccent: '#041222',
    accentSoft: 'rgba(56, 189, 248, 0.16)',
    success: '#34d399',
    warning: '#facc15',
    error: '#fb7185',
    codeBg: '#09101f',
    gradientA: '#10b981',
    gradientB: '#3b82f6'
  },
  'midnight-amoled': {
    id: 'midnight-amoled',
    name: 'Midnight AMOLED',
    base: 'dark',
    bg: '#000000',
    sidebar: '#050507',
    surface: '#0a0b0e',
    elevated: '#12141a',
    hover: '#1a1d26',
    border: '#232733',
    text: '#ffffff',
    textSecondary: '#b8beca',
    textMuted: '#8890a0',
    accent: '#c084fc',
    onAccent: '#000000',
    accentSoft: 'rgba(192, 132, 252, 0.18)',
    success: '#4ade80',
    warning: '#fbbf24',
    error: '#f87171',
    codeBg: '#050608',
    gradientA: '#9333ea',
    gradientB: '#2563eb'
  },
  'minimal-light': {
    id: 'minimal-light',
    name: 'Minimal Light',
    base: 'light',
    bg: '#f6f7fb',
    sidebar: '#eceff5',
    surface: '#ffffff',
    elevated: '#ffffff',
    hover: '#e3e7f0',
    border: '#cfd6e3',
    text: '#141720',
    textSecondary: '#3f4654',
    textMuted: '#555d6e',
    accent: '#5e3fd4',
    onAccent: '#ffffff',
    accentSoft: 'rgba(94, 63, 212, 0.12)',
    success: '#047857',
    warning: '#b45309',
    error: '#b91c1c',
    codeBg: '#f1f4f9',
    gradientA: '#818cf8',
    gradientB: '#38bdf8'
  },
  arctic: {
    id: 'arctic',
    name: 'Arctic',
    base: 'light',
    bg: '#f0f5fa',
    sidebar: '#e5eef6',
    surface: '#fafcff',
    elevated: '#ffffff',
    hover: '#dbe7f3',
    border: '#c3d4e6',
    text: '#0f1f33',
    textSecondary: '#35506e',
    textMuted: '#577391',
    accent: '#0284c7',
    onAccent: '#ffffff',
    accentSoft: 'rgba(2, 132, 199, 0.12)',
    success: '#0d9488',
    warning: '#d97706',
    error: '#dc2626',
    codeBg: '#e9f1f8',
    gradientA: '#0ea5e9',
    gradientB: '#6366f1'
  },
  cyberpunk: {
    id: 'cyberpunk',
    name: 'Cyberpunk',
    base: 'dark',
    bg: '#090612',
    sidebar: '#100a1f',
    surface: '#160f29',
    elevated: '#20163b',
    hover: '#2b1e4d',
    border: '#3e296b',
    text: '#f9f5ff',
    textSecondary: '#d1c2f0',
    textMuted: '#9e88cc',
    accent: '#f43f5e',
    onAccent: '#ffffff',
    accentSoft: 'rgba(244, 63, 94, 0.18)',
    success: '#22d3ee',
    warning: '#facc15',
    error: '#fb7185',
    codeBg: '#0c0818',
    gradientA: '#ec4899',
    gradientB: '#06b6d4'
  },
  'catppuccin-mocha': {
    id: 'catppuccin-mocha',
    name: 'Catppuccin Mocha',
    base: 'dark',
    attribution: 'Catppuccin Mocha (MIT)',
    bg: '#1e1e2e',
    sidebar: '#181825',
    surface: '#242437',
    elevated: '#313244',
    hover: '#3b3d54',
    border: '#45475a',
    text: '#cdd6f4',
    textSecondary: '#bac2de',
    textMuted: '#9399b2',
    accent: '#cba6f7',
    onAccent: '#11111b',
    accentSoft: 'rgba(203, 166, 247, 0.16)',
    success: '#a6e3a1',
    warning: '#f9e2af',
    error: '#f38ba8',
    codeBg: '#181825',
    gradientA: '#cba6f7',
    gradientB: '#89b4fa'
  },
  'catppuccin-latte': {
    id: 'catppuccin-latte',
    name: 'Catppuccin Latte',
    base: 'light',
    attribution: 'Catppuccin Latte (MIT)',
    bg: '#eff1f5',
    sidebar: '#e6e9ef',
    surface: '#ffffff',
    elevated: '#f8f9fc',
    hover: '#dce0e8',
    border: '#ccd0da',
    text: '#4c4f69',
    textSecondary: '#5c5f77',
    textMuted: '#6c6f85',
    accent: '#8839ef',
    onAccent: '#ffffff',
    accentSoft: 'rgba(136, 57, 239, 0.12)',
    success: '#40a02b',
    warning: '#df8e1d',
    error: '#d20f39',
    codeBg: '#e6e9ef',
    gradientA: '#8839ef',
    gradientB: '#1e66f5'
  },
  nord: {
    id: 'nord',
    name: 'Nord',
    base: 'dark',
    attribution: 'Nord Theme (MIT)',
    bg: '#2e3440',
    sidebar: '#272c36',
    surface: '#3b4252',
    elevated: '#434c5e',
    hover: '#4c566a',
    border: '#556075',
    text: '#eceff4',
    textSecondary: '#d8dee9',
    textMuted: '#a6b1c4',
    accent: '#88c0d0',
    onAccent: '#1f242e',
    accentSoft: 'rgba(136, 192, 208, 0.18)',
    success: '#a3be8c',
    warning: '#ebcb8b',
    error: '#bf616a',
    codeBg: '#272c36',
    gradientA: '#88c0d0',
    gradientB: '#5e81ac'
  },
  dracula: {
    id: 'dracula',
    name: 'Dracula',
    base: 'dark',
    attribution: 'Dracula Theme (MIT)',
    bg: '#282a36',
    sidebar: '#21222c',
    surface: '#2f3241',
    elevated: '#383c4e',
    hover: '#44475a',
    border: '#52566e',
    text: '#f8f8f2',
    textSecondary: '#d6d7e3',
    textMuted: '#9ea4c4',
    accent: '#bd93f9',
    onAccent: '#191a21',
    accentSoft: 'rgba(189, 147, 249, 0.18)',
    success: '#50fa7b',
    warning: '#f1fa8c',
    error: '#ff5555',
    codeBg: '#21222c',
    gradientA: '#bd93f9',
    gradientB: '#ff79c6'
  },
  'solarized-dark': {
    id: 'solarized-dark',
    name: 'Solarized Dark',
    base: 'dark',
    attribution: 'Solarized (MIT)',
    bg: '#002b36',
    sidebar: '#00222b',
    surface: '#073642',
    elevated: '#0d4452',
    hover: '#135263',
    border: '#206375',
    text: '#eee8d5',
    textSecondary: '#c7c2b0',
    textMuted: '#93a1a1',
    accent: '#2aa198',
    onAccent: '#00222b',
    accentSoft: 'rgba(42, 161, 152, 0.2)',
    success: '#859900',
    warning: '#b58900',
    error: '#dc322f',
    codeBg: '#00222b',
    gradientA: '#2aa198',
    gradientB: '#268bd2'
  },
  'gruvbox-dark': {
    id: 'gruvbox-dark',
    name: 'Gruvbox',
    base: 'dark',
    attribution: 'Gruvbox (MIT)',
    bg: '#1d2021',
    sidebar: '#242220',
    surface: '#282828',
    elevated: '#32302f',
    hover: '#3c3836',
    border: '#504945',
    text: '#ebdbb2',
    textSecondary: '#d5c4a1',
    textMuted: '#a89984',
    accent: '#fe8019',
    onAccent: '#1d2021',
    accentSoft: 'rgba(254, 128, 25, 0.18)',
    success: '#b8bb26',
    warning: '#fabd2f',
    error: '#fb4934',
    codeBg: '#1d2021',
    gradientA: '#fe8019',
    gradientB: '#fabd2f'
  },
  forest: {
    id: 'forest',
    name: 'Forest',
    base: 'dark',
    bg: '#0b1410',
    sidebar: '#0f1c16',
    surface: '#14241d',
    elevated: '#1b3027',
    hover: '#233d32',
    border: '#2e4f41',
    text: '#edf7f2',
    textSecondary: '#b7d4c6',
    textMuted: '#86ab99',
    accent: '#34d399',
    onAccent: '#061912',
    accentSoft: 'rgba(52, 211, 153, 0.16)',
    success: '#4ade80',
    warning: '#facc15',
    error: '#f87171',
    codeBg: '#0c1712',
    gradientA: '#10b981',
    gradientB: '#0d9488'
  }
};

export const THEME_LIST: Array<{ id: ThemePresetId; name: string; base: 'dark' | 'light' | 'system'; accent: string; bg: string }> = [
  ...Object.values(THEME_PRESETS).map((t) => ({
    id: t.id as ThemePresetId,
    name: t.name,
    base: t.base,
    accent: t.accent,
    bg: t.bg
  })),
  { id: 'system', name: 'System Adaptive', base: 'system', accent: '#a78bfa', bg: '#15171d' }
];

export interface AppearanceConfig {
  preset: ThemePresetId;
  customAccent: string;
  backgroundMode: BackgroundMode;
  backgroundImageUrl: string;
  bgBrightness: number; // 0.4 - 1.4
  bgSaturation: number; // 0.5 - 1.6
  bgBlur: number; // 0 - 24 px
  bgOpacity: number; // 0.1 - 1.0
  bgSpeed: number; // 0.25 - 2.0
  cursorParallax: boolean;
  gradientAngle: number;
  gradientStops: GradientStop[];
  glassEnabled: boolean;
  panelOpacity: number; // 0.72 - 1.0
  blurIntensity: number; // 0 - 20 px
  borderRadius: number; // 6 - 18 px
  density: DensityMode;
  chatMaxWidth: number; // 680 - 1100 px
  fontSize: number; // 13 - 17 px
  fontFamily: FontFamilyChoice;
  sidebarPosition: SidebarPosition;
  quality: GraphicsQuality;
  manualQualityOverride: boolean;
}

export const DEFAULT_APPEARANCE: AppearanceConfig = {
  preset: 'orchestra-omega',
  customAccent: '',
  backgroundMode: 'aurora',
  backgroundImageUrl: '',
  bgBrightness: 1.0,
  bgSaturation: 1.08,
  bgBlur: 0,
  bgOpacity: 0.65,
  bgSpeed: 1.0,
  cursorParallax: true,
  gradientAngle: 135,
  gradientStops: [
    { color: '#1e1b4b', pos: 0 },
    { color: '#6d28d9', pos: 50 },
    { color: '#0891b2', pos: 100 }
  ],
  glassEnabled: true,
  panelOpacity: 0.88,
  blurIntensity: 10,
  borderRadius: 12,
  density: 'comfortable',
  chatMaxWidth: 860,
  fontSize: 14,
  fontFamily: 'system',
  sidebarPosition: 'left',
  quality: 'balanced',
  manualQualityOverride: false
};

const STORAGE_KEY = 'orchestra.v17.appearance';

function hexToRgba(hex: string, alpha: number): string {
  const clean = hex.replace('#', '').trim();
  if (clean.length !== 6) return `rgba(167, 139, 250, ${alpha})`;
  const r = parseInt(clean.slice(0, 2), 16);
  const g = parseInt(clean.slice(2, 4), 16);
  const b = parseInt(clean.slice(4, 6), 16);
  if (Number.isNaN(r) || Number.isNaN(g) || Number.isNaN(b)) {
    return `rgba(167, 139, 250, ${alpha})`;
  }
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

export function resolveThemeTokens(preset: ThemePresetId): ThemeTokens {
  if (preset === 'system') {
    const prefersLight =
      typeof window !== 'undefined' &&
      typeof window.matchMedia === 'function' &&
      window.matchMedia('(prefers-color-scheme: light)').matches;
    return THEME_PRESETS[prefersLight ? 'minimal-light' : 'orchestra-omega'];
  }
  return THEME_PRESETS[preset] ?? THEME_PRESETS['orchestra-omega'];
}

export function applyAppearanceToDocument(cfg: AppearanceConfig): ThemeTokens {
  const tokens = resolveThemeTokens(cfg.preset);
  if (typeof document === 'undefined') return tokens;
  const root = document.documentElement;
  const effAccent = /^#[0-9a-fA-F]{6}$/.test(cfg.customAccent) ? cfg.customAccent : tokens.accent;
  const effBlur = cfg.quality === 'eco' || !cfg.glassEnabled ? 0 : cfg.quality === 'balanced' ? Math.min(cfg.blurIntensity, 10) : cfg.blurIntensity;
  const effOpacity = cfg.quality === 'eco' || !cfg.glassEnabled ? 1 : cfg.panelOpacity;

  root.dataset.theme = tokens.base;
  root.dataset.themePreset = tokens.id;
  root.dataset.quality = cfg.quality;
  root.dataset.density = cfg.density;
  root.classList.toggle('dark', tokens.base === 'dark');
  root.classList.toggle('light', tokens.base === 'light');

  root.style.setProperty('--bg', tokens.bg);
  root.style.setProperty('--sidebar', hexToRgba(tokens.sidebar, effOpacity));
  root.style.setProperty('--surface', hexToRgba(tokens.surface, effOpacity));
  root.style.setProperty('--elevated', tokens.elevated);
  root.style.setProperty('--hover', tokens.hover);
  root.style.setProperty('--border', tokens.border);
  root.style.setProperty('--text', tokens.text);
  root.style.setProperty('--text-secondary', tokens.textSecondary);
  root.style.setProperty('--text-muted', tokens.textMuted);
  root.style.setProperty('--accent', effAccent);
  root.style.setProperty('--on-accent', tokens.onAccent);
  root.style.setProperty('--accent-soft', hexToRgba(effAccent, tokens.base === 'dark' ? 0.16 : 0.12));
  root.style.setProperty('--success', tokens.success);
  root.style.setProperty('--warning', tokens.warning);
  root.style.setProperty('--error', tokens.error);
  root.style.setProperty('--code-bg', tokens.codeBg);
  root.style.setProperty('--grad-a', tokens.gradientA);
  root.style.setProperty('--grad-b', tokens.gradientB);
  root.style.setProperty('--glass-blur', `${effBlur}px`);
  root.style.setProperty('--radius-card', `${cfg.borderRadius}px`);
  root.style.setProperty('--chat-max-w', `${cfg.chatMaxWidth}px`);
  root.style.setProperty('--base-font-size', `${cfg.fontSize}px`);
  root.style.setProperty('--bg-speed', `${(20 / Math.max(0.25, cfg.bgSpeed)).toFixed(1)}s`);

  const fontStack =
    cfg.fontFamily === 'mono'
      ? 'var(--font-mono)'
      : cfg.fontFamily === 'sans'
        ? '"Inter", "Plus Jakarta Sans", system-ui, -apple-system, sans-serif'
        : 'system-ui, -apple-system, "Segoe UI", Roboto, "Noto Sans", Ubuntu, sans-serif';
  root.style.setProperty('--active-font-sans', fontStack);

  return tokens;
}

function loadSavedAppearance(): AppearanceConfig {
  if (typeof localStorage === 'undefined') return { ...DEFAULT_APPEARANCE };
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return { ...DEFAULT_APPEARANCE };
    const parsed = JSON.parse(raw) as Partial<AppearanceConfig>;
    return { ...DEFAULT_APPEARANCE, ...parsed };
  } catch {
    return { ...DEFAULT_APPEARANCE };
  }
}


export function exportAppearanceJson(cfg: AppearanceConfig): string {
  return JSON.stringify(cfg, null, 2);
}

export function importAppearanceJson(raw: string): AppearanceConfig | null {
  try {
    const parsed = JSON.parse(raw) as Partial<AppearanceConfig>;
    if (!parsed || typeof parsed !== 'object') return null;
    return { ...DEFAULT_APPEARANCE, ...parsed };
  } catch {
    return null;
  }
}
