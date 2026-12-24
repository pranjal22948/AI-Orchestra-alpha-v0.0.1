<script lang="ts">
  import { Moon, Sun } from 'lucide-svelte';
  import { appStore } from '../lib/stores/app.svelte';
</script>

<div class="flex-1 overflow-y-auto p-6">
  <div class="max-w-[900px] mx-auto space-y-5">
    <div>
      <h1 class="text-[20px] font-semibold">Settings</h1>
      <p class="text-[13px] text-[var(--text-secondary)]">
        Appearance, shortcuts, and frontend safety configuration.
      </p>
    </div>

    <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-4">
      <div class="flex items-center justify-between">
        <div>
          <div class="text-[14px] font-medium">Theme</div>
          <div class="text-[12.5px] text-[var(--text-secondary)]">
            Graphite dark or high-contrast light theme (persisted in local storage).
          </div>
        </div>
        <button
          type="button"
          onclick={() => appStore.toggleTheme()}
          class="h-9 px-3.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] flex items-center gap-2 text-[13px] cursor-pointer"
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

      <div class="border-t border-[var(--border)] pt-4 flex items-center justify-between">
        <div>
          <div class="text-[14px] font-medium">Default Routing Profile</div>
          <div class="text-[12.5px] text-[var(--text-secondary)]">
            Controls Governor resource/token budget defaults.
          </div>
        </div>
        <select
          bind:value={appStore.profile}
          class="h-9 px-3 rounded-lg border border-[var(--border)] bg-[var(--elevated)] text-[13px]"
        >
          <option value="eco">eco</option>
          <option value="balanced">balanced</option>
          <option value="performance">performance</option>
          <option value="deep">deep</option>
        </select>
      </div>
    </div>

    <div class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-2 text-[13px]">
      <div class="font-medium">Keyboard Shortcuts</div>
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
  </div>
</div>
