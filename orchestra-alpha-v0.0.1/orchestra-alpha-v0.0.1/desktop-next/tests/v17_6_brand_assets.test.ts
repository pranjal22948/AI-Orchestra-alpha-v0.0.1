import { describe, expect, it } from 'vitest';
import {
  OFFICIAL_WALLPAPERS,
  validateAssetPackPath,
  validateAssetPackSvg
} from '../src/lib/utils/wallpaper-catalog';

describe('V17.6 Premium Brand Catalog & Asset Pack Security Validation', () => {
  it('exposes all 40 official wallpapers (20 desktop + 20 mobile) with 6 bundled HD wallpapers', () => {
    expect(OFFICIAL_WALLPAPERS).toHaveLength(40);
    expect(OFFICIAL_WALLPAPERS.filter((w) => w.category === 'desktop')).toHaveLength(20);
    expect(OFFICIAL_WALLPAPERS.filter((w) => w.category === 'mobile')).toHaveLength(20);
    expect(OFFICIAL_WALLPAPERS.filter((w) => w.bundledFullRes)).toHaveLength(6);
    const ids = new Set(OFFICIAL_WALLPAPERS.map((w) => w.id));
    expect(ids.size).toBe(40);
  });

  it('rejects path traversal, absolute paths, executables, and oversized assets', () => {
    expect(validateAssetPackPath('02-OPTIMIZED-WEBP/desktop-wallpapers/wp-046.webp', 120_000).ok).toBe(true);
    expect(validateAssetPackPath('../etc/passwd.png', 100).ok).toBe(false);
    expect(validateAssetPackPath('/etc/shadow.png', 100).ok).toBe(false);
    expect(validateAssetPackPath('payload.js', 100).ok).toBe(false);
    expect(validateAssetPackPath('run.sh', 100).ok).toBe(false);
    expect(validateAssetPackPath('huge.webp', 25 * 1024 * 1024).ok).toBe(false);
    expect(validateAssetPackPath('encoded/%2e%2e/secret.png', 100).ok).toBe(false);
  });

  it('blocks script tags, event handlers, foreignObject, and javascript: URIs in SVGs', () => {
    expect(validateAssetPackSvg('<svg viewBox="0 0 10 10"><circle cx="5" cy="5" r="4"/></svg>').ok).toBe(true);
    expect(validateAssetPackSvg('<svg><script>alert(1)</script></svg>').ok).toBe(false);
    expect(validateAssetPackSvg('<svg onload="alert(1)"></svg>').ok).toBe(false);
    expect(validateAssetPackSvg('<svg><a href="javascript:alert(1)">x</a></svg>').ok).toBe(false);
    expect(validateAssetPackSvg('<svg><foreignObject><div>x</div></foreignObject></svg>').ok).toBe(false);
  });
});
