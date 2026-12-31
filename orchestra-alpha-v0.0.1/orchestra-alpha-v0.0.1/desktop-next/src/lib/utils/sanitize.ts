import DOMPurify from 'dompurify';
import katex from 'katex';
import { marked } from 'marked';
import type { Conversation, RoutingMode, ThemeMode } from '../types/orchestra';

export const DEFAULT_PROJECT_FOLDER = 'General';
export const OPERATIONAL_ROUTING_MODES: readonly RoutingMode[] = [
  'automatic',
  'local_only',
  'local_first'
];

export function isOperationalRoutingMode(mode: RoutingMode): boolean {
  return OPERATIONAL_ROUTING_MODES.includes(mode);
}

export function coerceOperationalRoutingMode(mode: RoutingMode): RoutingMode {
  return isOperationalRoutingMode(mode) ? mode : 'automatic';
}

export function sanitizeFolderName(name: string): string {
  const clean = name.trim().replace(/\s+/g, ' ').slice(0, 32);
  return clean || DEFAULT_PROJECT_FOLDER;
}

export interface ThemeDomTarget {
  classList?: {
    toggle: (token: string, force?: boolean) => void;
  };
  dataset?: Record<string, string | undefined>;
  style?: {
    colorScheme?: string;
  };
}

/**
 * Apply theme classes and `data-theme` attribute synchronously and immediately.
 * Deliberately avoids `document.startViewTransition` because WebKitGTK under Xvfb
 * can stall or defer the callback, leaving the DOM stuck in the previous theme.
 */
export function applyThemeToDocument(
  theme: ThemeMode,
  root: ThemeDomTarget | null = typeof document !== 'undefined' ? document.documentElement : null
): void {
  if (!root) return;
  root.classList?.toggle('dark', theme === 'dark');
  root.classList?.toggle('light', theme === 'light');
  if (root.dataset) {
    root.dataset.theme = theme;
  }
  if (root.style) {
    root.style.colorScheme = theme;
  }
}

export function filterConversations(
  conversations: readonly Conversation[],
  folderMap: Readonly<Record<string, string>>,
  query: string,
  folderFilter = 'ALL'
): Conversation[] {
  const q = query.trim().toLowerCase();
  return conversations.filter((conv) => {
    const folder = folderMap[conv.id] ?? DEFAULT_PROJECT_FOLDER;
    if (folderFilter !== 'ALL' && folder !== folderFilter) {
      return false;
    }
    if (!q) return true;
    if (conv.title.toLowerCase().includes(q)) return true;
    if (folder.toLowerCase().includes(q)) return true;
    return conv.messages.some((m) => m.content.toLowerCase().includes(q));
  });
}

export function groupConversationsByFolder(
  conversations: readonly Conversation[],
  folderMap: Readonly<Record<string, string>>
): Array<{ folder: string; items: Conversation[] }> {
  const groups = new Map<string, Conversation[]>();
  for (const conv of conversations) {
    const folder = folderMap[conv.id] ?? DEFAULT_PROJECT_FOLDER;
    const list = groups.get(folder) ?? [];
    list.push(conv);
    groups.set(folder, list);
  }
  const entries = Array.from(groups.entries()).sort(([a], [b]) => {
    if (a === DEFAULT_PROJECT_FOLDER) return -1;
    if (b === DEFAULT_PROJECT_FOLDER) return 1;
    return a.localeCompare(b);
  });
  return entries.map(([folder, items]) => ({ folder, items }));
}

export function editUserMessageInList(
  messages: Conversation['messages'],
  msgId: string,
  newContent: string
): Conversation['messages'] | null {
  const trimmed = newContent.trim();
  if (!trimmed) return null;
  const idx = messages.findIndex((m) => m.id === msgId && m.role === 'user');
  if (idx === -1) return null;
  const updatedUser = {
    ...messages[idx],
    content: trimmed,
    timestamp: new Date().toISOString()
  };
  return [...messages.slice(0, idx), updatedUser];
}

export function prepareRegenerateInList(
  messages: Conversation['messages'],
  assistantMsgId: string
): { prompt: string; truncatedMessages: Conversation['messages'] } | null {
  const idx = messages.findIndex((m) => m.id === assistantMsgId && m.role === 'assistant');
  if (idx === -1) return null;
  let userIdx = -1;
  for (let i = idx - 1; i >= 0; i -= 1) {
    if (messages[i].role === 'user') {
      userIdx = i;
      break;
    }
  }
  if (userIdx === -1) return null;
  return {
    prompt: messages[userIdx].content,
    truncatedMessages: messages.slice(0, idx)
  };
}

marked.setOptions({
  breaks: true,
  gfm: true
});

export const FORGE_MAX_WRITE_BYTES = 512 * 1024;

let purifyHookInstalled = false;

function ensurePurifyHook(): void {
  if (purifyHookInstalled || typeof window === 'undefined' || !DOMPurify?.isSupported) {
    return;
  }
  purifyHookInstalled = true;
  DOMPurify.addHook('afterSanitizeAttributes', (node) => {
    if ('tagName' in node && node.tagName === 'A') {
      const href = node.getAttribute('href') ?? '';
      if (/^\s*(?:javascript|vbscript|data):/i.test(href)) {
        node.removeAttribute('href');
      }
      if (node.getAttribute('target') === '_blank') {
        node.setAttribute('rel', 'noopener noreferrer');
      }
    }
    if ('hasAttribute' in node && typeof node.hasAttribute === 'function') {
      for (const attr of ['src', 'xlink:href', 'formaction']) {
        if (node.hasAttribute(attr)) {
          const val = node.getAttribute(attr) ?? '';
          if (/^\s*(?:javascript|vbscript|data:text\/html)/i.test(val)) {
            node.removeAttribute(attr);
          }
        }
      }
    }
  });
}

function fallbackSanitizeHtml(html: string): string {
  return html
    .replace(/<\s*(script|style|iframe|object|embed|form|svg|math|meta|link|base)\b[^>]*>[\s\S]*?<\s*\/\s*\1\s*>/gi, '')
    .replace(/<\s*(script|style|iframe|object|embed|form|input|textarea|button|select|svg|math|meta|link|base)\b[^>]*\/?>/gi, '')
    .replace(/\s+on[a-z]+\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>]+)/gi, '')
    .replace(/\s+style\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>]+)/gi, '')
    .replace(/(href|src)\s*=\s*(["'])\s*(?:javascript|vbscript|data):[\s\S]*?\2/gi, '$1="#"');
}

/**
 * Render Markdown to strictly sanitized HTML via DOMPurify.
 * Strips script/iframe/svg/form tags, event handlers, and unsafe URI schemes
 * so untrusted model or tool output can never execute code in the webview.
 */
export function renderSafeMarkdown(markdown: string): string {
  // Pre-render display ($$...$$) and inline ($...$) LaTeX math via MIT KaTeX (HTML-only output, zero <math> tag)
  let withMath = markdown;
  if (markdown.includes('$')) {
    withMath = withMath.replace(/\$\$([\s\S]+?)\$\$/g, (_m, expr: string) => {
      try {
        return `<div class="orch-math-display">${katex.renderToString(expr.trim(), { displayMode: true, output: 'html', throwOnError: false, strict: false })}</div>`;
      } catch {
        return expr;
      }
    });
    withMath = withMath.replace(/(?<!\$)\$([^\n$]{1,240}?)\$(?!\$)/g, (_m, expr: string) => {
      if (/^\d/.test(expr.trim()) && !/[\\^_{}=+\-*/]/.test(expr)) return `$${expr}$`;
      try {
        return katex.renderToString(expr.trim(), { displayMode: false, output: 'html', throwOnError: false, strict: false });
      } catch {
        return `$${expr}$`;
      }
    });
  }
  const rawHtml = marked.parse(withMath, { async: false }) as string;
  if (typeof window !== 'undefined' && DOMPurify?.isSupported) {
    ensurePurifyHook();
    return DOMPurify.sanitize(rawHtml, {
      USE_PROFILES: { html: true },
      ALLOW_UNKNOWN_PROTOCOLS: false,
      ALLOWED_URI_REGEXP: /^(?:(?:https?|mailto|tel):|[^a-z]|[a-z+.-]+(?:[^a-z+.\-:]|$))/i,
      FORBID_TAGS: [
        'script',
        'style',
        'iframe',
        'object',
        'embed',
        'form',
        'input',
        'textarea',
        'button',
        'select',
        'svg',
        'math',
        'meta',
        'link',
        'base'
      ],
      FORBID_ATTR: [
        'onerror',
        'onload',
        'onclick',
        'onmouseover',
        'onfocus',
        'onblur',
        'onchange',
        'onsubmit',
        'style',
        'srcdoc',
        'formaction'
      ]
    });
  }
  return fallbackSanitizeHtml(rawHtml);
}

/**
 * Sanitize a conversation ID/name into a safe filename stem.
 */
export function sanitizeConversationId(name: string): string {
  const clean = name
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9_-]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 48);
  return clean || 'default';
}

export type ForgePathValidation =
  | { ok: true; normalized: string }
  | { ok: false; reason: string };

/**
 * Defense-in-depth client-side validation for Forge file paths before
 * requesting Shield approval or invoking backend write/stage IPC.
 */
export function validateForgePath(relPath: string): ForgePathValidation {
  const trimmed = relPath.trim();
  if (!trimmed) {
    return { ok: false, reason: 'Path must not be empty.' };
  }
  if (trimmed.includes('\0') || trimmed.includes('\\')) {
    return { ok: false, reason: 'Invalid path separator or null byte.' };
  }
  if (trimmed.startsWith('/')) {
    return { ok: false, reason: 'Absolute paths are forbidden in Forge.' };
  }
  if (/%2e/i.test(trimmed) || /%2f/i.test(trimmed)) {
    return { ok: false, reason: 'Encoded traversal sequences are forbidden.' };
  }

  const segments = trimmed.split('/').filter((s) => s.length > 0);
  if (segments.length === 0) {
    return { ok: false, reason: 'Path must target a relative file.' };
  }
  for (const seg of segments) {
    if (seg === '.' || seg === '..') {
      return { ok: false, reason: 'Path traversal segments (.. or .) are forbidden.' };
    }
  }

  const normalized = segments.join('/');
  const lower = normalized.toLowerCase();
  const base = segments[segments.length - 1].toLowerCase();

  if (segments[0].toLowerCase() === '.git' || segments.some((s) => s.toLowerCase() === '.git')) {
    return { ok: false, reason: 'Modifying .git internals is forbidden.' };
  }
  if (segments.some((s) => s.toLowerCase() === '.ssh')) {
    return { ok: false, reason: 'Modifying .ssh files is forbidden.' };
  }
  if (base === '.env' || base.startsWith('.env.')) {
    return { ok: false, reason: 'Environment secret files (.env*) are blocked by Shield.' };
  }
  if (
    base.endsWith('.pem') ||
    base.endsWith('.key') ||
    base.includes('id_rsa') ||
    base.includes('id_ed25519')
  ) {
    return { ok: false, reason: 'Key/certificate material cannot be edited or staged via Forge.' };
  }
  if (
    lower === 'agents.md' ||
    lower.endsWith('/agents.md') ||
    lower === 'desktop/data/shield-audit.jsonl' ||
    base === 'shield-audit.jsonl'
  ) {
    return {
      ok: false,
      reason: 'Protected governance/audit file (AGENTS.md / shield-audit.jsonl) is strictly excluded.'
    };
  }

  return { ok: true, normalized };
}

/**
 * Compute lowercase SHA-256 hex digest using Web Crypto API.
 */
export async function computeSha256Hex(content: string): Promise<string> {
  if (!globalThis.crypto?.subtle) {
    throw new Error('Web Crypto subtle.digest is unavailable in this runtime.');
  }
  const bytes = new TextEncoder().encode(content);
  const digest = await globalThis.crypto.subtle.digest('SHA-256', bytes);
  return Array.from(new Uint8Array(digest))
    .map((b) => b.toString(16).padStart(2, '0'))
    .join('');
}
