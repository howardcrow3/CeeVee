/**
 * The help articles in docs/help, for the Help panel. The same files make ceevee.jobs/help, whose
 * small Markdown format (docs/help/README.md) is read here into plain data, so nothing is ever
 * put on screen as raw HTML.
 */
import coverage from '../../../../../docs/help/coverage.json';

export type Span = { kind: 'text' | 'bold' | 'italic' | 'code'; text: string } | { kind: 'link'; text: string; to: string };
export type Block =
  | { kind: 'heading'; spans: Span[] }
  | { kind: 'text'; spans: Span[] }
  | { kind: 'steps'; items: Span[][] }
  | { kind: 'bullets'; items: Span[][] }
  | { kind: 'table'; head: Span[][]; rows: Span[][][] };
export type Article = { slug: string; title: string; summary: string; group: string; order: number; /** Other words people use for it. */ asked: string; blocks: Block[]; words: string };

/** The groups, in reading order. */
export const groups = ['Get started', 'Profile and documents', 'Find jobs', 'Apply', 'Track', 'Your network', 'Chat and AI', 'License and your data', 'Job search guides', 'Fix a problem'] as const;

export function spans(line: string): Span[] {
  const out: Span[] = [];
  let last = 0;
  for (const m of line.matchAll(/`([^`]+)`|\[([^\]]+)\]\(([^)]+)\)|\*\*(.+?)\*\*|\*(.+?)\*/g)) {
    if (m.index > last) out.push({ kind: 'text', text: line.slice(last, m.index) });
    if (m[1] !== undefined) out.push({ kind: 'code', text: m[1] });
    else if (m[2] !== undefined) out.push({ kind: 'link', text: m[2].replace(/\*\*/g, ''), to: m[3] });
    else if (m[4] !== undefined) out.push({ kind: 'bold', text: m[4] });
    else out.push({ kind: 'italic', text: m[5] });
    last = m.index + m[0].length;
  }
  if (last < line.length) out.push({ kind: 'text', text: line.slice(last) });
  return out;
}

const cells = (line: string) => line.trim().replace(/^\||\|$/g, '').split('|').map((c) => spans(c.trim()));

function block(text: string): Block {
  const lines = text.split('\n');
  if (text.startsWith('## ')) return { kind: 'heading', spans: spans(text.slice(3)) };
  if (text.startsWith('|')) return { kind: 'table', head: cells(lines[0]), rows: lines.slice(2).map(cells) };
  if (lines.every((l) => /^\d+\. /.test(l))) return { kind: 'steps', items: lines.map((l) => spans(l.replace(/^\d+\. /, ''))) };
  if (lines.every((l) => l.startsWith('- '))) return { kind: 'bullets', items: lines.map((l) => spans(l.slice(2))) };
  return { kind: 'text', spans: spans(text) };
}

export function parse(slug: string, raw: string): Article {
  const text = raw.replace(/\r\n/g, '\n');
  const [, front = '', body = ''] = text.match(/^---\n([\s\S]*?)\n---\n([\s\S]*)$/) ?? [];
  const head = Object.fromEntries(front.split('\n').map((l) => [l.slice(0, l.indexOf(':')), l.slice(l.indexOf(':') + 1).trim()]));
  const plain = body.replace(/\]\([^)]*\)/g, ' ').replace(/[*`[\]|#]/g, ' ');
  return {
    slug,
    title: head.title ?? slug,
    summary: head.summary ?? '',
    group: head.group ?? '',
    order: Number(head.order ?? 0),
    asked: head.asked ?? '',
    blocks: body.trim().split(/\n\n+/).map(block),
    words: `${head.title} ${head.summary} ${head.asked ?? ''} ${plain}`.toLowerCase().replace(/\s+/g, ' ')
  };
}

const files = import.meta.glob(['../../../../../docs/help/*.md', '!../../../../../docs/help/README.md'], { query: '?raw', import: 'default', eager: true }) as Record<string, string>;

export const articles: Article[] = Object.entries(files)
  .map(([path, raw]) => parse(path.split('/').pop()!.replace('.md', ''), raw))
  .sort((a, b) => groups.indexOf(a.group as (typeof groups)[number]) - groups.indexOf(b.group as (typeof groups)[number]) || a.order - b.order);

export const article = (slug: string | null): Article | undefined => articles.find((a) => a.slug === slug);

/** Articles with every word typed, those with the words in the title first. */
export function search(typed: string, from: Article[] = articles): Article[] {
  const want = typed.toLowerCase().split(/\s+/).filter(Boolean);
  if (!want.length) return [];
  const inTitle = (a: Article) => want.filter((w) => a.title.toLowerCase().includes(w)).length;
  return from.filter((a) => want.every((w) => a.words.includes(w))).sort((a, b) => inTitle(b) - inTitle(a));
}

type Entry = { articles?: string[] };

function covering(map: Record<string, Entry>, key: string): Article[] {
  return (map[key]?.articles ?? []).map(article).filter((a) => a !== undefined);
}

/** The articles about the page on screen. */
export const forPage = (path: string): Article[] => covering(coverage.pages as Record<string, Entry>, path.replace(/(.)\/$/, '$1'));

/** The articles about a tab of Settings. */
export const forSettings = (tab: string): Article[] => covering(coverage.settings as Record<string, Entry>, tab);

const SMALL = new Set('a about after all already am an and any app are as at be been but by can ceevee computer did do does for from get go got had has have help how i if in into is it its just like make me my need now of on one only or our out please same see should so some still take than that the their them then there these they thing this to too use used using want was we what when where which who why will with without work would you your'.split(' '));
const root = (w: string) => (w.length > 4 ? w.replace(/(ing|ied|ies|ed|es|e|s|y)$/, '') : w.replace(/(\w{3})s$/, '$1'));
const roots = (text: string) => new Set((text.toLowerCase().replace(/[’']/g, '').match(/[a-z]+/g) ?? []).filter((w) => !SMALL.has(w)).map(root));

const index = articles.map((a) => ({ article: a, title: roots(`${a.title} ${a.asked}`), summary: roots(a.summary), all: roots(a.words) }));
const seenIn = new Map<string, number>();
for (const a of index) for (const w of a.all) seenIn.set(w, (seenIn.get(w) ?? 0) + 1);

/** A question about how CeeVee works, not one about the person's own jobs and applications. */
export function asksHow(message: string): boolean {
  const m = message.toLowerCase().replace(/’/g, "'");
  if (/^(which|who)\b|\bhow (is|are) my\b|\bhow many\b|\bwaiting for my approval\b/.test(m)) return false;
  if (/\b(not|no|stopped|crash\w*|frozen|freezes|slow)\b|^import\b/.test(m)) return true;
  return /\b(how|where|why|when|what (is|are|does|do|should|happens|if)|what's|can (i|you|it|ceevee)|do i|does|is (it|there|my)|will (it|ceevee)|help|error|problem|stuck|broken|lost|missing)\b|\b(can't|cannot|won't|doesn't|didn't|isn't|not working)\b/.test(m);
}

/** The articles that answer a question asked in chat, best first; none when nothing fits well. */
export function answering(message: string, most = 2): Article[] {
  if (!asksHow(message)) return [];
  const asked = [...roots(message)].filter((w) => seenIn.has(w));
  if (!asked.length) return [];
  // A word that few articles use says more than one that is everywhere.
  const weight = (w: string) => Math.log(1 + articles.length / seenIn.get(w)!);
  const full = asked.reduce((n, w) => n + weight(w), 0) * 3;
  const scored = index
    .map((a) => ({ a: a.article, score: asked.reduce((n, w) => n + weight(w) * (a.title.has(w) ? 3 : a.summary.has(w) ? 2 : a.all.has(w) ? 1 : 0), 0) / full }))
    .sort((x, y) => y.score - x.score);
  const best = scored[0].score;
  return best < 0.3 ? [] : scored.filter((s) => s.score >= Math.max(0.3, best * 0.75)).slice(0, most).map((s) => s.a);
}

const line = (s: Span[]) => s.map((x) => x.text).join('');

/** An article as plain text for the assistant, cut at a whole paragraph. */
export function asText(a: Article, most = 1400): string {
  const out = [`${a.title}. ${a.summary}`];
  let size = out[0].length;
  for (const b of a.blocks) {
    const text =
      b.kind === 'heading' ? `${line(b.spans)}:`
      : b.kind === 'text' ? line(b.spans)
      : b.kind === 'table' ? b.rows.map((r) => r.map(line).join(': ')).join('\n')
      : b.items.map((i, n) => `${b.kind === 'steps' ? `${n + 1}.` : '-'} ${line(i)}`).join('\n');
    if (size + text.length > most) break;
    out.push(text);
    size += text.length;
  }
  return out.join('\n');
}
