<script lang="ts">
  import { Moon, Search, Sun } from 'lucide-svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import AppearanceEditor from '../lib/components/AppearanceEditor.svelte';
  import JarvisOrbDesktop from '../lib/components/JarvisOrbDesktop.svelte';

  let query = $state('');
  const show = (keywords: string) =>
    !query.trim() || keywords.toLowerCase().includes(query.trim().toLowerCase());
</script>

<div class="flex-1 overflow-y-auto p-6">
  <div class="max-w-[920px] mx-auto space-y-5">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div>
        <h1 class="text-[22px] font-semibold">Settings</h1>
        <p class="text-[13.5px] text-[var(--text-secondary)]">
          Appearance, routing defaults, shortcuts, and build metadata.
        </p>
      </div>
      <div class="flex items-center gap-2 h-9 px-3 rounded-lg border border-[var(--border)] bg-[var(--surface)]">
        <Search class="w-3.5 h-3.5 text-[var(--text-muted)]" />
        <input
          bind:value={query}
          aria-label="Search settings"
          placeholder="Search settings..."
          class="w-[170px] bg-transparent text-[13px] focus:outline-none"
        />
      </div>
    </div>

    {#if show('theme appearance dark light color background glassmorphism quality eco ultra preset catppuccin nord dracula')}
      <AppearanceEditor />
    {/if}

    {#if show('jarvis voice microphone orb audio')}
      <JarvisOrbDesktop />
    {/if}

    {#if show('theme appearance dark light color')}
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] flex flex-wrap items-center justify-between gap-4">
        <div>
          <div class="text-[14px] font-medium">Theme</div>
          <div class="text-[12.5px] text-[var(--text-secondary)]">
            Graphite dark or high-contrast light theme (active: <span class="mono text-[var(--text)]" data-testid="settings-active-theme">{appStore.theme}</span>, persisted locally).
          </div>
        </div>
        <button
          type="button"
          data-testid="settings-theme-toggle"
          onclick={() => appStore.toggleTheme()}
          class="h-9 px-3.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] flex items-center gap-2 text-[13px] motion-control cursor-pointer"
        >
          {#if appStore.theme === 'dark'}
            <Sun class="w-4 h-4" />
            Switch to Light
          {:else}
            <Moon class="w-4 h-4" />
            Switch to Dark
          {/if}
        </button>
      </div>
    {/if}

    {#if show('motion animation reduced spring transitions speed accessibility')}
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] flex flex-wrap items-center justify-between gap-4">
        <div>
          <div class="text-[14px] font-medium">Motion &amp; Transitions</div>
          <div class="text-[12.5px] text-[var(--text-secondary)]">
            Controls CSS and chart animations. OS reduced-motion preference is always respected.
          </div>
        </div>
        <select
          bind:value={appStore.motionMode}
          data-testid="settings-motion-select"
          aria-label="Motion preference"
          class="h-9 px-3 rounded-lg border border-[var(--border)] text-[13px]"
        >
          <option value="full">Full (smooth)</option>
          <option value="balanced">Balanced (crisp)</option>
          <option value="reduced">Reduced (minimal)</option>
          <option value="off">Off (instant)</option>
        </select>
      </div>
    {/if}

    {#if show('routing profile governor budget intelligence eco balanced performance deep')}
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] flex flex-wrap items-center justify-between gap-4">
        <div>
          <div class="text-[14px] font-medium">Default Routing Profile</div>
          <div class="text-[12.5px] text-[var(--text-secondary)]">
            Controls Governor resource and token budget defaults.
          </div>
        </div>
        <select
          bind:value={appStore.profile}
          aria-label="Default routing profile"
          class="h-9 px-3 rounded-lg border border-[var(--border)] text-[13px]"
        >
          <option value="eco">eco</option>
          <option value="balanced">balanced</option>
          <option value="performance">performance</option>
          <option value="deep">deep</option>
        </select>
      </div>
    {/if}

    {#if show('keyboard shortcuts ctrl escape enter palette')}
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-2.5 text-[13px]">
        <div class="font-medium text-[14px]">Keyboard Shortcuts</div>
        <div class="flex justify-between text-[var(--text-secondary)]">
          <span>Command Palette</span>
          <kbd class="mono px-2 py-0.5 rounded bg-[var(--elevated)] border border-[var(--border)] text-[11.5px]">Ctrl+K</kbd>
        </div>
        <div class="flex justify-between text-[var(--text-secondary)]">
          <span>Send Chat Message</span>
          <kbd class="mono px-2 py-0.5 rounded bg-[var(--elevated)] border border-[var(--border)] text-[11.5px]">Enter</kbd>
        </div>
        <div class="flex justify-between text-[var(--text-secondary)]">
          <span>Close Overlay</span>
          <kbd class="mono px-2 py-0.5 rounded bg-[var(--elevated)] border border-[var(--border)] text-[11.5px]">Escape</kbd>
        </div>
      </div>
    {/if}

    {#if show('about version tauri backend security ipc')}
      <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-1.5 text-[13px]">
        <div class="font-medium text-[14px]">About AI Orchestra Next</div>
        <div class="text-[12.5px] text-[var(--text-secondary)] mono">
          version: 2.0.0-alpha.2 · shell: Tauri 2 + Svelte 5 · ipc: narrow typed (no shell bridge)
        </div>
        <div class="text-[12.5px] text-[var(--text-secondary)]">
          Fallback egui desktop application remains preserved separately.
        </div>
      </div>
    {/if}
  </div>
</div>
