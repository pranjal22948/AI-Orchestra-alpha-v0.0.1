// SPDX-License-Identifier: Apache-2.0
// AI Orchestra Omega Infinity — V17.6 Premium 40-Wallpaper Catalog & Secure Offline Asset Pack Validator

export interface OfficialWallpaper {
  id: string;
  zipEntryNumber: number;
  name: string;
  category: 'desktop' | 'mobile';
  recommendedTheme: string;
  thumbUrl: string;
  fullUrl: string;
  bundledFullRes: boolean;
}

const DESKTOP_META: Array<[number, string, string]> = [
  [46, 'Signature Aurora Wave', 'orchestra-omega'],
  [47, 'Golden Infinity Ribbon', 'obsidian-glass'],
  [48, 'Obsidian Glass Planes', 'obsidian-glass'],
  [49, 'Subtle Silk Horizon', 'nordic'],
  [50, 'Cosmic Violet Mist', 'cyber-nebula'],
  [51, 'Deep Horizon Glow', 'tokyo-night'],
  [52, 'Premium Midnight Silk', 'obsidian-glass'],
  [53, 'Neural Constellation', 'aurora'],
  [54, 'Minimal Light Glass', 'minimal-light'],
  [55, 'Pearl Silk Daylight', 'minimal-light'],
  [56, 'Abyssal Teal Network', 'emerald-forest'],
  [57, 'Iridescent Prism Wave', 'orchestra-omega'],
  [58, 'Emerald Velvet Silk', 'emerald-forest'],
  [59, 'Polar Aurora Borealis', 'aurora'],
  [60, 'Ultraviolet Silk Flow', 'cyber-nebula'],
  [61, 'Liquid Chrome Ripples', 'nordic'],
  [62, 'Sapphire Halo Arc', 'tokyo-night'],
  [63, 'Slate Crystal Waves', 'nordic'],
  [66, 'Midnight Starlight', 'midnight-amoled'],
  [67, 'Pure AMOLED Horizon', 'midnight-amoled']
];

const MOBILE_META: Array<[number, string, string]> = [
  [64, 'Portrait Golden Ribbon', 'obsidian-glass'],
  [65, 'Portrait Teal Pulse', 'emerald-forest'],
  [68, 'Portrait Neural Dust', 'midnight-amoled'],
  [69, 'Portrait Dark Ripples', 'obsidian-glass'],
  [70, 'Portrait Nebula Drift', 'cyber-nebula'],
  [71, 'Portrait Silver Violet', 'orchestra-omega'],
  [72, 'Portrait Horizon Eclipse', 'midnight-amoled'],
  [73, 'Portrait Light Glass', 'minimal-light'],
  [74, 'Portrait Chrome Flow', 'nordic'],
  [75, 'Portrait Carbon Veil', 'midnight-amoled'],
  [76, 'Portrait Aurora Spire', 'aurora'],
  [77, 'Portrait Cobalt Prisms', 'tokyo-night'],
  [78, 'Portrait AMOLED Arc', 'midnight-amoled'],
  [79, 'Portrait Sapphire Ribbon', 'tokyo-night'],
  [80, 'Portrait Crystal Wave', 'nordic'],
  [81, 'Portrait Pearl Satin', 'minimal-light'],
  [82, 'Portrait Deep Cosmos', 'midnight-amoled'],
  [83, 'Portrait Emerald Silk', 'emerald-forest'],
  [84, 'Portrait Polar Glow', 'aurora'],
  [85, 'Portrait Violet Velvet', 'cyber-nebula']
];

const BUNDLED_FULL = new Set([46, 47, 52, 54, 59, 67]);

export const OFFICIAL_WALLPAPERS: OfficialWallpaper[] = [
  ...DESKTOP_META.map(([n, name, theme]) => {
    const id = `wp-${String(n).padStart(3, '0')}`;
    const bundled = BUNDLED_FULL.has(n);
    return {
      id,
      zipEntryNumber: n,
      name,
      category: 'desktop' as const,
      recommendedTheme: theme,
      thumbUrl: `/brand/thumbs/${id}.webp`,
      fullUrl: bundled ? `/brand/wallpapers/${id}.webp` : `/brand/thumbs/${id}.webp`,
      bundledFullRes: bundled
    };
  }),
  ...MOBILE_META.map(([n, name, theme]) => {
    const id = `wp-${String(n).padStart(3, '0')}`;
    return {
      id,
      zipEntryNumber: n,
      name,
      category: 'mobile' as const,
      recommendedTheme: theme,
      thumbUrl: `/brand/thumbs/${id}.webp`,
      fullUrl: `/brand/thumbs/${id}.webp`,
      bundledFullRes: false
    };
  })
];

export const FAVORITES_STORAGE_KEY = 'orchestra.v17.6.wallpaperFavorites';
export const INSTALLED_PACK_STORAGE_KEY = 'orchestra.v17.6.assetPackMeta';

export function loadWallpaperFavorites(): string[] {
  if (typeof localStorage === 'undefined') return ['wp-046', 'wp-052', 'wp-067'];
  try {
    const raw = localStorage.getItem(FAVORITES_STORAGE_KEY);
    if (!raw) return ['wp-046', 'wp-052', 'wp-067'];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed.filter((x): x is string => typeof x === 'string') : [];
  } catch {
    return ['wp-046', 'wp-052', 'wp-067'];
  }
}

export function saveWallpaperFavorites(ids: string[]): void {
  if (typeof localStorage === 'undefined') return;
  try {
    localStorage.setItem(FAVORITES_STORAGE_KEY, JSON.stringify([...new Set(ids)]));
  } catch {}
}

// ============================================================================
// Secure Offline Premium Asset Pack Validation (Section 14)
// Rejects path traversal, absolute paths, scripts, executables, and unsafe SVGs.
// ============================================================================
const ALLOWED_ASSET_EXTS = new Set(['.webp', '.png', '.jpg', '.jpeg', '.svg', '.json', '.txt']);
const MAX_ASSET_BYTES = 12 * 1024 * 1024; // 12 MiB per asset

export interface AssetValidationResult {
  ok: boolean;
  reason?: string;
}

export function validateAssetPackPath(entryPath: string, sizeBytes: number): AssetValidationResult {
  const clean = entryPath.trim();
  if (!clean || clean.includes('\0') || clean.includes('\\')) {
    return { ok: false, reason: 'Invalid or null-byte asset path.' };
  }
  if (clean.startsWith('/') || /^[a-zA-Z]:/.test(clean)) {
    return { ok: false, reason: 'Absolute paths are forbidden in asset packs.' };
  }
  if (/%2e/i.test(clean) || /%2f/i.test(clean)) {
    return { ok: false, reason: 'Encoded traversal sequences are forbidden.' };
  }
  const segs = clean.split('/').filter(Boolean);
  if (segs.some((s) => s === '.' || s === '..')) {
    return { ok: false, reason: 'Path traversal (.. or .) is forbidden.' };
  }
  if (sizeBytes < 0 || sizeBytes > MAX_ASSET_BYTES) {
    return { ok: false, reason: `Asset size exceeds ${MAX_ASSET_BYTES / (1024 * 1024)} MiB safety limit.` };
  }
  const dot = clean.lastIndexOf('.');
  const ext = dot >= 0 ? clean.slice(dot).toLowerCase() : '';
  if (!ALLOWED_ASSET_EXTS.has(ext)) {
    return { ok: false, reason: `Unsupported or executable file extension: ${ext || 'none'}` };
  }
  return { ok: true };
}

export function validateAssetPackSvg(svgSource: string): AssetValidationResult {
  if (/<\s*script\b/i.test(svgSource) || /<\s*foreignObject\b/i.test(svgSource)) {
    return { ok: false, reason: 'Active script or foreignObject tags are forbidden in SVG assets.' };
  }
  if (/\bon[a-z]+\s*=/i.test(svgSource) || /javascript:/i.test(svgSource)) {
    return { ok: false, reason: 'Event handlers or javascript: URIs are forbidden in SVG assets.' };
  }
  return { ok: true };
}
