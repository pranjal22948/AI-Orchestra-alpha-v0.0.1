// SPDX-License-Identifier: Apache-2.0
import { describe, expect, it } from 'vitest';
import { extractWithDefuddle, validateJsonCanvas10 } from '../src/lib/utils/defuddle-extractor';

describe('Defuddle Web Intelligence Extractor & JSON Canvas 1.0', () => {
  it('strips navigation/scripts/styles and achieves substantial token reduction', () => {
    const sampleHtml = `<!doctype html>
      <html>
        <head>
          <title>Rust 1.89 Release Notes</title>
          <style>body { font-family: sans-serif; color: #111; } .nav { display: flex; }</style>
          <script>window.__analytics = { track: function() { return "noise".repeat(50); } };</script>
        </head>
        <body>
          <header><nav><a href="/">Home</a><a href="/docs">Docs</a><a href="/blog">Blog</a></nav></header>
          <aside><div class="ad">Subscribe to our newsletter for weekly updates and offers!</div></aside>
          <article>
            <h1>Rust 1.89 Highlights</h1>
            <p>Overflow checks can be enabled in release profiles via <code>overflow-checks = true</code>.</p>
            <h2>Key Benefits</h2>
            <ul>
              <li>Prevents silent integer wraparound in optimized builds</li>
              <li>Minimal binary size overhead</li>
            </ul>
          </article>
          <footer>Copyright 2026 Example Corp. All rights reserved. Privacy Policy. Terms of Service.</footer>
        </body>
      </html>`;

    const res = extractWithDefuddle(sampleHtml);
    expect(res.title).toBe('Rust 1.89 Release Notes');
    expect(res.markdown).toContain('# Rust 1.89 Highlights');
    expect(res.markdown).toContain('`overflow-checks = true`');
    expect(res.markdown).not.toContain('Subscribe to our newsletter');
    expect(res.markdown).not.toContain('__analytics');
    expect(res.markdown).not.toContain('Privacy Policy');
    expect(res.tokenReductionPct).toBeGreaterThan(55);
  });

  it('validates official JSON Canvas 1.0 schema', () => {
    const valid = {
      nodes: [
        { id: 'n1', type: 'file', file: 'concepts/wiki.md', x: 0, y: 0, width: 300, height: 140 },
        { id: 'n2', type: 'text', text: 'Backlink note', x: 360, y: 0, width: 300, height: 140 },
      ],
      edges: [{ id: 'e1', fromNode: 'n1', toNode: 'n2', label: 'wikilink' }],
    };
    expect(validateJsonCanvas10(valid)).toBe(true);
    expect(validateJsonCanvas10({ nodes: 'bad' })).toBe(false);
  });
});
