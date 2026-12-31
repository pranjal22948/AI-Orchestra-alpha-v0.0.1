// SPDX-License-Identifier: Apache-2.0
/// <reference types="vite/client" />
import { compileModule } from 'svelte/compiler';
import { transformWithEsbuild } from 'vite';
import { describe, expect, it } from 'vitest';
import forgeStoreSource from '../src/lib/stores/forge.svelte.ts?raw';
import { createForgeController } from '../src/lib/utils/forge-controller';

describe('Forge Svelte 5 store reactivity (forge.svelte.ts)', () => {
  it('tracks reactive $state signals (buffers, activeFile) in isTabDirty and getActiveDiff', async () => {
    const transformed = await transformWithEsbuild(forgeStoreSource, 'forge.svelte.ts', {
      loader: 'ts'
    });
    const compiled = compileModule(transformed.code, {
      filename: 'forge.svelte.js',
      generate: 'client'
    });

    const js = compiled.js.code;

    // Compiled Svelte 5 client code must not delegate isTabDirty / getActiveDiff to controller
    expect(js).not.toContain('controller.isTabDirty(');
    expect(js).not.toContain('controller.getActiveDiff(');

    // Must read the reactive $state signals via $.get(buffers) and $.get(activeFile)
    const isTabDirtyBlock = js.match(/isTabDirty\s*\([^)]*\)\s*\{[\s\S]*?\n\s*\},/);
    expect(isTabDirtyBlock, 'isTabDirty method should exist in compiled output').not.toBeNull();
    expect(isTabDirtyBlock![0]).toMatch(/\$\.get\(\s*buffers\s*\)/);

    const getActiveDiffBlock = js.match(/getActiveDiff\s*\([^)]*\)\s*\{[\s\S]*?\n\s*\},/);
    expect(getActiveDiffBlock, 'getActiveDiff method should exist in compiled output').not.toBeNull();
    expect(getActiveDiffBlock![0]).toMatch(/\$\.get\(\s*buffers\s*\)/);
    expect(getActiveDiffBlock![0]).toMatch(/\$\.get\(\s*activeFile\s*\)/);
    expect(getActiveDiffBlock![0]).toContain('computeInMemoryDiff(');
  });

  it('keeps forgeStore reactive state updates consistent with controller state', () => {
    const memory = new Map<string, string>();
    const ctrl = createForgeController({
      storage: {
        getItem: (k) => memory.get(k) ?? null,
        setItem: (k, v) => void memory.set(k, v),
        removeItem: (k) => void memory.delete(k)
      }
    });

    const path = 'src/demo.ts';
    ctrl.openTab(path);
    ctrl.setBufferLoaded(path, { content: 'line1\nline2' });
    expect(ctrl.isTabDirty(path)).toBe(false);
    expect(ctrl.getActiveDiff(3)?.hasChanges).toBe(false);

    ctrl.updateDraft('line1\nline2-edited', path);
    expect(ctrl.isTabDirty(path)).toBe(true);
    expect(ctrl.getActiveDiff(3)?.hasChanges).toBe(true);

    ctrl.markBufferSaved(path, 'line1\nline2-edited', 'abc123');
    expect(ctrl.isTabDirty(path)).toBe(false);
    expect(ctrl.getActiveDiff(3)?.hasChanges).toBe(false);
  });
});
