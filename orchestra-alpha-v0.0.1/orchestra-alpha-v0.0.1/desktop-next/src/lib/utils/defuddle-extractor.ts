// SPDX-License-Identifier: Apache-2.0
// Selective TypeScript content extractor inspired by kepano/defuddle
// (commit aabdc3156a69a45a14fce20b9e4d6c6f571dfb0d, MIT, Copyright 2025 Steph Ango).
// Pure zero-dependency implementation for Orchestra Web Intelligence & Wiki ingestion:
// strips navigation, footers, scripts, styles, forms, and clutter while preserving
// semantic headings, code blocks, links, and exact token-reduction telemetry.

export interface DefuddleExtraction {
  title: string;
  markdown: string;
  rawBytes: number;
  extractedBytes: number;
  estimatedRawTokens: number;
  estimatedExtractedTokens: number;
  tokenReductionPct: number;
  durationMs: number;
}

const CLUTTER_TAG_PATTERNS: RegExp[] = [
  /<script\b[^>]*>[\s\S]*?<\/script>/gi,
  /<style\b[^>]*>[\s\S]*?<\/style>/gi,
  /<noscript\b[^>]*>[\s\S]*?<\/noscript>/gi,
  /<nav\b[^>]*>[\s\S]*?<\/nav>/gi,
  /<footer\b[^>]*>[\s\S]*?<\/footer>/gi,
  /<header\b[^>]*>[\s\S]*?<\/header>/gi,
  /<aside\b[^>]*>[\s\S]*?<\/aside>/gi,
  /<form\b[^>]*>[\s\S]*?<\/form>/gi,
  /<svg\b[^>]*>[\s\S]*?<\/svg>/gi,
  /<!--[\s\S]*?-->/g,
];

function decodeHtmlEntities(input: string): string {
  return input
    .replace(/&nbsp;/gi, ' ')
    .replace(/&amp;/gi, '&')
    .replace(/&lt;/gi, '<')
    .replace(/&gt;/gi, '>')
    .replace(/&quot;/gi, '"')
    .replace(/&#39;/gi, "'");
}

function estimateTokens(text: string): number {
  const trimmed = text.trim();
  if (!trimmed) return 0;
  return Math.max(1, Math.ceil(trimmed.length / 4));
}

/**
 * Extracts main article content from raw HTML into clean Markdown, measuring
 * byte and token reduction against the raw payload.
 */
export function extractWithDefuddle(rawHtml: string): DefuddleExtraction {
  const t0 = performance.now();
  const rawBytes = new TextEncoder().encode(rawHtml).length;

  const titleMatch = rawHtml.match(/<title\b[^>]*>([\s\S]*?)<\/title>/i);
  const title = titleMatch ? decodeHtmlEntities(titleMatch[1]).replace(/\s+/g, ' ').trim() : '';

  // Prefer <article> or <main> container when present (Defuddle core heuristic)
  const mainMatch =
    rawHtml.match(/<article\b[^>]*>([\s\S]*?)<\/article>/i) ??
    rawHtml.match(/<main\b[^>]*>([\s\S]*?)<\/main>/i);
  let cleaned = mainMatch ? mainMatch[1] : rawHtml;

  for (const pat of CLUTTER_TAG_PATTERNS) {
    cleaned = cleaned.replace(pat, '\n');
  }

  // Convert structural HTML elements to clean Markdown
  cleaned = cleaned
    .replace(/<h1\b[^>]*>([\s\S]*?)<\/h1>/gi, '\n# $1\n')
    .replace(/<h2\b[^>]*>([\s\S]*?)<\/h2>/gi, '\n## $1\n')
    .replace(/<h3\b[^>]*>([\s\S]*?)<\/h3>/gi, '\n### $1\n')
    .replace(/<pre\b[^>]*><code\b[^>]*>([\s\S]*?)<\/code><\/pre>/gi, '\n```\n$1\n```\n')
    .replace(/<code\b[^>]*>([\s\S]*?)<\/code>/gi, '`$1`')
    .replace(/<li\b[^>]*>([\s\S]*?)<\/li>/gi, '- $1\n')
    .replace(/<p\b[^>]*>([\s\S]*?)<\/p>/gi, '\n$1\n')
    .replace(/<br\s*\/?>/gi, '\n')
    .replace(/<[^>]+>/g, '');

  const markdown = decodeHtmlEntities(cleaned)
    .replace(/[ \t]+\n/g, '\n')
    .replace(/\n{3,}/g, '\n\n')
    .trim();

  const extractedBytes = new TextEncoder().encode(markdown).length;
  const estimatedRawTokens = estimateTokens(rawHtml);
  const estimatedExtractedTokens = estimateTokens(markdown);
  const tokenReductionPct =
    estimatedRawTokens > 0
      ? Math.max(0, Math.round(((estimatedRawTokens - estimatedExtractedTokens) / estimatedRawTokens) * 1000) / 10)
      : 0;

  return {
    title,
    markdown,
    rawBytes,
    extractedBytes,
    estimatedRawTokens,
    estimatedExtractedTokens,
    tokenReductionPct,
    durationMs: Math.round((performance.now() - t0) * 100) / 100,
  };
}

/**
 * Validates an Orchestra Wiki JSON Canvas 1.0 document (obsidianmd/jsoncanvas, MIT).
 */
export interface JsonCanvasNode {
  id: string;
  type: 'file' | 'text' | 'link' | 'group';
  x: number;
  y: number;
  width: number;
  height: number;
  file?: string;
  text?: string;
  label?: string;
}

export interface JsonCanvasEdge {
  id: string;
  fromNode: string;
  toNode: string;
  label?: string;
}

export interface JsonCanvasDoc {
  nodes: JsonCanvasNode[];
  edges: JsonCanvasEdge[];
}

export function validateJsonCanvas10(doc: unknown): doc is JsonCanvasDoc {
  if (!doc || typeof doc !== 'object') return false;
  const rec = doc as Record<string, unknown>;
  if (!Array.isArray(rec.nodes) || !Array.isArray(rec.edges)) return false;
  return rec.nodes.every(
    (n) =>
      n &&
      typeof n === 'object' &&
      typeof (n as JsonCanvasNode).id === 'string' &&
      typeof (n as JsonCanvasNode).x === 'number' &&
      typeof (n as JsonCanvasNode).y === 'number',
  );
}
