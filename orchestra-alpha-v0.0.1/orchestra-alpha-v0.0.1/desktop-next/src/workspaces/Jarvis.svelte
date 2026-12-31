<script lang="ts">
  import { MessageSquare, ShieldCheck, Volume2 } from 'lucide-svelte';
  import JarvisOrbDesktop from '../lib/components/JarvisOrbDesktop.svelte';
  import { appStore } from '../lib/stores/app.svelte';

  let voiceNotes = $state('');

  function sendToChat(): void {
    const txt = voiceNotes.trim();
    if (!txt) return;
    appStore.createConversation();
    appStore.appendMessage('user', txt);
    voiceNotes = '';
    appStore.workspace = 'chat';
  }
</script>

<div class="flex-1 overflow-y-auto p-6" data-testid="workspace-jarvis">
  <div class="max-w-[820px] mx-auto space-y-6">
    <section class="flex flex-wrap items-center justify-between gap-4">
      <div>
        <div class="inline-flex items-center gap-1.5 text-[11.5px] font-medium text-[var(--accent)] mb-1">
          <Volume2 class="w-3.5 h-3.5" />
          JARVIS Offline Voice Studio
        </div>
        <h1 class="text-[24px] font-semibold tracking-tight text-[var(--text)]">
          JARVIS Voice Assistant
        </h1>
        <p class="text-[13.5px] text-[var(--text-secondary)] mt-0.5">
          Real Web Audio microphone capture, 20-band live frequency visualization, and offline-first speech routing.
        </p>
      </div>
      <div class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full border border-[var(--border)] bg-[var(--surface)] text-[12px] text-[var(--success)]">
        <ShieldCheck class="w-3.5 h-3.5" />
        Offline Silero VAD · Zero Cloud Audio
      </div>
    </section>

    <JarvisOrbDesktop />

    <section class="p-5 rounded-2xl border border-[var(--border)] bg-[var(--surface)] glass-surface space-y-3">
      <div class="text-[13px] font-semibold text-[var(--text)]">
        Voice Transcript &amp; Chat Handoff
      </div>
      <p class="text-[12px] text-[var(--text-secondary)]">
        Live transcripts or typed follow-ups can be sent directly into an active Orchestra Chat session. Audio activity is never simulated.
      </p>
      <div class="flex gap-2">
        <input
          bind:value={voiceNotes}
          placeholder="Type or paste transcript to hand off to Chat..."
          aria-label="Voice transcript handoff"
          class="flex-1 h-9 px-3 rounded-lg border border-[var(--border)] bg-[var(--elevated)] text-[13px] text-[var(--text)] focus:outline-none focus:border-[var(--accent)]"
        />
        <button
          type="button"
          onclick={sendToChat}
          disabled={!voiceNotes.trim()}
          class="h-9 px-4 rounded-lg bg-[var(--accent)] text-[var(--on-accent)] text-[12.5px] font-medium flex items-center gap-1.5 disabled:opacity-40 motion-control cursor-pointer"
        >
          <MessageSquare class="w-3.5 h-3.5" />
          Send to Chat
        </button>
      </div>
    </section>
  </div>
</div>
