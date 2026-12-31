<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Orchestra Wiki (Authoritative SQLite via Tauri IPC), JSON Canvas 1.0 & Defuddle Extractor (Svelte 5). -->
<script lang="ts">
  import { omegaWikiCanvas, omegaWikiSearch, omegaWikiUpsert } from '../services/backend';
  import { extractWithDefuddle } from '../utils/defuddle-extractor';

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

  let title = $state('');
  let category = $state<(typeof CATEGORIES)[number]>('verified_solutions');
  let markdown = $state('');
  let citationUri = $state('');
  let citationPassage = $state('');
  let searchQuery = $state('');

  let wikiResult = $state<Record<string, unknown> | null>(null);
  let wikiError = $state<string | null>(null);
  let wikiBusy = $state(false);

  let rawHtml = $state(
    '<article><h1>Sample Article</h1><p>Paste HTML here to measure Defuddle token reduction.</p></article><footer>Nav/Footer noise</footer>'
  );
  let defuddleResult = $derived(extractWithDefuddle(rawHtml));

  async function saveToSqliteWiki() {
    if (!title.trim() || !markdown.trim()) {
      wikiError = 'Title and Markdown body are required.';
      return;
    }
    wikiBusy = true;
    wikiError = null;
    try {
      wikiResult = await omegaWikiUpsert(title, category, markdown, citationUri, citationPassage);
    } catch (e) {
      wikiError = String(e);
    } finally {
      wikiBusy = false;
    }
  }

  async function searchSqliteWiki() {
    if (!searchQuery.trim()) return;
    wikiBusy = true;
    wikiError = null;
    try {
      wikiResult = await omegaWikiSearch(searchQuery);
    } catch (e) {
      wikiError = String(e);
    } finally {
      wikiBusy = false;
    }
  }

  async function loadJsonCanvas() {
    wikiBusy = true;
    wikiError = null;
    try {
      wikiResult = await omegaWikiCanvas();
    } catch (e) {
      wikiError = String(e);
    } finally {
      wikiBusy = false;
    }
  }
</script>

<div class="grid grid-cols-1 lg:grid-cols-2 gap-4 p-4" data-testid="wiki-defuddle-panel">
  <section class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-2.5">
    <div class="flex items-center justify-between">
      <h2 class="text-[14px] font-semibold">Orchestra Wiki (Live SQLite FTS5 + JSON Canvas 1.0)</h2>
      <button type="button" disabled={wikiBusy} onclick={loadJsonCanvas} class="px-2.5 py-1 rounded border border-[var(--border)] bg-[var(--bg)] mono text-[11px] cursor-pointer">
        Export Canvas 1.0
      </button>
    </div>
    <div class="grid grid-cols-2 gap-2">
      <input type="text" bind:value={title} placeholder="Page title" class="px-2.5 py-1.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[12px]" />
      <select bind:value={category} class="px-2.5 py-1.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[12px] mono">
        {#each CATEGORIES as cat}
          <option value={cat}>{cat}</option>
        {/each}
      </select>
    </div>
    <textarea bind:value={markdown} rows="3" placeholder="Markdown body (supports [[wikilinks]]; scanned by YARA-X in Rust)" class="w-full p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[12px]"></textarea>
    <div class="grid grid-cols-2 gap-2">
      <input type="text" bind:value={citationUri} placeholder="Citation URI (optional)" class="px-2.5 py-1 rounded border border-[var(--border)] bg-[var(--bg)] mono text-[11px]" />
      <input type="text" bind:value={citationPassage} placeholder="Supporting passage (>=12 chars; web URL -> reported_claim, verifier:// or local-test:// -> verified)" class="px-2.5 py-1 rounded border border-[var(--border)] bg-[var(--bg)] mono text-[11px]" />
    </div>
    <div class="flex flex-wrap items-center gap-2">
      <button type="button" disabled={wikiBusy} onclick={saveToSqliteWiki} class="px-3 py-1 rounded-lg bg-[var(--accent)] text-white text-[12px] cursor-pointer">
        {wikiBusy ? 'Saving...' : 'Compile & Consolidate to SQLite'}
      </button>
      <input type="text" bind:value={searchQuery} placeholder="FTS5 search query..." class="flex-1 min-w-[140px] px-2.5 py-1 rounded border border-[var(--border)] bg-[var(--bg)] mono text-[11.5px]" />
      <button type="button" disabled={wikiBusy} onclick={searchSqliteWiki} class="px-2.5 py-1 rounded-lg border border-[var(--border)] bg-[var(--bg)] text-[12px] cursor-pointer">
        Search FTS5
      </button>
    </div>
    {#if wikiError}
      <div class="p-2 rounded border border-[var(--border)] bg-[var(--bg)] mono text-[11px] text-[var(--warning)]">{wikiError}</div>
    {/if}
    {#if wikiResult}
      <pre class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[10.5px] overflow-x-auto max-h-48">{JSON.stringify(wikiResult, null, 2)}</pre>
    {/if}
  </section>

  <section class="p-4 rounded-xl border border-[var(--border)] bg-[var(--surface)] space-y-2.5">
    <div class="flex items-center justify-between">
      <h2 class="text-[14px] font-semibold">Defuddle Web Intelligence Extractor</h2>
      <span class="mono text-[11px] px-2 py-0.5 rounded bg-[var(--elevated)] text-[var(--accent)]">
        -{defuddleResult.tokenReductionPct}% tokens ({defuddleResult.durationMs} ms)
      </span>
    </div>
    <textarea bind:value={rawHtml} rows="4" aria-label="Raw HTML Input" class="w-full p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[11.5px]"></textarea>
    <div class="grid grid-cols-3 gap-2 mono text-[11px] text-[var(--text-secondary)]">
      <div>raw: <span class="text-[var(--text)]">{defuddleResult.rawBytes} B</span></div>
      <div>clean: <span class="text-[var(--text)]">{defuddleResult.extractedBytes} B</span></div>
      <div>tokens: <span class="text-[var(--text)]">{defuddleResult.estimatedRawTokens} → {defuddleResult.estimatedExtractedTokens}</span></div>
    </div>
    <pre class="p-2.5 rounded-lg border border-[var(--border)] bg-[var(--bg)] mono text-[11.5px] whitespace-pre-wrap max-h-44 overflow-y-auto">{defuddleResult.markdown}</pre>
  </section>
</div>
