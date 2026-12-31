import { describe, expect, it } from 'vitest';
import {
  applyThemeToDocument,
  coerceOperationalRoutingMode,
  computeSha256Hex,
  editUserMessageInList,
  filterConversations,
  groupConversationsByFolder,
  isOperationalRoutingMode,
  prepareRegenerateInList,
  renderSafeMarkdown,
  sanitizeConversationId,
  sanitizeFolderName,
  validateForgePath
} from '../src/lib/utils/sanitize';
import {
  BoundedRingBuffer,
  classifyRendererString,
  summarizeFrameSamples
} from '../src/lib/utils/frame-probe';
import type { Conversation } from '../src/lib/types/orchestra';

describe('M4 sanitization & markdown hardening', () => {
  it('strips scripts, event handlers, svg/iframe, and unsafe URIs from markdown', () => {
    const dirty = [
      '# Safe Heading',
      '<script>alert(1)</script>',
      '<iframe src="https://evil.test"></iframe>',
      '<svg onload="alert(2)"><circle /></svg>',
      '<img src="x" onerror="alert(3)" />',
      '[click](javascript:alert(4))',
      '[data](data:text/html,<script>alert(5)</script>)'
    ].join('\n\n');

    const safe = renderSafeMarkdown(dirty);
    expect(safe).toContain('Safe Heading');
    expect(safe.toLowerCase()).not.toContain('<script');
    expect(safe.toLowerCase()).not.toContain('<iframe');
    expect(safe.toLowerCase()).not.toContain('<svg');
    expect(safe.toLowerCase()).not.toContain('onerror');
    expect(safe.toLowerCase()).not.toContain('onload');
    expect(safe.toLowerCase()).not.toContain('javascript:');
    expect(safe.toLowerCase()).not.toContain('data:text/html');
  });

  it('normalizes conversation IDs and folder names safely', () => {
    expect(sanitizeConversationId('../../../etc/shadow')).toBe('etc-shadow');
    expect(sanitizeConversationId('Sprint 4 — Chat')).toBe('sprint-4-chat');
    expect(sanitizeFolderName('   ')).toBe('General');
    expect(sanitizeFolderName('  Core   Systems  ')).toBe('Core Systems');
  });
});

describe('M4 Forge path validation & Web Crypto SHA-256 digest', () => {
  it('accepts safe relative workspace paths and normalizes slashes', () => {
    expect(validateForgePath('desktop-next/src/App.svelte')).toEqual({
      ok: true,
      normalized: 'desktop-next/src/App.svelte'
    });
    expect(validateForgePath('rust-core/src/main.rs')).toEqual({
      ok: true,
      normalized: 'rust-core/src/main.rs'
    });
  });

  it('rejects traversal, protected governance/audit files, and secret files', () => {
    const blocked = [
      '',
      '/etc/passwd',
      '../outside.txt',
      'a/../../etc/passwd',
      'foo%2e%2e/bar.txt',
      'foo\\bar.txt',
      '.git/config',
      'sub/.git/HEAD',
      '.ssh/authorized_keys',
      '.env',
      '.env.production',
      'certs/dev.pem',
      'keys/id_rsa',
      'AGENTS.md',
      '../../AGENTS.md',
      'desktop/data/shield-audit.jsonl',
      'shield-audit.jsonl'
    ];
    for (const p of blocked) {
      const res = validateForgePath(p);
      expect(res.ok, `expected "${p}" to be rejected`).toBe(false);
    }
  });

  it('computes exact lowercase SHA-256 hex digest via crypto.subtle', async () => {
    const digest = await computeSha256Hex('hello world');
    expect(digest).toBe('b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9');
  });
});

describe('M4 Chat project folders, search, edit/resend, regenerate & routing', () => {
  it('filters and groups conversations by project folder and message text', () => {
    const convs: Conversation[] = [
      {
        id: 'c1',
        title: 'Kernel Review',
        updatedAt: '2026-12-25T10:00:00Z',
        messages: [{ id: 'm1', role: 'user', content: 'Check /proc/stat CPU delta', timestamp: '2026-12-25T10:00:00Z' }]
      },
      {
        id: 'c2',
        title: 'General Note',
        updatedAt: '2026-12-25T10:01:00Z',
        messages: [{ id: 'm2', role: 'user', content: 'Compute 42 * 13', timestamp: '2026-12-25T10:01:00Z' }]
      }
    ];
    const folderMap = { c1: 'Systems', c2: 'General' };

    expect(filterConversations(convs, folderMap, 'proc/stat', 'ALL').map((c) => c.id)).toEqual(['c1']);
    expect(filterConversations(convs, folderMap, '', 'Systems').map((c) => c.id)).toEqual(['c1']);

    const grouped = groupConversationsByFolder(convs, folderMap);
    expect(grouped.map((g) => g.folder)).toEqual(['General', 'Systems']);
    expect(grouped[0].items.map((c) => c.id)).toEqual(['c2']);
    expect(grouped[1].items.map((c) => c.id)).toEqual(['c1']);
  });

  it('supports edit-and-resend, assistant regenerate, and operational-only routing', () => {
    const messages: Conversation['messages'] = [
      { id: 'u1', role: 'user', content: 'Compute 2 * 3', timestamp: 't1' },
      { id: 'a1', role: 'assistant', content: '6', timestamp: 't2' },
      { id: 'u2', role: 'user', content: 'Compute 4 * 5', timestamp: 't3' },
      { id: 'a2', role: 'assistant', content: '20', timestamp: 't4' }
    ];

    const regen = prepareRegenerateInList(messages, 'a2');
    expect(regen?.prompt).toBe('Compute 4 * 5');
    expect(regen?.truncatedMessages.map((m) => m.id)).toEqual(['u1', 'a1', 'u2']);

    const edited = editUserMessageInList(messages, 'u1', 'Compute 6 * 7');
    expect(edited).not.toBeNull();
    expect(edited).toHaveLength(1);
    expect(edited?.[0].content).toBe('Compute 6 * 7');

    expect(isOperationalRoutingMode('automatic')).toBe(true);
    expect(isOperationalRoutingMode('local_only')).toBe(true);
    expect(isOperationalRoutingMode('local_first')).toBe(true);
    expect(isOperationalRoutingMode('cloud_only')).toBe(false);
    expect(coerceOperationalRoutingMode('cloud_only')).toBe('automatic');
    expect(coerceOperationalRoutingMode('cloud_supervised')).toBe('automatic');
    expect(coerceOperationalRoutingMode('local_only')).toBe('local_only');
  });
});

describe('M4 synchronous theme toggle (WebKitGTK / no startViewTransition stall)', () => {
  it('updates dark/light classes and data-theme immediately', () => {
    const classes = new Set<string>(['dark']);
    const mockRoot = {
      classList: {
        toggle(token: string, force?: boolean) {
          if (force === true) classes.add(token);
          else if (force === false) classes.delete(token);
          else if (classes.has(token)) classes.delete(token);
          else classes.add(token);
        }
      },
      dataset: {} as Record<string, string | undefined>,
      style: { colorScheme: 'dark' }
    };

    applyThemeToDocument('light', mockRoot);
    expect(classes.has('light')).toBe(true);
    expect(classes.has('dark')).toBe(false);
    expect(mockRoot.dataset.theme).toBe('light');
    expect(mockRoot.style.colorScheme).toBe('light');

    applyThemeToDocument('dark', mockRoot);
    expect(classes.has('dark')).toBe(true);
    expect(classes.has('light')).toBe(false);
    expect(mockRoot.dataset.theme).toBe('dark');
    expect(mockRoot.style.colorScheme).toBe('dark');
  });
});

describe('M4 Observatory bounded ring buffer & frame-probe metrics', () => {
  it('caps ring buffer strictly at capacity with FIFO eviction', () => {
    const ring = new BoundedRingBuffer<number>(3);
    ring.push(10);
    ring.push(20);
    ring.push(30);
    ring.push(40);
    expect(ring.length).toBe(3);
    expect(ring.items()).toEqual([20, 30, 40]);
    expect(ring.tail(2)).toEqual([30, 40]);
    ring.clear();
    expect(ring.length).toBe(0);
  });

  it('distinguishes Xvfb software proxy renderers from hardware presentation', () => {
    const sw = classifyRendererString('llvmpipe (LLVM 17.0.6, 256 bits)');
    expect(sw.mode).toBe('software_proxy');
    expect(sw.note).toContain('Xvfb');

    const hw = classifyRendererString('Mesa Intel(R) Iris(R) Xe Graphics');
    expect(hw.mode).toBe('native_hardware_or_unknown');

    const summary = summarizeFrameSamples([16.2, 16.5, 16.7, 33.6], 60);
    expect(summary.median).toBe(16.5);
    expect(summary.p95).toBe(33.6);
    expect(summary.estimatedMissed).toBe(1);
  });
});
