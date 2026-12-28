import { describe, expect, it } from 'vitest';
import { article, spans } from './help';
import { daysBetween, mayShow, readMemory, tips, type TipMemory } from './tips';

const source = Object.entries(import.meta.glob(['/src/**/*.svelte', '!/src/**/*.test.ts'], { query: '?raw', import: 'default', eager: true }) as Record<string, string>)
  .map(([, s]) => s).join('\n');
const memory = (m: Partial<TipMemory> = {}): TipMemory => ({ on: true, seen: [], last: '', since: '2026-12-01', ...m });
const now = { today: '2026-12-28', setupFinished: true, showing: false };

describe('tips', () => {
  it('there are 24, each with its own id and an article to read', () => {
    expect(tips).toHaveLength(24);
    expect(new Set(tips.map((t) => t.id)).size).toBe(24);
    expect(tips.filter((t) => !article(t.article)).map((t) => t.id)).toEqual([]);
  });

  it.each(tips.map((t) => [t.id]))('%s has a moment when it shows', (id) => {
    expect(source).toMatch(new RegExp(`\\btip(After)?\\('${id}'`));
  });

  it('are short, and name only things on screen', () => {
    expect(tips.filter((t) => t.text.length > 170 || /—/.test(t.text)).map((t) => t.id)).toEqual([]);
    // Fill with CeeVee and Fill this page belong to the browser extension.
    const bold = tips.flatMap((t) => spans(t.text)).filter((s) => s.kind === 'bold').map((s) => s.text).filter((w) => !/^Fill /.test(w));
    expect(bold.filter((w) => !source.includes(w) && !['Profile', 'Network', 'Jobs', 'Backups', 'Undo'].includes(w))).toEqual([]);
  });

  it('show one a day, once each, after Setup, and not when turned off', () => {
    expect(mayShow('a', memory(), now)).toBe(true);
    expect(mayShow('a', memory({ on: false }), now)).toBe(false);
    expect(mayShow('a', memory({ seen: ['a'] }), now)).toBe(false);
    expect(mayShow('b', memory({ seen: ['a'], last: '2026-12-28' }), now)).toBe(false);
    expect(mayShow('b', memory({ seen: ['a'], last: '2026-12-27' }), now)).toBe(true);
    expect(mayShow('a', memory(), { ...now, setupFinished: false })).toBe(false);
    expect(mayShow('a', memory(), { ...now, showing: true })).toBe(false);
  });

  it('remember what was shown, and start fresh from anything unreadable', () => {
    const m = memory({ on: false, seen: ['a'], last: '2026-12-27' });
    expect(readMemory(JSON.stringify(m), '2026-12-28')).toEqual(m);
    for (const bad of [null, '', 'x', '3', '{}']) expect(readMemory(bad, '2026-12-28')).toEqual({ on: true, seen: [], last: '', since: '2026-12-28' });
    expect(daysBetween('2026-12-28', '2027-01-04')).toBe(7);
  });
});
