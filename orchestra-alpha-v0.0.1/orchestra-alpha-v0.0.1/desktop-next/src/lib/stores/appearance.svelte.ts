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
  update(patch: Partial<AppearanceConfig>): void { this.config = { ...this.config, ...patch }; this.persist(); }
  setPreset(preset: ThemePresetId): void { this.update({ preset, customAccent: '' }); }
  setQuality(quality: GraphicsQuality): void { this.update({ quality }); }
  reset(): void { this.config = { ...DEFAULT_APPEARANCE }; this.persist(); }
  exportJson(): string { return exportAppearanceJson(this.config); }
  importJson(raw: string): boolean {
    const parsed = importAppearanceJson(raw);
    if (!parsed) return false;
    this.config = parsed;
    this.persist();
    return true;
  }
}

export const appearanceStore = new AppearanceStore();
