// Design 2.0 (turtlebox-ui docs/DATA-ENTRY.md): forms keep what you type, so no button says "Save".
import { describe, expect, it } from 'vitest';

const sources = import.meta.glob('/src/{routes,lib/components}/**/*.svelte', { query: '?raw', import: 'default', eager: true }) as Record<string, string>;

describe('no Save buttons', () => {
  it('no button is labelled Save', () => {
    const bad: string[] = [];
    for (const [f, s] of Object.entries(sources)) {
      for (const m of s.matchAll(/<button[^>]*>\s*Save\b[^<{]*<\/button>/g)) bad.push(`${f}: ${m[0]}`);
    }
    expect(Object.keys(sources).length).toBeGreaterThan(20);
    expect(bad).toEqual([]);
  });
});
