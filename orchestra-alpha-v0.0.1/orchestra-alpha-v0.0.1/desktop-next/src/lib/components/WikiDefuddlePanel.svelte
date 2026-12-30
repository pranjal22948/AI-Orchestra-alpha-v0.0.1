<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Orchestra Wiki, JSON Canvas 1.0 & Defuddle Web Intelligence Panel (Svelte 5, zero React). -->
<script lang="ts">
  import { extractWithDefuddle, validateJsonCanvas10, type JsonCanvasDoc } from '../utils/defuddle-extractor';

  const CATEGORIES = [
    'sources',
    'concepts',
    'technologies',
    'research',
    'engineering_decisions',
    'failures',
    'verified_solutions',
    'benchmarks',
    'agent_discoveries',
    'missions',
    'personal_knowledge',
  ] as const;

  let title = $state('Pixel 10 Offline Inference Baseline');
  let category = $state<(typeof CATEGORIES)[number]>('verified_solutions');
  let markdown = $state(
    'Verified offline ARM64 CPU inference on [[Pixel 10]] using [[Qwen2.5 CPU Fallback]] (`386 ms` total, `0` sockets).'
  );
  let rawHtml = $state(
    '<article><h1>Orchestra Wiki</h1><p>SQLite authoritative store with <code>FTS5</code> and JSON Canvas 1.0.</p></article><footer>Boilerplate footer noise</footer>'
  );

  let wikilinks = $derived.by(() => {
    const matches = [...markdown.matchAll(/\[\[([^\]|]+)(?:\|[^\]]+)?\]\]/g)];
    return [...new Set(matches.map((m) => m[1].trim()).filter(Boolean))];
  });

  let canvasPreview = $derived.by<JsonCanvasDoc>(() => {
    const slug = title.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'note';
    const nodes: JsonCanvasDoc['nodes'] = [
      { id: 'node-0', type: 'file', file: `${category}/${slug}.md`, x: 0, y: 0, width: 300, height: 140, label: title },
      ...wikilinks.map((link, idx) => ({
        id: `node-${idx + 1}`,
        type: 'text' as const,
        text: link,
        x: 360,
        y: idx * 170,
        width: 260,
        height: 110,
        label: link,
      })),
    ];
    const edges = wikilinks.map((_, idx) => ({
      id: `edge-${idx}`,
      fromNode: 'node-0',
      toNode: `node-${idx + 1}`,
      label: 'wikilink',
    }));
    return { nodes, edges };
  });

  let canvasValid = $derived(validateJsonCanvas10(canvasPreview));
  let defuddleResult = $derived(extractWithDefuddle(rawHtml));
</script>

<div class="grid grid-cols-1 lg:grid-cols-2 gap-4 p-4" data-testid="wiki-defuddle-panel">
  <section class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-3">
    <div class="flex items-center justify-between">
      <h2 class="text-[14px] font-semibold">Orchestra Wiki &amp; JSON Canvas 1.0</h2>
      <span class="mono text-[11px] px-2 py-0.5 rounded bg-[var(--elevated)] text-[var(--success)]">
        SQLite Authoritative · Canvas {canvasValid ? 'Valid 1.0' : 'Invalid'}
      </span>
    </div>
    <div class="grid grid-cols-2 gap-2">
      <input
        type="text"
        bind:value={title}
        aria-label="Wiki Page Title"
        class="px-2.5 py-1.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[12.5px]"
      />
      <select
        bind:value={category}
        aria-label="Wiki Category"
        class="px-2.5 py-1.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[12.5px] mono"
      >
        {#each CATEGORIES as cat}
          <option value={cat}>{cat}</option>
        {/each}
      </select>
    </div>
    <textarea
      bind:value={markdown}
      rows="4"
      aria-label="Wiki Markdown Body"
      class="w-full p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[12px]"
    ></textarea>
    <div class="flex flex-wrap gap-1.5 text-[11px] mono">
      <span class="text-[var(--text-muted)]">Wikilinks ({wikilinks.length}):</span>
      {#each wikilinks as link}
        <span class="px-2 py-0.5 rounded bg-[var(--accent-soft)] text-[var(--accent)]">[[{link}]]</span>
      {/each}
    </div>
    <pre class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[10.5px] overflow-x-auto max-h-40">{JSON.stringify(canvasPreview, null, 2)}</pre>
  </section>

  <section class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-3">
    <div class="flex items-center justify-between">
      <h2 class="text-[14px] font-semibold">Defuddle Web Intelligence Extractor</h2>
      <span class="mono text-[11px] px-2 py-0.5 rounded bg-[var(--elevated)] text-[var(--accent)]">
        -{defuddleResult.tokenReductionPct}% tokens ({defuddleResult.durationMs} ms)
      </span>
    </div>
    <textarea
      bind:value={rawHtml}
      rows="4"
      aria-label="Raw HTML Input"
      class="w-full p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[11.5px]"
    ></textarea>
    <div class="grid grid-cols-3 gap-2 mono text-[11px] text-[var(--text-secondary)]">
      <div>raw: <span class="text-[var(--text)]">{defuddleResult.rawBytes} B</span></div>
      <div>clean: <span class="text-[var(--text)]">{defuddleResult.extractedBytes} B</span></div>
      <div>tokens: <span class="text-[var(--text)]">{defuddleResult.estimatedRawTokens} → {defuddleResult.estimatedExtractedTokens}</span></div>
    </div>
    <pre class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[11.5px] whitespace-pre-wrap max-h-44 overflow-y-auto">{defuddleResult.markdown}</pre>
  </section>
</div>
