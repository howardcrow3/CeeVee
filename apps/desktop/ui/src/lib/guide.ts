/** The interview guide page: the words around what the guide holds, and the list of people. */
import type { ApplicationLine, FactKind, GuideView, Interviewer, QuestionLine, Source, Story } from './bindings';
import { interviewText } from './applications';

/** "Tue 12 Jan, 10:00", or nothing when no time is known. */
export const whenText = (at: string): string => interviewText(at).replace(/^Interview /, '');

/** "2 Jan 2027", or nothing when the date is not known. */
export function dateText(day: string): string {
  const d = new Date(`${day}T12:00:00`);
  return Number.isNaN(d.getTime()) ? '' : `${d.getDate()} ${d.toLocaleString('en-US', { month: 'short' })} ${d.getFullYear()}`;
}

/** "In 6 days", "Today" or "3 days ago", or nothing when no time is known. */
export function daysText(at: string, today: string): string {
  const n = Math.round((Date.parse(at.slice(0, 10)) - Date.parse(today)) / 86_400_000);
  if (Number.isNaN(n)) return '';
  if (n === 0) return 'Today';
  if (n === 1) return 'Tomorrow';
  if (n === -1) return 'Yesterday';
  return n > 0 ? `In ${n} days` : `${-n} days ago`;
}

export const SOURCES: Record<Source, string> = {
  email: 'From your emails',
  posting: 'From the posting',
  website: 'From their website',
  guess: 'A guess, they have not said'
};

export const FACTS: Record<FactKind, string> = {
  products: 'What they offer',
  customers: 'Who uses it',
  size: 'Size',
  location: 'Where they are',
  history: 'History'
};

/** "acme.com" for "https://www.acme.com/", as people write it. */
export const siteText = (url: string): string => url.replace(/^https?:\/\/(www\.)?/, '').replace(/\/$/, '');

/** A search for the company in the news, opened in the person's own browser. */
export const newsSearch = (company: string): string => `https://news.google.com/search?q=${encodeURIComponent(`"${company}"`)}`;

export const answered = (questions: QuestionLine[]): number => questions.filter((q) => q.answer.trim() !== '').length;

/** "Fits questions 1 and 4", for the questions this story answers. */
export function fitsText(story: Story, questions: QuestionLine[]): string {
  const n = questions.flatMap((q, i) => (q.fact && q.fact.text === story.fact.text ? [String(i + 1)] : []));
  if (n.length === 0) return '';
  return n.length === 1 ? `Fits question ${n[0]}` : `Fits questions ${n.slice(0, -1).join(', ')} and ${n[n.length - 1]}`;
}

/** "Dana Reed", "Dana Reed and Luis Ortega", or "Dana Reed and 2 others". */
export function namesText(names: string[]): string {
  if (names.length <= 2) return names.join(' and ');
  return `${names[0]} and ${names.length - 1} others`;
}

/** The soonest interview still to come that has a guide, for the card on Applications. */
export function nextWithGuide(apps: ApplicationLine[], guides: number[], today: string): ApplicationLine | null {
  const closed = ['rejected', 'declined', 'withdrawn'];
  const coming = apps.filter((a) => guides.includes(a.id) && !closed.includes(a.status) && a.interview_at !== '' && a.interview_at.slice(0, 10) >= today);
  return coming.sort((a, b) => a.interview_at.localeCompare(b.interview_at))[0] ?? null;
}

/** Whether an application has, or could use, an interview guide. */
export const wantsGuide = (a: ApplicationLine, guides: number[]): boolean => guides.includes(a.id) || a.interview_at !== '' || a.status === 'interview';

/** Added to the guide page's address, to start writing when there is no guide yet. */
export const orMake = (id: number, guides: number[]): string => (guides.includes(id) ? '' : '&make=1');

/** One line of the list of people. `key` stays the same while the person types; `id` comes once it is kept. */
export type Row = { key: number; id: number | null; name: string; role: string };

let nextKey = 1;
export const blankRow = (): Row => ({ key: nextKey++, id: null, name: '', role: '' });
const isBlank = (r: Row) => r.id === null && r.name.trim() === '' && r.role.trim() === '';

/** The rows for the people CeeVee has, keeping each known row's key, with one empty row to type a new person in. */
export function rowsFor(people: Pick<Interviewer, 'id' | 'name' | 'role'>[], now: Row[]): Row[] {
  const rows = people.map((p) => ({ key: now.find((r) => r.id === p.id)?.key ?? nextKey++, id: p.id, name: p.name, role: p.role }));
  return [...rows, now.find(isBlank) ?? blankRow()];
}

/** There is always one empty row at the end to type the next person in. */
export const withBlank = (rows: Row[]): Row[] => (rows.length > 0 && isBlank(rows[rows.length - 1]) ? rows : [...rows, blankRow()]);

/** Give new rows the ids they were kept under. `sent` are the rows as they were sent, `kept` what came back in order of id. */
export function giveIds(rows: Row[], sent: Row[], kept: Interviewer[]): Row[] {
  const known = new Set(sent.map((r) => r.id));
  const fresh = kept.filter((p) => !known.has(p.id));
  const added = sent.filter((r) => r.id === null && r.name.trim() !== '');
  return rows.map((r) => {
    const at = r.id === null ? added.findIndex((s) => s.key === r.key) : -1;
    return at >= 0 && fresh[at] ? { ...r, id: fresh[at].id } : r;
  });
}

/** The people as the chat reads and writes them: "Dana Reed, Director of Product". */
export const peopleValues = (rows: Row[]): Record<string, unknown> => ({
  people: rows.filter((r) => r.name.trim() !== '').map((r) => (r.role.trim() === '' ? r.name.trim() : `${r.name.trim()}, ${r.role.trim()}`))
});

/** What the chat wrote put back into the rows. Someone already listed keeps their row. */
export function rowsFromChat(values: Record<string, unknown>, now: Row[]): Row[] {
  if (!Array.isArray(values.people)) return now;
  const rows = values.people
    .filter((p): p is string => typeof p === 'string' && p.trim() !== '')
    .map((p) => {
      const [name, ...role] = p.split(',').map((s) => s.trim());
      const same = now.find((r) => r.name.trim().toLowerCase() === name.toLowerCase());
      return { ...(same ?? blankRow()), name, role: role.join(', ') || (same?.role ?? '') };
    });
  return withBlank(rows);
}

/** The guide has parts still being written: nothing made yet, or someone new has nothing to be asked. */
export const partsMissing = (g: GuideView): boolean => !g.ready || g.asks.length === 0;
