import { describe, expect, it } from 'vitest';
import { renderSafeMarkdown } from '../src/lib/utils/sanitize';
import { DEFAULT_APPEARANCE, exportAppearanceJson, importAppearanceJson } from '../src/lib/utils/appearance';

describe('V17.2 KaTeX Math Rendering, XSS Safety & Multi-Stop Gradients', () => {
  it('renders inline and display LaTeX mathematics via KaTeX HTML output while blocking XSS', () => {
    const html = renderSafeMarkdown('Energy is $E = mc^2$ and:\n\n$$\\sum_{i=1}^{n} i = \\frac{n(n+1)}{2}$$\n\n<script>alert(1)</script>');
    expect(html).toContain('katex');
    expect(html).not.toContain('<script>');
    expect(html).not.toContain('alert(1)');
  });

  it('preserves multi-stop gradient stops and angle across export/import round-trip', () => {
    const cfg = {
      ...DEFAULT_APPEARANCE,
      backgroundMode: 'custom-gradient' as const,
      gradientAngle: 210,
      gradientStops: [
        { color: '#111827', pos: 0 },
        { color: '#7c3aed', pos: 45 },
        { color: '#06b6d4', pos: 100 }
      ]
    };
    const parsed = importAppearanceJson(exportAppearanceJson(cfg));
    expect(parsed?.backgroundMode).toBe('custom-gradient');
    expect(parsed?.gradientAngle).toBe(210);
    expect(parsed?.gradientStops.length).toBe(3);
  });
});
