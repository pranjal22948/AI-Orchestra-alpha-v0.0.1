<script lang="ts">
  import { Check, Download, Plus, Redo2, RotateCcw, Sparkles, Trash2, Undo2, Upload } from 'lucide-svelte';
  import WallpaperGalleryPanel from './WallpaperGalleryPanel.svelte';
  import {
    appearanceStore,
    THEME_LIST,
    type BackgroundMode,
    type DensityMode,
    type FontFamilyChoice,
    type GraphicsQuality,
    type SidebarPosition
  } from '../stores/appearance.svelte';

  const BG_MODES: Array<{ id: BackgroundMode; label: string }> = [
    { id: 'solid', label: 'Solid' },
    { id: 'aurora', label: 'Aurora' },
    { id: 'liquid', label: 'Liquid' },
    { id: 'mesh', label: 'Soft Mesh' },
    { id: 'nebula', label: 'Cosmic Nebula' },
    { id: 'neural', label: 'Neural Network' },
    { id: 'orbs', label: 'Glowing Orbs' },
    { id: 'starfield', label: 'Starfield' },
    { id: 'particles', label: 'Particles' },
    { id: 'waves', label: 'Fluid Waves' },
    { id: 'silk', label: 'Silk' },
    { id: 'geometric', label: 'Geometric' },
    { id: 'noise', label: 'Minimal Noise' },
    { id: 'wallpaper', label: 'Wallpaper' },
    { id: 'custom-gradient', label: 'Multi-Stop Gradient' },
    { id: 'custom-image', label: 'Local Image' }
  ];

  let importStatus = $state('');

  const cfg = $derived(appearanceStore.config);

  function handleExport(): void {
    const blob = new Blob([appearanceStore.exportJson()], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `orchestra-theme-${cfg.preset}.json`;
    a.click();
    URL.revokeObjectURL(url);
  }

  function handleImportFile(e: Event): void {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      const ok = appearanceStore.importJson(String(reader.result ?? ''));
      importStatus = ok ? 'Theme imported and applied.' : 'Invalid theme JSON file.';
    };
    reader.readAsText(file);
  }

  function handleBackgroundImage(e: Event): void {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      appearanceStore.update({
        backgroundMode: 'custom-image',
        backgroundImageUrl: String(reader.result ?? '')
      });
    };
    reader.readAsDataURL(file);
  }
</script>

<section
  class="p-5 rounded-xl border border-[var(--border)] bg-[var(--surface)] glass-surface space-y-5"
  data-testid="v17-appearance-editor"
>
  <div class="flex flex-wrap items-center justify-between gap-3">
    <div class="flex items-center gap-2">
      <Sparkles class="w-4 h-4 text-[var(--accent)]" />
      <div>
        <h2 class="text-[15px] font-semibold">V17 Theme &amp; Visual Studio</h2>
        <p class="text-[12px] text-[var(--text-secondary)]">
          15 themes, custom backgrounds, glassmorphism, and adaptive graphics quality (persisted locally).
        </p>
      </div>
    </div>
    <div class="flex items-center gap-2">
      <button
        type="button"
        onclick={handleExport}
        class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12px] flex items-center gap-1.5 motion-control cursor-pointer"
      >
        <Download class="w-3.5 h-3.5" />
        Export
      </button>
      <label
        class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12px] flex items-center gap-1.5 motion-control cursor-pointer"
      >
        <Upload class="w-3.5 h-3.5" />
        Import
        <input type="file" accept="application/json" onchange={handleImportFile} class="hidden" />
      </label>
      <button
        type="button"
        disabled={!appearanceStore.canUndo}
        onclick={() => appearanceStore.undo()}
        class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] disabled:opacity-40 text-[12px] flex items-center gap-1.5 motion-control cursor-pointer"
      >
        <Undo2 class="w-3.5 h-3.5" />
        Undo
      </button>
      <button
        type="button"
        disabled={!appearanceStore.canRedo}
        onclick={() => appearanceStore.redo()}
        class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] disabled:opacity-40 text-[12px] flex items-center gap-1.5 motion-control cursor-pointer"
      >
        <Redo2 class="w-3.5 h-3.5" />
        Redo
      </button>
      <button
        type="button"
        data-testid="appearance-reset-btn"
        onclick={() => appearanceStore.reset()}
        class="h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12px] flex items-center gap-1.5 motion-control cursor-pointer"
      >
        <RotateCcw class="w-3.5 h-3.5" />
        Reset
      </button>
    </div>
  </div>

  {#if importStatus}
    <div class="text-[12px] text-[var(--accent)]">{importStatus}</div>
  {/if}

  <!-- Adaptive Graphics Quality -->
  <div class="space-y-2">
    <div class="text-[12.5px] font-medium">Adaptive Graphics Quality</div>
    <div class="grid grid-cols-3 gap-2">
      {#each (['eco', 'balanced', 'ultra'] as GraphicsQuality[]) as q}
        <button
          type="button"
          data-testid={`quality-${q}`}
          onclick={() => appearanceStore.setQuality(q)}
          class="p-2.5 rounded-lg border text-left motion-control cursor-pointer {cfg.quality === q
            ? 'border-[var(--accent)] bg-[var(--accent-soft)]'
            : 'border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)]'}"
        >
          <div class="text-[12.5px] font-semibold uppercase">{q}</div>
          <div class="text-[11px] text-[var(--text-secondary)]">
            {q === 'eco'
              ? 'Zero blur · static · lowest RAM/GPU'
              : q === 'balanced'
                ? 'Crisp 60 FPS · subtle glass'
                : 'Rich springs · canvas · full glass'}
          </div>
        </button>
      {/each}
    </div>
  </div>

  <!-- 15 Theme Presets -->
  <div class="space-y-2">
    <div class="text-[12.5px] font-medium">Theme Library ({THEME_LIST.length} presets)</div>
    <div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-5 gap-2">
      {#each THEME_LIST as t}
        <button
          type="button"
          data-testid={`theme-preset-${t.id}`}
          onclick={() => appearanceStore.setPreset(t.id)}
          class="p-2 rounded-lg border text-left motion-control cursor-pointer flex items-center gap-2 {cfg.preset === t.id
            ? 'border-[var(--accent)] bg-[var(--accent-soft)]'
            : 'border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)]'}"
        >
          <span
            class="w-5 h-5 rounded-full shrink-0 border border-white/20 flex items-center justify-center"
            style="background: linear-gradient(135deg, {t.bg} 45%, {t.accent} 55%);"
          >
            {#if cfg.preset === t.id}
              <Check class="w-3 h-3 text-white drop-shadow" />
            {/if}
          </span>
          <span class="text-[11.5px] font-medium truncate">{t.name}</span>
        </button>
      {/each}
    </div>
  </div>

  <!-- Background Engine -->
  <div class="space-y-2.5">
    <div class="flex items-center justify-between">
      <div class="text-[12.5px] font-medium">Background Engine</div>
      {#if cfg.backgroundMode === 'custom-image'}
        <label class="text-[11.5px] text-[var(--accent)] underline cursor-pointer">
          Choose local image
          <input type="file" accept="image/*" onchange={handleBackgroundImage} class="hidden" />
        </label>
      {/if}
    </div>
    <div class="flex flex-wrap gap-1.5">
      {#each BG_MODES as bg}
        <button
          type="button"
          data-testid={`bg-mode-${bg.id}`}
          onclick={() => appearanceStore.update({ backgroundMode: bg.id })}
          class="h-7 px-2.5 rounded-md border text-[11.5px] motion-control cursor-pointer {cfg.backgroundMode === bg.id
            ? 'border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--accent)] font-medium'
            : 'border-[var(--border)] bg-[var(--elevated)] text-[var(--text-secondary)] hover:text-[var(--text)]'}"
        >
          {bg.label}
        </button>
      {/each}
    </div>
    {#if cfg.backgroundMode === 'custom-gradient'}
      <div class="p-3 rounded-lg border border-[var(--border)] bg-[var(--elevated)] space-y-2.5" data-testid="gradient-editor">
        <div class="flex items-center justify-between">
          <span class="text-[12px] font-medium">Multi-Stop Gradient Editor ({cfg.gradientAngle ?? 135}°)</span>
          <button
            type="button"
            onclick={() =>
              appearanceStore.update({
                gradientStops: [...(cfg.gradientStops ?? []), { color: '#38bdf8', pos: 80 }]
              })}
            class="h-7 px-2 rounded border border-[var(--border)] bg-[var(--surface)] text-[11px] flex items-center gap-1 cursor-pointer"
          >
            <Plus class="w-3 h-3" /> Add Stop
          </button>
        </div>
        <div
          class="h-8 w-full rounded-md border border-[var(--border)]"
          style="background: linear-gradient({cfg.gradientAngle ?? 135}deg, {(cfg.gradientStops ?? []).map((s) => `${s.color} ${s.pos}%`).join(', ')});"
        ></div>
        <label class="block text-[11.5px]">
          <span class="text-[var(--text-secondary)]">Direction ({cfg.gradientAngle ?? 135}°)</span>
          <input
            type="range"
            min="0"
            max="360"
            step="5"
            value={cfg.gradientAngle ?? 135}
            oninput={(e) => appearanceStore.update({ gradientAngle: Number((e.target as HTMLInputElement).value) })}
            class="w-full accent-[var(--accent)]"
          />
        </label>
        <div class="space-y-1.5">
          {#each (cfg.gradientStops ?? []) as stop, idx}
            <div class="flex items-center gap-2 text-[11.5px]">
              <input
                type="color"
                value={stop.color}
                oninput={(e) => {
                  const next = [...(cfg.gradientStops ?? [])];
                  next[idx] = { ...stop, color: (e.target as HTMLInputElement).value };
                  appearanceStore.update({ gradientStops: next });
                }}
                class="h-7 w-9 rounded border border-[var(--border)] bg-transparent cursor-pointer"
              />
              <input
                type="range"
                min="0"
                max="100"
                value={stop.pos}
                oninput={(e) => {
                  const next = [...(cfg.gradientStops ?? [])];
                  next[idx] = { ...stop, pos: Number((e.target as HTMLInputElement).value) };
                  appearanceStore.update({ gradientStops: next });
                }}
                class="flex-1 accent-[var(--accent)]"
              />
              <span class="mono w-9 text-right">{stop.pos}%</span>
              {#if (cfg.gradientStops ?? []).length > 2}
                <button
                  type="button"
                  onclick={() =>
                    appearanceStore.update({
                      gradientStops: (cfg.gradientStops ?? []).filter((_, i) => i !== idx)
                    })}
                  aria-label="Remove gradient stop"
                  class="w-6 h-6 rounded flex items-center justify-center hover:text-[var(--error)] cursor-pointer"
                >
                  <Trash2 class="w-3 h-3" />
                </button>
              {/if}
            </div>
          {/each}
        </div>
      </div>
    {/if}
    <div class="grid grid-cols-2 md:grid-cols-4 gap-3 pt-1 text-[11.5px]">
      <label class="space-y-1">
        <span class="text-[var(--text-secondary)]">Opacity ({Math.round(cfg.bgOpacity * 100)}%)</span>
        <input
          type="range"
          min="0.1"
          max="1"
          step="0.05"
          value={cfg.bgOpacity}
          oninput={(e) => appearanceStore.update({ bgOpacity: Number((e.target as HTMLInputElement).value) })}
          class="w-full accent-[var(--accent)]"
        />
      </label>
      <label class="space-y-1">
        <span class="text-[var(--text-secondary)]">Brightness ({Math.round(cfg.bgBrightness * 100)}%)</span>
        <input
          type="range"
          min="0.4"
          max="1.4"
          step="0.05"
          value={cfg.bgBrightness}
          oninput={(e) => appearanceStore.update({ bgBrightness: Number((e.target as HTMLInputElement).value) })}
          class="w-full accent-[var(--accent)]"
        />
      </label>
      <label class="space-y-1">
        <span class="text-[var(--text-secondary)]">BG Blur ({cfg.bgBlur}px)</span>
        <input
          type="range"
          min="0"
          max="24"
          step="1"
          value={cfg.bgBlur}
          oninput={(e) => appearanceStore.update({ bgBlur: Number((e.target as HTMLInputElement).value) })}
          class="w-full accent-[var(--accent)]"
        />
      </label>
      <label class="space-y-1">
        <span class="text-[var(--text-secondary)]">Motion Speed ({cfg.bgSpeed.toFixed(1)}x)</span>
        <input
          type="range"
          min="0.25"
          max="2"
          step="0.25"
          value={cfg.bgSpeed}
          oninput={(e) => appearanceStore.update({ bgSpeed: Number((e.target as HTMLInputElement).value) })}
          class="w-full accent-[var(--accent)]"
        />
      </label>
      <label class="space-y-1">
        <span class="text-[var(--text-secondary)]">Saturation ({Math.round((cfg.bgSaturation ?? 1) * 100)}%)</span>
        <input
          type="range"
          min="0.5"
          max="1.6"
          step="0.05"
          value={cfg.bgSaturation ?? 1}
          oninput={(e) => appearanceStore.update({ bgSaturation: Number((e.target as HTMLInputElement).value) })}
          class="w-full accent-[var(--accent)]"
        />
      </label>
      <label class="flex items-center gap-2 pt-4 cursor-pointer">
        <input
          type="checkbox"
          checked={cfg.cursorParallax}
          onchange={(e) => appearanceStore.update({ cursorParallax: (e.target as HTMLInputElement).checked })}
          class="accent-[var(--accent)]"
        />
        <span>Cursor Parallax</span>
      </label>
    </div>
  </div>

  <!-- Layout, Typography & Glassmorphism -->
  <div class="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-4 gap-3 pt-1 text-[12px]">
    <label class="space-y-1">
      <span class="text-[var(--text-secondary)]">Accent Override</span>
      <div class="flex items-center gap-2">
        <input
          type="color"
          value={cfg.customAccent || '#a78bfa'}
          oninput={(e) => appearanceStore.update({ customAccent: (e.target as HTMLInputElement).value })}
          class="h-8 w-10 rounded border border-[var(--border)] bg-transparent cursor-pointer"
        />
        <span class="mono text-[11px] text-[var(--text-muted)]">{cfg.customAccent || 'Theme default'}</span>
      </div>
    </label>
    <label class="space-y-1">
      <span class="text-[var(--text-secondary)]">Density</span>
      <select
        value={cfg.density}
        onchange={(e) => appearanceStore.update({ density: (e.target as HTMLSelectElement).value as DensityMode })}
        class="w-full h-8 px-2 rounded-lg border border-[var(--border)] bg-[var(--elevated)]"
      >
        <option value="compact">Compact</option>
        <option value="comfortable">Comfortable</option>
        <option value="spacious">Spacious</option>
      </select>
    </label>
    <label class="space-y-1">
      <span class="text-[var(--text-secondary)]">Font Family</span>
      <select
        value={cfg.fontFamily}
        onchange={(e) => appearanceStore.update({ fontFamily: (e.target as HTMLSelectElement).value as FontFamilyChoice })}
        class="w-full h-8 px-2 rounded-lg border border-[var(--border)] bg-[var(--elevated)]"
      >
        <option value="system">System UI</option>
        <option value="sans">Modern Sans</option>
        <option value="mono">Monospace</option>
      </select>
    </label>
    <label class="space-y-1">
      <span class="text-[var(--text-secondary)]">Sidebar Side</span>
      <select
        value={cfg.sidebarPosition}
        onchange={(e) => appearanceStore.update({ sidebarPosition: (e.target as HTMLSelectElement).value as SidebarPosition })}
        class="w-full h-8 px-2 rounded-lg border border-[var(--border)] bg-[var(--elevated)]"
      >
        <option value="left">Left</option>
        <option value="right">Right</option>
      </select>
    </label>
    <label class="space-y-1">
      <span class="text-[var(--text-secondary)]">Font Size ({cfg.fontSize}px)</span>
      <input
        type="range"
        min="13"
        max="17"
        step="1"
        value={cfg.fontSize}
        oninput={(e) => appearanceStore.update({ fontSize: Number((e.target as HTMLInputElement).value) })}
        class="w-full accent-[var(--accent)]"
      />
    </label>
    <label class="space-y-1">
      <span class="text-[var(--text-secondary)]">Corner Radius ({cfg.borderRadius}px)</span>
      <input
        type="range"
        min="6"
        max="18"
        step="1"
        value={cfg.borderRadius}
        oninput={(e) => appearanceStore.update({ borderRadius: Number((e.target as HTMLInputElement).value) })}
        class="w-full accent-[var(--accent)]"
      />
    </label>
    <label class="space-y-1">
      <span class="text-[var(--text-secondary)]">Chat Width ({cfg.chatMaxWidth}px)</span>
      <input
        type="range"
        min="680"
        max="1100"
        step="20"
        value={cfg.chatMaxWidth}
        oninput={(e) => appearanceStore.update({ chatMaxWidth: Number((e.target as HTMLInputElement).value) })}
        class="w-full accent-[var(--accent)]"
      />
    </label>
    <label class="flex items-center gap-2 pt-4 cursor-pointer">
      <input
        type="checkbox"
        checked={cfg.glassEnabled}
        onchange={(e) => appearanceStore.update({ glassEnabled: (e.target as HTMLInputElement).checked })}
        class="accent-[var(--accent)]"
      />
      <span>Glassmorphism</span>
    </label>
  </div>

  <WallpaperGalleryPanel />
</section>
