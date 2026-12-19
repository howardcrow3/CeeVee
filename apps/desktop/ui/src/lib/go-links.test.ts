// Design 2.0: an action named in an empty state or hint is a link (turtlebox-ui "go-links").
import { describe, expect, it } from 'vitest';
import { unlinkedActions } from './turtlebox/tb-go.js';

const sources = import.meta.glob('/src/routes/**/+page.svelte', { query: '?raw', import: 'default', eager: true }) as Record<string, string>;

describe('empty-state actions are links', () => {
  it('names no action that is not a link', () => {
    const phrases = [/Press Add application/i, /Choose New job type/i];
    const found = Object.entries(sources).flatMap(([f, s]) => unlinkedActions(s, phrases).map((x) => `${f}: ${x}`));
    expect(found).toEqual([]);
  });
});
