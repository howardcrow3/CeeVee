// The help articles in docs/help must keep up with the app (see docs/help/README.md).
import { describe, expect, it } from 'vitest';
import coverage from '../../../../../docs/help/coverage.json';
import { articles as shown, forPage, forSettings, groups, parse, search, spans } from './help';
import { sections } from './nav';
import { settingsTabs } from './settings';

type Raw = Record<string, string>;
type Entry = { articles?: string[]; todo?: string; exempt?: string };

const files = import.meta.glob('../../../../../docs/help/*.md', { query: '?raw', import: 'default', eager: true }) as Raw;
const articles = Object.entries(files)
  .map(([path, text]) => ({ slug: path.split('/').pop()!.replace('.md', ''), text: text.replace(/\r\n/g, '\n') }))
  .filter((a) => a.slug !== 'README');
const slugs = new Set(articles.map((a) => a.slug));

const ui = import.meta.glob(['/src/**/*.svelte', '/src/lib/**/*.ts', '!/src/**/*.test.ts', '!/src/lib/bindings.ts'], { query: '?raw', import: 'default', eager: true }) as Raw;
const rust = import.meta.glob(['../../../src-tauri/src/tray.rs', '../../../src-tauri/src/lib.rs', '../../../../../crates/ceevee-profile/src/answers.rs'], { query: '?raw', import: 'default', eager: true }) as Raw;
const extension = import.meta.glob(['../../../../../extension/*.js', '../../../../../extension/*.html'], { query: '?raw', import: 'default', eager: true }) as Raw;

const plain = (s: string) => s.replace(/&amp;/g, '&').replace(/[’‘]/g, "'").replace(/[“”]/g, '"').replace(/\s+/g, ' ');
const app = plain([...Object.values(ui), ...Object.values(rust), ...Object.values(extension)].join('\n'));

const front = (text: string) =>
  Object.fromEntries((text.match(/^---\n([\s\S]*?)\n---\n/)?.[1] ?? '').split('\n').map((l) => [l.slice(0, l.indexOf(':')), l.slice(l.indexOf(':') + 1).trim()]));
const body = (text: string) => text.replace(/^---\n[\s\S]*?\n---\n/, '');

const problems = (check: (a: { slug: string; text: string }) => string[]) => articles.flatMap((a) => check(a).map((p) => `${a.slug}: ${p}`));

describe('help articles', () => {
  it('were found, with the app source to check them against', () => {
    expect(articles.length).toBeGreaterThan(30);
    expect(Object.keys(rust)).toHaveLength(3);
    expect(Object.keys(extension).length).toBeGreaterThan(3);
  });

  it('have a title, a summary, a group and a place in it', () => {
    expect(problems(({ text }) => ['title', 'summary', 'group'].filter((k) => !front(text)[k]).concat(/^\d+$/.test(front(text).order ?? '') ? [] : ['order']))).toEqual([]);
    const places = articles.map((a) => `${front(a.text).group} ${front(a.text).order}`);
    expect(places.filter((p, i) => places.indexOf(p) !== i)).toEqual([]);
  });

  it('only put words in bold that a person can see in the app', () => {
    const bold = problems(({ text }) => [...body(text).matchAll(/\*\*(.+?)\*\*/g)].map((m) => m[1]).filter((w) => !app.includes(plain(w).replace(/[.:]$/, ''))));
    expect(bold, 'Renamed or removed in the app? Update the article. Not from CeeVee? Use "quotes".').toEqual([]);
  });

  it('only link to articles that exist, or to secure pages', () => {
    const bad = problems(({ text }) => [...text.matchAll(/\]\(([^)]+)\)/g)].map((m) => m[1]).filter((l) => !(l.startsWith('https://') || (l.endsWith('.md') && slugs.has(l.slice(0, -3))))));
    expect(bad).toEqual([]);
  });

  it('keep to the house style', () => {
    expect(problems(({ text }) => (text.match(/—|\b(qwen|llama|gemma|mistral|gguf)\w*/gi) ?? []))).toEqual([]);
    expect(problems(({ text }) => (body(text).split(/\s+/).length > 700 ? ['over 700 words, split it'] : []))).toEqual([]);
  });
});

describe('help coverage', () => {
  const groups = coverage as Record<string, Record<string, Entry>>;
  const why = 'Add it to docs/help/coverage.json with its article. docs/help/README.md says how.';
  const routes = Object.keys(ui).filter((f) => /^\/src\/routes\/.*\+page\.svelte$/.test(f)).map((f) => f.replace('/src/routes', '').replace('/+page.svelte', '') || '/');
  const lib = Object.entries(rust).find(([f]) => f.endsWith('/lib.rs'))![1];
  const commands = lib.split('collect_commands![')[1].split(']')[0].split(',').map((c) => c.replace(/\s/g, '')).filter(Boolean);

  it('knows every page', () => {
    expect(Object.keys(groups.pages).sort(), why).toEqual(routes.sort());
    expect(sections.map((s) => s.href as string).filter((h) => !(h in groups.pages))).toEqual([]);
  });
  it('knows every Settings tab', () => {
    expect(Object.keys(groups.settings).sort(), why).toEqual(settingsTabs.map((t) => t.id as string).sort());
  });
  it('knows every app command', () => {
    expect(commands.length).toBeGreaterThan(100);
    expect(commands.filter((c) => !(c in groups.commands)), why).toEqual([]);
    expect(Object.keys(groups.commands).filter((c) => !commands.includes(c)), 'No longer in the app').toEqual([]);
  });
  it('points at real articles, or says why there is none', () => {
    const bad = Object.values(groups).flatMap((g) => Object.entries(g)).filter(([, e]) => !(e.articles?.length ? e.articles.every((s) => slugs.has(s)) : e.todo || e.exempt)).map(([k]) => k);
    expect(bad).toEqual([]);
  });
});

describe('the Help panel', () => {
  it('shows every article, in a group it knows, with no Markdown left over', () => {
    expect(shown.map((a) => a.slug).sort()).toEqual([...slugs].sort());
    expect(shown.filter((a) => !(groups as readonly string[]).includes(a.group)).map((a) => a.slug)).toEqual([]);
    const left = shown.filter((a) => /\*\*|\]\(|^#|\|/.test(JSON.stringify(a.blocks).replace(/"[a-z]+":/g, '')));
    expect(left.map((a) => a.slug)).toEqual([]);
    expect(shown.filter((a) => a.blocks.some((b) => b.kind === 'text' && b.spans.some((s) => s.text.includes('\n')))).map((a) => a.slug)).toEqual([]);
  });
  it('reads bold, italics, code, links and tables', () => {
    expect(spans('Press **Go**, see [this](x.md) or `~/a`.')).toEqual([
      { kind: 'text', text: 'Press ' }, { kind: 'bold', text: 'Go' }, { kind: 'text', text: ', see ' }, { kind: 'link', text: 'this', to: 'x.md' },
      { kind: 'text', text: ' or ' }, { kind: 'code', text: '~/a' }, { kind: 'text', text: '.' }
    ]);
    const a = parse('t', '---\r\ntitle: T: one\r\norder: 2\r\n---\r\n\r\n| A | B |\r\n|---|---|\r\n| 1 | *2* |\r\n');
    expect(a).toMatchObject({ title: 'T: one', order: 2, blocks: [{ kind: 'table', rows: [[[{ kind: 'text', text: '1' }], [{ kind: 'italic', text: '2' }]]] }] });
  });
  it('searches every word, best titles first', () => {
    expect(search('cover letter')[0].slug).toBe('cover-letter');
    expect(search('RESTORE backup')[0].slug).toBe('back-up');
    expect(search('zzz')).toEqual([]);
    expect(search('  ')).toEqual([]);
  });
  it('knows which article goes with a page and a Settings tab', () => {
    expect(forPage('/jobs/').map((a) => a.slug)).toEqual(forPage('/jobs').map((a) => a.slug));
    expect(forPage('/documents')[0].slug).toBe('how-resumes-work');
    expect(forPage('/nowhere')).toEqual([]);
    expect(forSettings('backups')[0].slug).toBe('back-up');
  });
});
