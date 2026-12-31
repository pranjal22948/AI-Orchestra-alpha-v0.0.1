// SPDX-License-Identifier: Apache-2.0
import {
  DEFAULT_APPEARANCE,
  THEME_LIST,
  THEME_PRESETS,
  applyAppearanceToDocument,
  exportAppearanceJson,
  importAppearanceJson,
  resolveThemeTokens,
  type AppearanceConfig,
  type BackgroundMode,
  type DensityMode,
  type FontFamilyChoice,
  type GraphicsQuality,
  type SidebarPosition,
  type ThemePresetId,
  type ThemeTokens
} from '../utils/appearance';

export {
  DEFAULT_APPEARANCE,
  THEME_LIST,
  THEME_PRESETS,
  applyAppearanceToDocument,
  resolveThemeTokens,
  type AppearanceConfig,
  type BackgroundMode,
  type DensityMode,
  type FontFamilyChoice,
  type GraphicsQuality,
  type SidebarPosition,
  type ThemePresetId,
  type ThemeTokens
};

const STORAGE_KEY = 'orchestra.v17.appearance';

function loadSaved(): AppearanceConfig {
  if (typeof localStorage === 'undefined') return { ...DEFAULT_APPEARANCE };
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    return raw ? importAppearanceJson(raw) ?? { ...DEFAULT_APPEARANCE } : { ...DEFAULT_APPEARANCE };
  } catch {
    return { ...DEFAULT_APPEARANCE };
  }
}

class AppearanceStore {
  config = $state<AppearanceConfig>(loadSaved());
  private undoStack = $state<AppearanceConfig[]>([]);
  private redoStack = $state<AppearanceConfig[]>([]);

  get canUndo(): boolean {
    return this.undoStack.length > 0;
  }

  get canRedo(): boolean {
    return this.redoStack.length > 0;
  }

  private persist(): void {
    applyAppearanceToDocument(this.config);
    if (typeof localStorage !== 'undefined') {
      try {
        localStorage.setItem(STORAGE_KEY, exportAppearanceJson(this.config));
      } catch {
        // ignore quota
      }
    }
  }

  init(): void { applyAppearanceToDocument(this.config); }
  update(patch: Partial<AppearanceConfig>): void {
    this.undoStack = [...this.undoStack.slice(-19), { ...this.config }];
    this.redoStack = [];
    this.config = { ...this.config, ...patch };
    this.persist();
  }
  undo(): void {
    if (this.undoStack.length === 0) return;
    const prev = this.undoStack[this.undoStack.length - 1];
    this.redoStack = [...this.redoStack.slice(-19), { ...this.config }];
    this.undoStack = this.undoStack.slice(0, -1);
    this.config = prev;
    this.persist();
  }
  redo(): void {
    if (this.redoStack.length === 0) return;
    const next = this.redoStack[this.redoStack.length - 1];
    this.undoStack = [...this.undoStack.slice(-19), { ...this.config }];
    this.redoStack = this.redoStack.slice(0, -1);
    this.config = next;
    this.persist();
  }
  setPreset(preset: ThemePresetId): void { this.update({ preset, customAccent: '' }); }
  setQuality(quality: GraphicsQuality): void { this.update({ quality, manualQualityOverride: true }); }
  setQualityAuto(quality: GraphicsQuality): void {
    this.config = { ...this.config, quality };
    this.persist();
  }
  reset(): void {
    this.undoStack = [...this.undoStack.slice(-19), { ...this.config }];
    this.redoStack = [];
    this.config = { ...DEFAULT_APPEARANCE };
    this.persist();
  }
  exportJson(): string { return exportAppearanceJson(this.config); }
  importJson(raw: string): boolean {
    const parsed = importAppearanceJson(raw);
    if (!parsed) return false;
    this.undoStack = [...this.undoStack.slice(-19), { ...this.config }];
    this.redoStack = [];
    this.config = parsed;
    this.persist();
    return true;
  }
}

export const appearanceStore = new AppearanceStore();
