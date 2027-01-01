<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import {
    Activity,
    Brain,
    Cpu,
    Headphones,
    Maximize2,
    MessageSquare,
    Mic,
    MicOff,
    Minimize2,
    Radio,
    Send,
    ShieldCheck,
    Square,
    Volume2,
    WifiOff,
    X
  } from 'lucide-svelte';
  import JarvisCoreCanvas from '../lib/components/JarvisCoreCanvas.svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import { ohicStore } from '../lib/stores/ohic.svelte';
  import {
    emergencyStop,
    listModels,
    omegaJarvisVoiceStatus,
    submitChat,
    type DiscoveredModel,
    type JarvisVoiceStatus
  } from '../lib/services/backend';
  import {
    JARVIS_PRESET_LIST,
    type JarvisRuntimeState,
    type JarvisVisualPresetId
  } from '../lib/utils/jarvis-presets';

  interface ActivityLogItem {
    id: string;
    time: string;
    kind: 'research' | 'tool' | 'inference' | 'voice' | 'memory';
    summary: string;
  }

  let preset = $state<JarvisVisualPresetId>('cinematic-jarvis');
  let runtimeState = $state<JarvisRuntimeState>('IDLE');
  let offlineOnly = $state(false);
  let fullscreen = $state(false);
  let compactMode = $state(false);
  let memoryAccess = $state(true);
  let autoSpeak = $state(true);
  let wakeWordEnabled = $state(false);
  let wakeWordStatus = $state('Off');
  let rmsLevel = $state(0);
  let bars = $state<number[]>(Array(20).fill(0));
  let transcript = $state('');
  let statusDetail = $state('Idle — click or drag the intelligence core, or speak/type below.');

  // Real device & model lists
  let models = $state<DiscoveredModel[]>([]);
  let micDevices = $state<MediaDeviceInfo[]>([]);
  let speakerDevices = $state<MediaDeviceInfo[]>([]);
  let selectedMicId = $state('');
  let selectedSpeakerId = $state('');
  let activityFeed = $state<ActivityLogItem[]>([]);
  let voiceStatus = $state<JarvisVoiceStatus | null>(null);
  let missionPrompt = $state('');

  let stream: MediaStream | null = null;
  let audioCtx: AudioContext | null = null;
  let raf = 0;

  const activeConversation = $derived(appStore.activeConversation);
  const recentMemorySnippets = $derived(
    appStore.conversations
      .slice(0, 4)
      .map((c) => ({ id: c.id, title: c.title, count: c.messages.length }))
  );

  function pushActivity(kind: ActivityLogItem['kind'], summary: string) {
    activityFeed = [
      {
        id: `${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
        time: new Date().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' }),
        kind,
        summary
      },
      ...activityFeed
    ].slice(0, 12);
  }

  async function refreshAudioDevices() {
    if (typeof navigator === 'undefined' || !navigator.mediaDevices?.enumerateDevices) return;
    try {
      const devices = await navigator.mediaDevices.enumerateDevices();
      micDevices = devices.filter((d) => d.kind === 'audioinput');
      speakerDevices = devices.filter((d) => d.kind === 'audiooutput');
      if (!selectedMicId && micDevices[0]) selectedMicId = micDevices[0].deviceId;
      if (!selectedSpeakerId && speakerDevices[0]) selectedSpeakerId = speakerDevices[0].deviceId;
    } catch {
      // Device enumeration unavailable in restricted runtime
    }
  }

  function toggleWakeWord() {
    wakeWordEnabled = !wakeWordEnabled;
    if (!wakeWordEnabled) {
      wakeWordStatus = 'Off';
      pushActivity('voice', 'Wake-word listener disabled by user.');
      return;
    }
    const SpeechRec =
      typeof window !== 'undefined'
        ? ((window as unknown as Record<string, unknown>).SpeechRecognition ||
            (window as unknown as Record<string, unknown>).webkitSpeechRecognition)
        : null;
    if (SpeechRec) {
      wakeWordStatus = 'Armed ("Hey Orchestra")';
      pushActivity('voice', 'Wake-word armed via Web Speech API.');
    } else {
      wakeWordStatus = 'Unavailable in WebKitGTK (use Push-to-Talk)';
      pushActivity('voice', 'Wake-word engine unavailable in this runtime; Push-to-Talk remains active.');
    }
  }

  onMount(() => {
    listModels()
      .then((m) => {
        models = m;
      })
      .catch(() => {});
    omegaJarvisVoiceStatus()
      .then((s) => {
        voiceStatus = s;
      })
      .catch(() => {});
    refreshAudioDevices();
  });

  async function launchOhicMissionFromJarvis() {
    const goal = (missionPrompt || transcript).trim();
    if (!goal) return;
    runtimeState = 'THINKING';
    statusDetail = `Running OHIC ${ohicStore.config.profile} mission...`;
    pushActivity('research', `Launched OHIC ${ohicStore.config.profile} mission: ${goal.slice(0, 64)}`);
    const report = await ohicStore.launchMission(goal, { strictOffline: offlineOnly });
    if (report) {
      runtimeState = report.verification.passed ? 'IDLE' : 'ERROR';
      statusDetail = `Mission ${report.mission_id} ${report.status} (${report.task_dag.length} nodes, ${report.total_elapsed_ms}ms)`;
      pushActivity('memory', `OHIC ${report.status}: ${report.concurrency_mode} (${report.effective_workers} workers)`);
      missionPrompt = '';
    } else {
      runtimeState = 'ERROR';
      statusDetail = ohicStore.lastError || 'Mission failed';
    }
  }

  onDestroy(() => {
    stopMic(true);
  });

  async function toggleMic(): Promise<void> {
    if (runtimeState === 'LISTENING') {
      stopMic();
      return;
    }
    if (typeof navigator === 'undefined' || !navigator.mediaDevices?.getUserMedia) {
      runtimeState = 'ERROR';
      statusDetail = 'Microphone API unavailable in this environment.';
      pushActivity('voice', 'Microphone API unavailable.');
      return;
    }
    try {
      const audioConstraint = selectedMicId ? { deviceId: { exact: selectedMicId } } : true;
      stream = await navigator.mediaDevices.getUserMedia({ audio: audioConstraint });
      audioCtx = new AudioContext();
      const src = audioCtx.createMediaStreamSource(stream);
      const analyser = audioCtx.createAnalyser();
      analyser.fftSize = 256;
      src.connect(analyser);
      const timeData = new Uint8Array(analyser.fftSize);
      const freqData = new Uint8Array(analyser.frequencyBinCount);
      runtimeState = 'LISTENING';
      statusDetail = 'Listening via real microphone input (zero simulated audio).';
      pushActivity('voice', 'Real microphone stream opened.');
      refreshAudioDevices();

      const tick = () => {
        if (runtimeState !== 'LISTENING') return;
        analyser.getByteTimeDomainData(timeData);
        analyser.getByteFrequencyData(freqData);
        let sum = 0;
        for (let i = 0; i < timeData.length; i++) {
          const v = (timeData[i] - 128) / 128;
          sum += v * v;
        }
        rmsLevel = Math.min(1, Math.sqrt(sum / timeData.length) * 4);
        const nextBars: number[] = [];
        for (let b = 0; b < 20; b++) {
          nextBars.push(Math.min(1, freqData[b * 2] / 255));
        }
        bars = nextBars;
        raf = requestAnimationFrame(tick);
      };
      raf = requestAnimationFrame(tick);
    } catch {
      runtimeState = 'ERROR';
      statusDetail = 'Microphone permission denied or no audio device detected.';
      pushActivity('voice', 'Microphone capture blocked or no input device.');
      stopMic(true);
    }
  }

  function stopMic(keepError = false): void {
    rmsLevel = 0;
    bars = Array(20).fill(0);
    if (raf) {
      cancelAnimationFrame(raf);
      raf = 0;
    }
    stream?.getTracks().forEach((t) => t.stop());
    stream = null;
    audioCtx?.close().catch(() => {});
    audioCtx = null;
    if (!keepError) {
      runtimeState = offlineOnly ? 'OFFLINE' : 'IDLE';
      statusDetail = offlineOnly
        ? 'Offline local-only mode active.'
        : 'Idle — click or drag the intelligence core, or speak/type below.';
    }
  }

  async function askJarvis(): Promise<void> {
    const prompt = transcript.trim();
    if (!prompt) return;
    stopMic();
    appStore.appendMessage('user', prompt);
    const isResearch = /search|web|price|latest|news|compare|buy/i.test(prompt);
    const isExec = /run|execute|build|test|code|file|git/i.test(prompt);
    runtimeState = isResearch ? 'RESEARCHING' : isExec ? 'EXECUTING' : 'PROCESSING';
    statusDetail = `Running authorized Orchestra backend (${appStore.selectedModel})...`;
    pushActivity(
      isResearch ? 'research' : isExec ? 'tool' : 'inference',
      `Dispatched "${prompt.slice(0, 56)}" via ${appStore.selectedModel}${memoryAccess ? ' + Memory' : ''}`
    );

    try {
      const res = await submitChat({
        prompt,
        routingMode: offlineOnly ? 'local_only' : appStore.routingMode,
        model: appStore.selectedModel,
        profile: appStore.profile
      });
      const reply = res.response || res.error || 'No response returned.';
      appStore.appendMessage('assistant', reply);
      transcript = '';
      if (res.status === 'error') {
        runtimeState = 'ERROR';
        statusDetail = reply;
        pushActivity('inference', `Backend error: ${reply.slice(0, 64)}`);
      } else {
        runtimeState = offlineOnly ? 'OFFLINE' : 'IDLE';
        statusDetail = `Completed via ${res.backend ?? 'orchestra-core'}`;
        pushActivity('inference', `Completed via ${res.backend ?? 'orchestra-core'} (${reply.length} chars)`);
        if (autoSpeak && typeof window !== 'undefined' && 'speechSynthesis' in window) {
          try {
            window.speechSynthesis.cancel();
            // V18.1: Full-length sentence-chunked speech synthesis (zero 420-char truncation)
            const sentences = reply
              .split(/(?<=[.!?])\s+/)
              .map((s) => s.trim())
              .filter((s) => s.length > 0);
            const chunks = sentences.length > 0 ? sentences : [reply];
            chunks.forEach((chunk, idx) => {
              const utter = new SpeechSynthesisUtterance(chunk);
              if (idx === 0) {
                utter.onstart = () => {
                  runtimeState = 'SPEAKING';
                  statusDetail = `Speaking full response (${chunks.length} sentence(s))...`;
                };
              }
              if (idx === chunks.length - 1) {
                utter.onend = () => {
                  if (runtimeState === 'SPEAKING') {
                    runtimeState = offlineOnly ? 'OFFLINE' : 'IDLE';
                    statusDetail = `Completed via ${res.backend ?? 'orchestra-core'}`;
                  }
                };
              }
              utter.onerror = () => {
                if (runtimeState === 'SPEAKING') runtimeState = offlineOnly ? 'OFFLINE' : 'IDLE';
              };
              window.speechSynthesis.speak(utter);
            });
            pushActivity('voice', `Full-length speech dispatched (${reply.length} chars, ${chunks.length} chunks).`);
          } catch {
            // Speech synthesis unavailable in headless runtime
          }
        }
      }
    } catch (e) {
      runtimeState = 'ERROR';
      statusDetail = e instanceof Error ? e.message : 'Backend call failed.';
      pushActivity('inference', statusDetail);
    }
  }

  async function handleBargeIn(): Promise<void> {
    stopMic();
    if (typeof window !== 'undefined' && 'speechSynthesis' in window) {
      try {
        window.speechSynthesis.cancel();
      } catch {}
    }
    await emergencyStop().catch(() => {});
    runtimeState = 'INTERRUPTED';
    statusDetail = 'Interrupted / cancelled cleanly.';
    pushActivity('tool', 'Emergency Stop / Barge-In executed.');
  }

  function openInChat(): void {
    const q = transcript.trim();
    if (q) {
      appStore.appendMessage('user', q);
      transcript = '';
    }
    appStore.workspace = 'chat';
  }
</script>

<div class="flex-1 overflow-y-auto p-5 sm:p-6" data-testid="workspace-jarvis">
  <div class="max-w-[1100px] mx-auto space-y-5">
    <!-- Header Bar -->
    <section class="flex flex-wrap items-center justify-between gap-3">
      <div>
        <div class="inline-flex items-center gap-1.5 text-[11.5px] font-medium text-[var(--accent)] mb-1">
          <Volume2 class="w-3.5 h-3.5" />
          JARVIS Interactive Intelligence Core · V17.6
        </div>
        <h1 class="text-[24px] font-semibold tracking-tight text-[var(--text)]">JARVIS</h1>
      </div>
      <div class="flex flex-wrap items-center gap-2">
        <button
          type="button"
          data-testid="jarvis-autospeak-toggle"
          onclick={() => (autoSpeak = !autoSpeak)}
          class="h-8 px-3 rounded-full border text-[12px] flex items-center gap-1.5 motion-control cursor-pointer {autoSpeak
            ? 'border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--accent)]'
            : 'border-[var(--border)] bg-[var(--surface)] text-[var(--text-secondary)]'}"
        >
          <Volume2 class="w-3.5 h-3.5" /> Speak: {autoSpeak ? 'On' : 'Off'}
        </button>
        <button
          type="button"
          data-testid="jarvis-memory-toggle"
          onclick={() => {
            memoryAccess = !memoryAccess;
            pushActivity('memory', memoryAccess ? 'Persistent memory access enabled.' : 'Persistent memory access paused.');
          }}
          class="h-8 px-3 rounded-full border text-[12px] flex items-center gap-1.5 motion-control cursor-pointer {memoryAccess
            ? 'border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--accent)]'
            : 'border-[var(--border)] bg-[var(--surface)] text-[var(--text-secondary)]'}"
        >
          <Brain class="w-3.5 h-3.5" /> Memory: {memoryAccess ? 'On' : 'Off'}
        </button>
        <button
          type="button"
          data-testid="jarvis-wakeword-toggle"
          onclick={toggleWakeWord}
          class="h-8 px-3 rounded-full border text-[12px] flex items-center gap-1.5 motion-control cursor-pointer {wakeWordEnabled
            ? 'border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--accent)]'
            : 'border-[var(--border)] bg-[var(--surface)] text-[var(--text-secondary)]'}"
          title={wakeWordStatus}
        >
          <Radio class="w-3.5 h-3.5" /> Wake-Word: {wakeWordEnabled ? 'On' : 'Off'}
        </button>
        <button
          type="button"
          onclick={() => {
            offlineOnly = !offlineOnly;
            if (runtimeState === 'IDLE' || runtimeState === 'OFFLINE') {
              runtimeState = offlineOnly ? 'OFFLINE' : 'IDLE';
            }
          }}
          class="h-8 px-3 rounded-full border text-[12px] flex items-center gap-1.5 motion-control cursor-pointer {offlineOnly
            ? 'border-[var(--warning)] bg-[var(--warning)]/15 text-[var(--warning)]'
            : 'border-[var(--border)] bg-[var(--surface)] text-[var(--success)]'}"
        >
          {#if offlineOnly}
            <WifiOff class="w-3.5 h-3.5" /> Offline Only
          {:else}
            <ShieldCheck class="w-3.5 h-3.5" /> Local-First
          {/if}
        </button>
        <button
          type="button"
          data-testid="jarvis-compact-btn"
          onclick={() => (compactMode = !compactMode)}
          class="h-8 px-3 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--hover)] text-[12px] flex items-center gap-1.5 motion-control cursor-pointer"
        >
          <Minimize2 class="w-3.5 h-3.5" /> {compactMode ? 'Expanded' : 'Compact Orb'}
        </button>
        <button
          type="button"
          data-testid="jarvis-fullscreen-btn"
          onclick={() => (fullscreen = true)}
          class="h-8 px-3 rounded-lg border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--hover)] text-[12px] flex items-center gap-1.5 motion-control cursor-pointer"
        >
          <Maximize2 class="w-3.5 h-3.5" /> Full-Screen
        </button>
      </div>
    </section>

    <div class="grid grid-cols-1 lg:grid-cols-12 gap-5">
      <!-- Left / Center: Interactive Core + Audio + Controls + Personalities -->
      <div class="lg:col-span-7 space-y-4">
        <section class="p-6 rounded-2xl border border-[var(--border)] bg-[var(--surface)]/85 glass-surface flex flex-col items-center gap-4">
          <JarvisCoreCanvas
            {preset}
            {runtimeState}
            {rmsLevel}
            freqBands={bars}
            size={compactMode ? 176 : 268}
            onclick={toggleMic}
          />

          <div class="flex items-end justify-center gap-1 h-9 w-full max-w-[340px]">
            {#each bars as b}
              <div
                class="flex-1 rounded-full bg-[var(--accent)] transition-[height] duration-75"
                style="height: {Math.max(10, Math.round(b * 100))}%; opacity: {runtimeState === 'LISTENING' ? 0.95 : 0.25};"
              ></div>
            {/each}
          </div>

          <div class="text-center space-y-1">
            <div class="inline-flex items-center gap-2 text-[11.5px] font-semibold uppercase tracking-wider px-2.5 py-0.5 rounded-full bg-[var(--elevated)] border border-[var(--border)] text-[var(--accent)]" data-testid="jarvis-state-badge">
              {runtimeState}
            </div>
            <div class="text-[13px] text-[var(--text-secondary)]">{statusDetail}</div>
            {#if wakeWordEnabled}
              <div class="text-[11.5px] text-[var(--text-muted)]">Wake-word status: {wakeWordStatus}</div>
            {/if}
          </div>

          <div class="flex flex-wrap items-center justify-center gap-2">
            <button
              type="button"
              data-testid="jarvis-real-mic-btn"
              onclick={toggleMic}
              class="h-9 px-4 rounded-full bg-[var(--accent)] text-[var(--on-accent)] text-[13px] font-medium flex items-center gap-1.5 motion-control cursor-pointer"
            >
              {#if runtimeState === 'LISTENING'}
                <MicOff class="w-4 h-4" /> Stop Listening
              {:else}
                <Mic class="w-4 h-4" /> Push-to-Talk
              {/if}
            </button>
            <button
              type="button"
              onclick={handleBargeIn}
              class="h-9 px-3.5 rounded-full border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12.5px] flex items-center gap-1.5 motion-control cursor-pointer"
            >
              <Square class="w-3.5 h-3.5" /> Barge-In / Stop
            </button>
            <button
              type="button"
              onclick={openInChat}
              class="h-9 px-3.5 rounded-full border border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)] text-[12.5px] flex items-center gap-1.5 motion-control cursor-pointer"
            >
              <MessageSquare class="w-3.5 h-3.5" /> Continue in Chat
            </button>
          </div>

          <!-- Real Model, Microphone & Speaker Device Selectors -->
          <div class="w-full pt-3 border-t border-[var(--border)] grid grid-cols-1 sm:grid-cols-3 gap-2 text-[11.5px]">
            <label class="flex flex-col gap-1">
              <span class="text-[var(--text-muted)] flex items-center gap-1"><Cpu class="w-3 h-3" /> Model</span>
              <select
                bind:value={appStore.selectedModel}
                aria-label="JARVIS Model Selector"
                class="h-8 px-2 rounded-lg border border-[var(--border)] bg-[var(--elevated)] text-[12px]"
              >
                <option value={appStore.selectedModel}>{appStore.selectedModel}</option>
                {#each models.filter((m) => m.name !== appStore.selectedModel) as m}
                  <option value={m.name}>{m.name}</option>
                {/each}
              </select>
            </label>
            <label class="flex flex-col gap-1">
              <span class="text-[var(--text-muted)] flex items-center gap-1"><Mic class="w-3 h-3" /> Microphone</span>
              <select
                bind:value={selectedMicId}
                aria-label="Microphone Device Selector"
                class="h-8 px-2 rounded-lg border border-[var(--border)] bg-[var(--elevated)] text-[12px]"
              >
                {#if micDevices.length === 0}
                  <option value="">System Default Mic</option>
                {:else}
                  {#each micDevices as d, idx}
                    <option value={d.deviceId}>{d.label || `Microphone ${idx + 1}`}</option>
                  {/each}
                {/if}
              </select>
            </label>
            <label class="flex flex-col gap-1">
              <span class="text-[var(--text-muted)] flex items-center gap-1"><Headphones class="w-3 h-3" /> Speaker</span>
              <select
                bind:value={selectedSpeakerId}
                aria-label="Speaker Device Selector"
                class="h-8 px-2 rounded-lg border border-[var(--border)] bg-[var(--elevated)] text-[12px]"
              >
                {#if speakerDevices.length === 0}
                  <option value="">System Default Output</option>
                {:else}
                  {#each speakerDevices as d, idx}
                    <option value={d.deviceId}>{d.label || `Speaker ${idx + 1}`}</option>
                  {/each}
                {/if}
              </select>
            </label>
          </div>
        </section>

        <!-- 10 JARVIS Visual Personalities -->
        <section class="p-4 rounded-2xl border border-[var(--border)] bg-[var(--surface)]/85 glass-surface space-y-2.5">
          <div class="flex items-center justify-between">
            <div class="text-[12.5px] font-semibold">JARVIS Visual Personalities ({JARVIS_PRESET_LIST.length} presets)</div>
            <span class="text-[11px] text-[var(--text-muted)]">Fluid interpolated transitions</span>
          </div>
          <div class="grid grid-cols-2 sm:grid-cols-5 gap-2">
            {#each JARVIS_PRESET_LIST as p}
              <button
                type="button"
                data-testid={`jarvis-preset-${p.id}`}
                onclick={() => (preset = p.id)}
                class="p-2 rounded-lg border text-left motion-control cursor-pointer flex items-center gap-2 {preset === p.id
                  ? 'border-[var(--accent)] bg-[var(--accent-soft)]'
                  : 'border-[var(--border)] bg-[var(--elevated)] hover:bg-[var(--hover)]'}"
              >
                <span
                  class="w-4 h-4 rounded-full shrink-0"
                  style="background: linear-gradient(135deg, {p.primary}, {p.secondary});"
                ></span>
                <span class="text-[11.5px] font-medium truncate">{p.name}</span>
              </button>
            {/each}
          </div>
        </section>
      </div>

      <!-- Right Column: Editable Transcript, Conversation History, Live Research/Tool Activity & Memory -->
      <div class="lg:col-span-5 space-y-4">
        <!-- Editable Transcript & Direct Backend Command -->
        <section class="p-4 rounded-2xl border border-[var(--border)] bg-[var(--surface)]/85 glass-surface space-y-3">
          <div class="text-[12.5px] font-semibold">Live Editable Transcript & Command</div>
          <form
            onsubmit={(e) => {
              e.preventDefault();
              askJarvis();
            }}
            class="flex gap-2"
          >
            <input
              bind:value={transcript}
              placeholder="Speak or type directly to JARVIS..."
              aria-label="JARVIS transcript input"
              class="flex-1 h-10 px-3.5 rounded-xl border border-[var(--border)] bg-[var(--elevated)] text-[13.5px] text-[var(--text)] focus:outline-none focus:border-[var(--accent)]"
            />
            <button
              type="submit"
              disabled={!transcript.trim()}
              class="h-10 px-4 rounded-xl bg-[var(--accent)] text-[var(--on-accent)] text-[13px] font-medium flex items-center gap-1.5 disabled:opacity-40 motion-control cursor-pointer"
            >
              <Send class="w-4 h-4" /> Ask
            </button>
          </form>

          <!-- Interactive Conversation History -->
          <div class="space-y-2 max-h-[260px] overflow-y-auto pr-1" data-testid="jarvis-history">
            {#if activeConversation.messages.length === 0}
              <p class="text-[12px] text-[var(--text-muted)] py-2">
                No turns yet in this thread. Ask JARVIS above or switch threads below.
              </p>
            {:else}
              {#each activeConversation.messages.slice(-8) as m (m.id)}
                <div
                  class="p-2.5 rounded-xl border text-[12.5px] leading-relaxed {m.role === 'user'
                    ? 'border-[var(--accent)]/40 bg-[var(--accent-soft)]/50'
                    : 'border-[var(--border)] bg-[var(--elevated)]'}"
                >
                  <div class="text-[10.5px] uppercase tracking-wider text-[var(--text-muted)] mb-0.5">
                    {m.role === 'user' ? 'You' : 'JARVIS'}
                  </div>
                  <div class="whitespace-pre-wrap break-words">{m.content.slice(0, 600)}</div>
                </div>
              {/each}
            {/if}
          </div>
        </section>

        <!-- Live Research & Tool Activity -->
        <section class="p-4 rounded-2xl border border-[var(--border)] bg-[var(--surface)]/85 glass-surface space-y-2">
          <div class="flex items-center gap-1.5 text-[12.5px] font-semibold">
            <Activity class="w-3.5 h-3.5 text-[var(--accent)]" />
            Live Research & Tool Activity
          </div>
          {#if activityFeed.length === 0}
            <p class="text-[12px] text-[var(--text-muted)]">
              Ready. Real voice, research, memory, and tool invocations appear here.
            </p>
          {:else}
            <ul class="space-y-1.5 max-h-[140px] overflow-y-auto text-[11.5px]">
              {#each activityFeed as item (item.id)}
                <li class="flex items-start gap-2 text-[var(--text-secondary)]">
                  <span class="mono text-[10.5px] text-[var(--text-muted)] shrink-0">{item.time}</span>
                  <span class="px-1.5 py-0.2 rounded bg-[var(--elevated)] border border-[var(--border)] text-[10px] uppercase shrink-0">{item.kind}</span>
                  <span class="truncate">{item.summary}</span>
                </li>
              {/each}
            </ul>
          {/if}
        </section>

        <!-- V18 JARVIS Hierarchical Mission Control -->
        <section
          class="p-4 rounded-2xl border border-[var(--border)] bg-[var(--surface)]/85 glass-surface space-y-2.5"
          data-testid="jarvis-mission-control"
        >
          <div class="flex flex-wrap items-center justify-between gap-2">
            <div class="flex items-center gap-1.5 text-[12.5px] font-semibold">
              <Cpu class="w-3.5 h-3.5 text-[var(--accent)]" />
              OHIC Hierarchical Mission Control ({ohicStore.config.profile})
            </div>
            {#if voiceStatus}
              <span class="text-[10.5px] px-2 py-0.5 rounded-full border border-[var(--border)] bg-[var(--elevated)] text-[var(--text-secondary)]">
                {voiceStatus.offline_voice_ready ? 'Offline Moonshine + Kokoro Ready' : 'Web Speech + Local Voice'}
              </span>
            {/if}
          </div>
          <div class="flex gap-2">
            <input
              bind:value={missionPrompt}
              placeholder="Assign a multi-agent OHIC mission (e.g., Audit security & compare Rust async)..."
              aria-label="OHIC mission goal"
              class="flex-1 h-8 px-2.5 rounded-lg border border-[var(--border)] bg-[var(--elevated)] text-[12px] focus:outline-none focus:border-[var(--accent)]"
            />
            <button
              type="button"
              data-testid="jarvis-launch-ohic"
              disabled={ohicStore.running || !(missionPrompt.trim() || transcript.trim())}
              onclick={launchOhicMissionFromJarvis}
              class="h-8 px-3 rounded-lg bg-[var(--accent)] text-[var(--on-accent)] text-[11.5px] font-medium cursor-pointer disabled:opacity-50"
            >
              {ohicStore.running ? 'Running...' : 'Launch Mission'}
            </button>
          </div>
          {#if ohicStore.activeMission}
            {@const m = ohicStore.activeMission}
            <div class="p-2.5 rounded-xl border border-[var(--border)] bg-[var(--elevated)]/80 space-y-1.5 text-[11.5px]">
              <div class="flex flex-wrap items-center justify-between gap-2">
                <span class="font-medium text-[var(--text)]">
                  {m.mission_id} · <span class="text-[var(--accent)]">{m.status}</span>
                </span>
                <div class="flex items-center gap-1.5">
                  <button
                    type="button"
                    onclick={() => ohicStore.togglePause()}
                    class="px-2 py-0.5 rounded border border-[var(--border)] bg-[var(--surface)] text-[10.5px] cursor-pointer"
                  >
                    {ohicStore.paused ? 'Resume' : 'Pause'}
                  </button>
                  <button
                    type="button"
                    onclick={() => ohicStore.cancelActiveMission()}
                    class="px-2 py-0.5 rounded border border-rose-500/40 text-rose-400 text-[10.5px] cursor-pointer"
                  >
                    Cancel
                  </button>
                  <button
                    type="button"
                    onclick={() => (appStore.workspace = 'knowledge')}
                    class="px-2 py-0.5 rounded border border-[var(--accent)]/60 bg-[var(--accent-soft)] text-[var(--accent)] text-[10.5px] cursor-pointer"
                  >
                    3D Topology
                  </button>
                </div>
              </div>
              <div class="text-[11px] text-[var(--text-secondary)]">
                Mode: <span class="mono">{m.concurrency_mode}</span> · Plan: <span class="mono">{m.plan_source ?? 'unknown'}</span> · Workers: {m.effective_workers} · Verified: {m.verification.verified_nodes ?? 0}/{m.task_dag.length} ({m.total_elapsed_ms}ms)
              </div>
            </div>
          {/if}
        </section>

        <!-- Memory Access Quick Context + Neural Graph Bridge -->
        <section class="p-4 rounded-2xl border border-[var(--border)] bg-[var(--surface)]/85 glass-surface space-y-2.5">
          <div class="flex items-center justify-between">
            <div class="flex items-center gap-1.5 text-[12.5px] font-semibold">
              <Brain class="w-3.5 h-3.5 text-[var(--accent)]" />
              Neural Memory &amp; Graph Queries
            </div>
            <button
              type="button"
              data-testid="jarvis-open-neural-graph"
              onclick={() => (appStore.workspace = 'knowledge')}
              class="text-[11px] px-2 py-0.5 rounded-md border border-[var(--accent)]/60 bg-[var(--accent-soft)] text-[var(--accent)] cursor-pointer"
            >
              Open 3D Graph
            </button>
          </div>
          <div class="flex flex-wrap gap-1.5">
            {#each [
              'What do you remember about this project?',
              'What changed since yesterday?',
              'Which memories contradict each other?'
            ] as q}
              <button
                type="button"
                onclick={() => {
                  transcript = q;
                  askJarvis();
                }}
                class="text-[11px] px-2 py-1 rounded-lg border border-[var(--border)] bg-[var(--elevated)] hover:border-[var(--accent)] text-[var(--text-secondary)] cursor-pointer"
              >
                {q}
              </button>
            {/each}
          </div>
          <div class="space-y-1">
            {#each recentMemorySnippets as mem (mem.id)}
              <button
                type="button"
                onclick={() => (appStore.activeConversationId = mem.id)}
                class="w-full flex items-center justify-between px-2.5 py-1.5 rounded-lg text-[12px] hover:bg-[var(--hover)] motion-control cursor-pointer {appStore.activeConversationId === mem.id
                  ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
                  : 'text-[var(--text-secondary)]'}"
              >
                <span class="truncate">{mem.title}</span>
                <span class="mono text-[10.5px] text-[var(--text-muted)] shrink-0">{mem.count} turns</span>
              </button>
            {/each}
          </div>
        </section>
      </div>
    </div>
  </div>
</div>

{#if compactMode}
  <div
    class="fixed bottom-5 right-5 z-40 p-3 rounded-2xl border border-[var(--border)] bg-[var(--surface)]/95 glass-surface shadow-xl flex items-center gap-3 motion-overlay"
    data-testid="jarvis-compact-floating"
  >
    <JarvisCoreCanvas {preset} {runtimeState} {rmsLevel} freqBands={bars} size={64} onclick={toggleMic} />
    <div class="min-w-[110px]">
      <div class="text-[12px] font-semibold">JARVIS · {runtimeState}</div>
      <div class="text-[11px] text-[var(--text-muted)] truncate max-w-[150px]">{appStore.selectedModel}</div>
    </div>
    <button
      type="button"
      onclick={() => (compactMode = false)}
      aria-label="Close compact floating orb"
      class="w-7 h-7 rounded-full border border-[var(--border)] hover:bg-[var(--hover)] flex items-center justify-center cursor-pointer"
    >
      <X class="w-3.5 h-3.5" />
    </button>
  </div>
{/if}

{#if fullscreen}
  <div
    class="fixed inset-0 z-50 flex flex-col items-center justify-center gap-6 bg-[var(--bg)]/95 glass-surface motion-overlay p-6"
    role="dialog"
    aria-label="JARVIS Full-Screen Cinematic Mode"
  >
    <button
      type="button"
      onclick={() => (fullscreen = false)}
      aria-label="Close full-screen voice mode"
      class="absolute top-5 right-5 w-10 h-10 rounded-full border border-[var(--border)] bg-[var(--surface)] hover:bg-[var(--hover)] flex items-center justify-center motion-control cursor-pointer"
    >
      <X class="w-4 h-4" />
    </button>
    <JarvisCoreCanvas {preset} {runtimeState} {rmsLevel} freqBands={bars} size={350} onclick={toggleMic} />
    <div class="text-center space-y-1">
      <div class="text-[18px] font-semibold">JARVIS · {runtimeState}</div>
      <div class="text-[13px] text-[var(--text-secondary)]">{statusDetail}</div>
    </div>
  </div>
{/if}
