/**
 * The help articles in docs/help, for the Help panel. The same files make ceevee.jobs/help, whose
 * small Markdown format (docs/help/README.md) is read here into plain data, so nothing is ever
 * put on screen as raw HTML.
 */
import coverage from '../../../../../docs/help/coverage.json';

export type Span = { kind: 'text' | 'bold' | 'italic' | 'code'; text: string } | { kind: 'link'; text: string; to: string };
export type Block =
  | { kind: 'heading' | 'text'; spans: Span[] }
  | { kind: 'steps' | 'bullets'; items: Span[][] }
  | { kind: 'table'; head: Span[][]; rows: Span[][][] };
export type Article = { slug: string; title: string; summary: string; group: string; order: number; blocks: Block[]; words: string };

/** The groups, in reading order. */
export const groups = ['Get started', 'Profile and documents', 'Find jobs', 'Apply', 'Track', 'Chat and AI', 'License and your data', 'Fix a problem'] as const;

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
    blocks: body.trim().split(/\n\n+/).map(block),
    words: `${head.title} ${head.summary} ${plain}`.toLowerCase().replace(/\s+/g, ' ')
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
