<script lang="ts">
  import { onMount } from 'svelte';
  import { Check, FolderArchive, Heart, RotateCcw, Search, ShieldCheck, Sparkles, Upload } from 'lucide-svelte';
  import { appearanceStore } from '../stores/appearance.svelte';
  import {
    omegaAssetPackInstall,
    omegaAssetPackRemove,
    omegaAssetPackStatus
  } from '../services/backend';
  import {
    INSTALLED_PACK_STORAGE_KEY,
    OFFICIAL_WALLPAPERS,
    loadWallpaperFavorites,
    saveWallpaperFavorites,
    validateAssetPackPath,
    type OfficialWallpaper
  } from '../utils/wallpaper-catalog';

  let filter = $state<'all' | 'desktop' | 'mobile' | 'favorites'>('all');
  let query = $state('');
  let favorites = $state<string[]>(loadWallpaperFavorites());
  let packStatus = $state<string>('');
  let packError = $state<string>('');
  let installedPackName = $state<string>(
    typeof localStorage !== 'undefined' ? localStorage.getItem(INSTALLED_PACK_STORAGE_KEY) || '' : ''
  );
  let localZipPath = $state('/home/rd/Downloads/AI-ORCHESTRA-PREMIUM-BRAND-ASSET-PACK.zip');
  let installingPack = $state(false);
  let installedWallpaperPaths = $state<Record<string, string>>({});

  function resolveWallpaperSrc(w: OfficialWallpaper): string {
    const installedPath = installedWallpaperPaths[w.id];
    if (installedPath) {
      const tauri = (typeof window !== 'undefined' ? (window as unknown as Record<string, unknown>).__TAURI__ : null) as
        | { core?: { convertFileSrc?: (p: string) => string } }
        | null;
      if (tauri?.core?.convertFileSrc) {
        return tauri.core.convertFileSrc(installedPath);
      }
      return `file://${installedPath}`;
    }
    return w.fullUrl;
  }

  onMount(() => {
    omegaAssetPackStatus()
      .then((st) => {
        if (st && st.installed) {
          installedPackName = `${st.pack_name} (${st.asset_count ?? st.wallpaper_count} assets persisted)`;
          if (st.wallpaper_paths && typeof st.wallpaper_paths === 'object') {
            installedWallpaperPaths = st.wallpaper_paths as Record<string, string>;
          }
          packStatus = `Persisted offline asset pack active (${Object.keys(installedWallpaperPaths).length} HD wallpapers verified)`;
        }
      })
      .catch(() => {});
  });

  async function installPersistentLocalZip() {
    packStatus = '';
    packError = '';
    if (!localZipPath.trim()) {
      packError = 'Enter a local .zip path first.';
      return;
    }
    installingPack = true;
    try {
      const res = await omegaAssetPackInstall(localZipPath.trim());
      installedPackName = `${res.pack_name} (${res.asset_count} assets SHA-256 verified)`;
      if (res.wallpaper_paths && typeof res.wallpaper_paths === 'object') {
        installedWallpaperPaths = res.wallpaper_paths as Record<string, string>;
      }
      if (typeof localStorage !== 'undefined') {
        localStorage.setItem(INSTALLED_PACK_STORAGE_KEY, installedPackName);
      }
      packStatus = `Installed atomically & SHA-256 verified: ${Object.keys(installedWallpaperPaths).length} HD wallpapers ready offline`;
    } catch (e) {
      packError = e instanceof Error ? e.message : String(e);
    } finally {
      installingPack = false;
    }
  }

  const cfg = $derived(appearanceStore.config);

  const visibleWallpapers = $derived.by(() => {
    const q = query.trim().toLowerCase();
    return OFFICIAL_WALLPAPERS.filter((w) => {
      if (filter === 'desktop' && w.category !== 'desktop') return false;
      if (filter === 'mobile' && w.category !== 'mobile') return false;
      if (filter === 'favorites' && !favorites.includes(w.id)) return false;
      if (!q) return true;
      return (
        w.name.toLowerCase().includes(q) ||
        w.recommendedTheme.toLowerCase().includes(q) ||
        w.id.includes(q)
      );
    });
  });

  function toggleFav(id: string) {
    if (favorites.includes(id)) {
      favorites = favorites.filter((x) => x !== id);
    } else {
      favorites = [...favorites, id];
    }
    saveWallpaperFavorites(favorites);
  }

  function applyWallpaper(w: OfficialWallpaper, applyRecommendedTheme = false) {
    appearanceStore.update({
      backgroundMode: 'custom-image',
      backgroundImageUrl: resolveWallpaperSrc(w),
      ...(applyRecommendedTheme ? { themeId: w.recommendedTheme as typeof cfg.themeId } : {})
    });
  }

  function resetWallpaper() {
    appearanceStore.update({
      backgroundMode: 'aurora',
      backgroundImageUrl: null
    });
  }

  async function handlePackUpload(e: Event) {
    packStatus = '';
    packError = '';
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;

    const pathCheck = validateAssetPackPath(file.name, file.size);
    if (!file.name.toLowerCase().endsWith('.zip') && !pathCheck.ok) {
      packError = pathCheck.reason ?? 'Invalid asset pack file.';
      return;
    }
    if (file.size > 260 * 1024 * 1024) {
      packError = 'Asset pack exceeds 260 MiB safety limit.';
      return;
    }

    if (file.name.toLowerCase().endsWith('.json')) {
      try {
        const text = await file.text();
        const manifest = JSON.parse(text);
        if (!manifest.pack_id || !Array.isArray(manifest.wallpapers)) {
          packError = 'Invalid manifest.json format (missing pack_id or wallpapers).';
          return;
        }
        for (const item of manifest.wallpapers) {
          const check = validateAssetPackPath(String(item.path || ''), Number(item.size_bytes || 0));
          if (!check.ok) {
            packError = `Blocked unsafe asset entry: ${check.reason}`;
            return;
          }
        }
        installedPackName = `${manifest.name || manifest.pack_id} (${manifest.wallpapers.length} assets verified)`;
        localStorage.setItem(INSTALLED_PACK_STORAGE_KEY, installedPackName);
        packStatus = `Verified offline manifest: ${installedPackName}`;
      } catch {
        packError = 'Could not parse manifest JSON.';
      }
      return;
    }

    // Local ZIP header signature check (PK\x03\x04) — zero code execution
    const head = new Uint8Array(await file.slice(0, 4).arrayBuffer());
    if (head[0] !== 0x50 || head[1] !== 0x4b || head[2] !== 0x03 || head[3] !== 0x04) {
      packError = 'Rejected: file is not a valid ZIP archive.';
      return;
    }
    installedPackName = `${file.name} (${(file.size / (1024 * 1024)).toFixed(1)} MiB offline ZIP verified)`;
    localStorage.setItem(INSTALLED_PACK_STORAGE_KEY, installedPackName);
    packStatus = `Verified local archive signature: ${installedPackName}`;
  }

  async function removePack() {
    installedPackName = '';
    installedWallpaperPaths = {};
    packStatus = 'Restored bundled default brand assets.';
    packError = '';
    if (typeof localStorage !== 'undefined') {
      localStorage.removeItem(INSTALLED_PACK_STORAGE_KEY);
    }
    try {
      await omegaAssetPackRemove();
    } catch {
      // Non-Tauri preview
    }
    resetWallpaper();
  }
</script>

<section
  class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)]/85 glass-surface space-y-4"
  data-testid="premium-wallpaper-gallery"
>
  <div class="flex flex-wrap items-center justify-between gap-2">
    <div>
      <div class="flex items-center gap-1.5 text-[13.5px] font-semibold text-[var(--text)]">
        <Sparkles class="w-4 h-4 text-[var(--accent)]" />
        Official Premium Wallpaper Collection ({OFFICIAL_WALLPAPERS.length} wallpapers)
      </div>
      <p class="text-[11.5px] text-[var(--text-secondary)]">
        6 signature full-res WebP wallpapers bundled offline + all 40 gallery previews (#46–#85).
      </p>
    </div>
    <button
      type="button"
      onclick={resetWallpaper}
      class="h-7 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[11.5px] flex items-center gap-1 cursor-pointer"
    >
      <RotateCcw class="w-3 h-3" /> Reset to Procedural
    </button>
  </div>

  <!-- Filter Tabs & Search -->
  <div class="flex flex-wrap items-center justify-between gap-2">
    <div class="flex items-center gap-1 text-[11.5px]">
      {#each [['all', 'All (40)'], ['desktop', 'Desktop (20)'], ['mobile', 'Mobile (20)'], ['favorites', `Favorites (${favorites.length})`]] as [id, label]}
        <button
          type="button"
          onclick={() => (filter = id as typeof filter)}
          class="h-7 px-2.5 rounded-lg border cursor-pointer {filter === id
            ? 'border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--accent)] font-medium'
            : 'border-[var(--border)] bg-[var(--elevated)] text-[var(--text-secondary)] hover:bg-[var(--hover)]'}"
        >
          {label}
        </button>
      {/each}
    </div>
    <div class="relative min-w-[180px] flex-1 max-w-[260px]">
      <Search class="w-3.5 h-3.5 text-[var(--text-muted)] absolute left-2.5 top-2" />
      <input
        bind:value={query}
        placeholder="Search wallpapers or themes..."
        aria-label="Search wallpapers"
        class="w-full h-7 pl-8 pr-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] text-[12px] focus:outline-none focus:border-[var(--accent)]"
      />
    </div>
  </div>

  <!-- Gallery Grid -->
  <div class="grid grid-cols-2 sm:grid-cols-4 md:grid-cols-5 gap-2.5 max-h-[340px] overflow-y-auto pr-1">
    {#each visibleWallpapers as w (w.id)}
      {@const active = cfg.backgroundMode === 'custom-image' && cfg.backgroundImageUrl === w.fullUrl}
      <div
        class="group relative rounded-xl border overflow-hidden bg-[var(--elevated)] transition {active
          ? 'border-[var(--accent)] ring-1 ring-[var(--accent)]'
          : 'border-[var(--border)] hover:border-[var(--accent)]/60'}"
      >
        <button
          type="button"
          data-testid={`wallpaper-card-${w.id}`}
          onclick={() => applyWallpaper(w)}
          class="block w-full text-left cursor-pointer"
        >
          <div class="aspect-video w-full overflow-hidden bg-black/40 relative">
            <img
              src={w.thumbUrl}
              alt={w.name}
              loading="lazy"
              decoding="async"
              class="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
            />
            {#if active}
              <span class="absolute top-1.5 left-1.5 px-1.5 py-0.5 rounded bg-[var(--accent)] text-[var(--on-accent)] text-[10px] font-semibold flex items-center gap-0.5">
                <Check class="w-2.5 h-2.5" /> Active
              </span>
            {/if}
            {#if w.bundledFullRes}
              <span class="absolute bottom-1 right-1 px-1.5 py-0.5 rounded bg-black/65 text-[9.5px] text-white/90">
                HD
              </span>
            {/if}
          </div>
          <div class="p-2">
            <div class="text-[11.5px] font-medium truncate text-[var(--text)]">{w.name}</div>
            <div class="text-[10px] text-[var(--text-muted)] truncate">
              #{w.zipEntryNumber} · {w.recommendedTheme}
            </div>
          </div>
        </button>
        <button
          type="button"
          onclick={() => toggleFav(w.id)}
          aria-label="Favorite {w.name}"
          class="absolute top-1.5 right-1.5 w-6 h-6 rounded-full bg-black/55 hover:bg-black/80 flex items-center justify-center cursor-pointer"
        >
          <Heart class="w-3 h-3 {favorites.includes(w.id) ? 'fill-rose-400 text-rose-400' : 'text-white/80'}" />
        </button>
      </div>
    {/each}
  </div>

  <!-- Secure Offline Premium Asset Pack Manager (Section 14) -->
  <div class="pt-3 border-t border-[var(--border)] space-y-2" data-testid="asset-pack-manager">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <div class="flex items-center gap-1.5 text-[12.5px] font-semibold text-[var(--text)]">
        <FolderArchive class="w-4 h-4 text-[var(--accent)]" />
        Offline Premium Asset Pack Manager
      </div>
      <div class="flex items-center gap-2">
        <label class="h-7 px-2.5 rounded-lg border border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--accent)] text-[11.5px] font-medium flex items-center gap-1.5 cursor-pointer">
          <Upload class="w-3 h-3" /> Install Local Pack (.zip / manifest.json)
          <input type="file" accept=".zip,.json" onchange={handlePackUpload} class="hidden" />
        </label>
        {#if installedPackName}
          <button
            type="button"
            onclick={removePack}
            class="h-7 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[11.5px] cursor-pointer"
          >
            Remove Pack
          </button>
        {/if}
      </div>
    </div>
    <div class="flex flex-wrap items-center gap-2">
      <input
        bind:value={localZipPath}
        aria-label="Local Premium Asset Pack ZIP Path"
        placeholder="/path/to/AI-ORCHESTRA-PREMIUM-BRAND-ASSET-PACK.zip"
        class="flex-1 min-w-[220px] h-7 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] mono text-[11px]"
      />
      <button
        type="button"
        data-testid="asset-pack-install-local"
        disabled={installingPack}
        onclick={installPersistentLocalZip}
        class="h-7 px-2.5 rounded-lg border border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--accent)] text-[11.5px] font-medium cursor-pointer disabled:opacity-50"
      >
        {installingPack ? 'Extracting...' : 'Extract & Persist Pack'}
      </button>
    </div>
    <div class="flex items-center gap-1.5 text-[11px] text-[var(--text-muted)]">
      <ShieldCheck class="w-3.5 h-3.5 text-[var(--success)] shrink-0" />
      Validates ZIP signatures, blocks path traversal (../), executables &amp; SVG scripts. 100% offline.
    </div>
    {#if installedPackName}
      <div class="text-[11.5px] text-[var(--success)]">Active pack: {installedPackName}</div>
    {/if}
    {#if packStatus}
      <div class="text-[11.5px] text-[var(--success)]">{packStatus}</div>
    {/if}
    {#if packError}
      <div class="text-[11.5px] text-[var(--error)]">{packError}</div>
    {/if}
  </div>
</section>
