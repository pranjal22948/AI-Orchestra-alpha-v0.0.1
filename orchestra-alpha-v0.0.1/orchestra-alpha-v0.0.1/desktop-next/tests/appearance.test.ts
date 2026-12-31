import { describe, expect, it } from 'vitest';
import {
  DEFAULT_APPEARANCE,
  THEME_LIST,
  THEME_PRESETS,
  exportAppearanceJson,
  importAppearanceJson,
  resolveThemeTokens
} from '../src/lib/utils/appearance';

describe('V17 Premium Theme, Background & Adaptive Quality Engine', () => {
  it('provides at least 15 complete theme presets including System Adaptive and Midnight AMOLED', () => {
    expect(THEME_LIST.length).toBeGreaterThanOrEqual(15);
    expect(THEME_PRESETS['midnight-amoled'].bg).toBe('#000000');
    expect(THEME_PRESETS['catppuccin-mocha'].base).toBe('dark');
    expect(THEME_PRESETS['catppuccin-latte'].base).toBe('light');
    expect(THEME_PRESETS['nord'].accent).toBe('#88c0d0');
    expect(THEME_PRESETS['dracula'].accent).toBe('#bd93f9');
  });

  it('resolves every preset to complete non-empty color tokens', () => {
    for (const item of THEME_LIST) {
      const tok = resolveThemeTokens(item.id);
      expect(tok.bg).toMatch(/^#[0-9a-fA-F]{6}$/);
      expect(tok.text).toMatch(/^#[0-9a-fA-F]{6}$/);
      expect(tok.accent).toMatch(/^#[0-9a-fA-F]{6}$/);
    }
  });

  it('supports quality profile switching, JSON export/import round-trip, and invalid JSON rejection', () => {
    const custom = {
      ...DEFAULT_APPEARANCE,
      preset: 'catppuccin-mocha' as const,
      quality: 'eco' as const,
      backgroundMode: 'starfield' as const,
      sidebarPosition: 'right' as const,
      borderRadius: 16
    };
    const exported = exportAppearanceJson(custom);
    const imported = importAppearanceJson(exported);
    expect(imported).not.toBeNull();
    expect(imported?.preset).toBe('catppuccin-mocha');
    expect(imported?.quality).toBe('eco');
    expect(imported?.backgroundMode).toBe('starfield');
    expect(imported?.sidebarPosition).toBe('right');
    expect(imported?.borderRadius).toBe(16);
    expect(importAppearanceJson('{invalid-json')).toBeNull();
  });
});
