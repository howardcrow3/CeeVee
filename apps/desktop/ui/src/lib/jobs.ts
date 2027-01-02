import type { JobLine, StartResult } from './bindings';

/** The status word shown beside a job's dot. */
export function statusWord(state: string): string {
  return state === 'saved' ? 'Saved' : 'New';
}

/** Match as a whole-number percent. Scores run from 0 to 100. */
export function matchText(score: number | null | undefined): string {
  return score == null ? 'Not scored' : `${Math.max(0, Math.min(100, Math.round(score)))}%`;
}

/** The word for how well a job fits: Strong, Possible or Skip. */
export function fitWord(fit: string): string {
  return fit === 'strong' ? 'Strong' : fit === 'possible' ? 'Possible' : fit === 'skip' ? 'Skip' : 'Not scored';
}

/** Best matches first. At the same match, jobs at watched companies come first; after that jobs
 * keep their order (newest first). */
export function byMatch<T extends { score?: number | null; watching?: boolean }>(jobs: T[]): T[] {
  return jobs
    .map((j, i) => ({ j, i }))
    .sort((a, b) => (b.j.score ?? -1) - (a.j.score ?? -1) ||
        Number(!!b.j.watching) - Number(!!a.j.watching) ||
        a.i - b.i)
    .map((x) => x.j);
}

/** When a job was found, in plain words: Today, Yesterday, "3 days ago", or a date after a week. */
export function foundText(iso: string, now: Date = new Date()): string {
  const t = new Date(iso);
  if (!iso || Number.isNaN(t.getTime())) return 'Date not known';
  const days = daysAgo(t, now);
  if (days <= 0) return 'Today';
  if (days === 1) return 'Yesterday';
  if (days < 7) return `${days} days ago`;
  const opts: Intl.DateTimeFormatOptions = { month: 'short', day: 'numeric' };
  if (t.getFullYear() !== now.getFullYear()) opts.year = 'numeric';
  return t.toLocaleDateString('en-US', opts);
}

/** Whole calendar days between `t` and `now`. */
function daysAgo(t: Date, now: Date): number {
  const a = Date.UTC(now.getFullYear(), now.getMonth(), now.getDate());
  const b = Date.UTC(t.getFullYear(), t.getMonth(), t.getDate());
  return Math.round((a - b) / 86_400_000);
}

export type FoundWindow = 'any' | 'today' | 'week' | 'month';
export type JobSort = 'fit' | 'newest' | 'oldest';

/** Whether a job found at `iso` falls inside the window. Jobs with no known date stay in "any". */
export function foundWithin(iso: string, win: FoundWindow, now: Date = new Date()): boolean {
  if (win === 'any') return true;
  const t = new Date(iso);
  if (Number.isNaN(t.getTime())) return false;
  const d = daysAgo(t, now);
  return win === 'today' ? d <= 0 : win === 'week' ? d < 7 : d < 30;
}

/** Jobs in the order asked for. "fit" is best match first; the dates sort by when each was found. */
export function sortJobs<T extends { score?: number | null; watching?: boolean; found?: string }>(jobs: T[], by: JobSort): T[] {
  if (by === 'fit') return byMatch(jobs);
  const dir = by === 'newest' ? -1 : 1;
  return jobs
    .map((j, i) => ({ j, i }))
    .sort((a, b) => dir * (a.j.found ?? '').localeCompare(b.j.found ?? '') || a.i - b.i)
    .map((x) => x.j);
}

export function placeText(j: Pick<JobLine, 'location'>): string {
  return j.location ?? 'Location not listed';
}

/** What a table cell shows when it has nothing to say. Rendered muted. */
export const EMPTY_CELL = '–';

/** The place for a table cell: the place, or a dash when the posting did not list one. */
export function placeCell(j: Pick<JobLine, 'location'>): string {
  const v = (j.location ?? '').trim();
  return v === '' ? EMPTY_CELL : v;
}

/** The fit for a table cell: the word, or a dash when the job has not been scored. */
export function fitCell(fit: string): string {
  return fit === 'strong' || fit === 'possible' || fit === 'skip' ? fitWord(fit) : EMPTY_CELL;
}

/** The Pay cell: the range the posting states, with a plus when it says bonus, equity or the like. */
export function payCell(j: Pick<JobLine, 'pay' | 'pay_extras'>): string {
  if (!j.pay) return EMPTY_CELL;
  return j.pay_extras ? `${j.pay} +` : j.pay;
}

/** Its hover text: what the plus means, or that the posting names salary only. */
export function payTitle(j: Pick<JobLine, 'pay' | 'pay_extras'>): string {
  if (!j.pay) return 'The posting does not state pay.';
  if (j.pay_extras) return `Salary plus ${j.pay_extras}, as the posting says. Pay as stated in the posting.`;
  return 'Salary as stated in the posting. It does not mention bonus, equity or commission.';
}

/** Where a job came from, in words the person knows: Gmail, a link they added, or a search. */
export function sourceText(source: string): string {
  switch (source) {
    case 'email':
      return 'Gmail';
    case 'manual':
      return 'Link you added';
    case '':
      return EMPTY_CELL;
    default:
      return source.endsWith('job board') ? source : `Search: ${source}`;
  }
}

/** "Found in your Gmail" / "Found in your Gmail and from a link you added": where the listed jobs came from. */
export function sourcesSummary(jobs: { source: string }[]): string {
  const names: string[] = [];
  for (const j of jobs) {
    const t = j.source === 'email' ? 'your Gmail' : j.source === 'manual' ? 'links you added' : 'a search';
    if (!names.includes(t)) names.push(t);
  }
  if (names.length === 0) return '';
  return `Found in ${names.length === 1 ? names[0] : `${names.slice(0, -1).join(', ')} and ${names[names.length - 1]}`}`;
}

/** Whether a title looks wrong and the person should check it: empty, "Role not stated in
 * email", or only the company's name with a word or two after it ("Toptal Network"). */
export function titleNeedsCheck(title: string, company?: string | null): boolean {
  const t = title.trim().toLowerCase();
  if (t === '' || t.startsWith('role not stated')) return true;
  const c = (company ?? '').trim().toLowerCase();
  return c !== '' && t.startsWith(c) && t.split(/\s+/).length <= c.split(/\s+/).length + 1;
}

/** What the status column shows: a job you have not opened is New; one you opened and CeeVee
 * tracked for you is Saved; one you opened that was only found is Seen. */
export function statusOf(state: string, seen: boolean): 'new' | 'saved' | 'seen' {
  if (!seen) return 'new';
  return state === 'saved' ? 'saved' : 'seen';
}

export function statusLabel(s: 'new' | 'saved' | 'seen'): string {
  return s === 'new' ? 'New' : s === 'saved' ? 'Saved' : 'Seen';
}

const SEEN_KEY = 'ceevee.jobs.seen';

/** The ids of jobs the person has opened, kept on this machine. */
export function loadSeen(store: Pick<Storage, 'getItem'> = localStorage): Set<number> {
  try {
    const v = JSON.parse(store.getItem(SEEN_KEY) ?? '[]');
    return new Set(Array.isArray(v) ? v.filter((n): n is number => typeof n === 'number') : []);
  } catch {
    return new Set();
  }
}

export function saveSeen(ids: ReadonlySet<number>, store: Pick<Storage, 'setItem'> = localStorage): void {
  try {
    store.setItem(SEEN_KEY, JSON.stringify([...ids].slice(-2000)));
  } catch {
    /* storage full or blocked: the New dots simply come back */
  }
}

/** What to tell the person after CeeVee filled in an application form. */
export function prepareSummary(r: { filled: number; missing: string[]; resume?: string | null; cover_letter?: string | null }): string {
  const fields = r.filled === 1 ? '1 field' : `${r.filled} fields`;
  const resume = r.resume ? ` Resume attached: ${r.resume}.` : ' No resume was attached, add one in Documents.';
  const letter = r.cover_letter ? ` Cover letter attached: ${r.cover_letter}.` : '';
  const missing = r.missing.length
    ? ` Still for you to answer: ${r.missing.join(', ')}.`
    : '';
  return `Filled ${fields}.${resume}${letter}${missing} Check the form in your browser and press Submit yourself.`;
}

/** "Know 3 people" next to a company, or nothing when you know no one there. */
export function knownText(n: number): string {
  if (n <= 0) return '';
  return n === 1 ? 'You know 1 person' : `You know ${n} people`;
}

/** What to say about a fresh draft: either clean, or listing what the person should check. */
export function draftNote(flagged: string[]): string {
  if (flagged.length === 0) return 'Everything in this draft matches your profile and the posting.';
  return `Check these, they are not in your profile or the posting: ${flagged.join(', ')}.`;
}

export function draftLabel(kind: string): string {
  return kind === 'cover_letter' ? 'cover letter' : 'tailored resume';
}

export type JobFilter = { state: 'all' | 'new' | 'saved'; text: string; only?: ReadonlySet<number> | null; seen?: ReadonlySet<number> };

/** Jobs matching the status chip and the typed words (title, company or place). */
export function filterJobs<T extends Pick<JobLine, 'id' | 'title' | 'company' | 'location' | 'state'>>(jobs: T[], f: JobFilter): T[] {
  const words = f.text.toLowerCase().split(/\s+/).filter((w) => w !== '');
  return jobs.filter((j) => {
    if (f.state === 'saved' && j.state !== 'saved') return false;
    if (f.state === 'new' && (f.seen ? f.seen.has(j.id) : j.state === 'saved')) return false;
    if (f.only && !f.only.has(j.id)) return false;
    const hay = `${j.title} ${j.company ?? ''} ${j.location ?? ''}`.toLowerCase();
    return words.every((w) => hay.includes(w));
  });
}

/** The jobs in a `?sent=1,2` link from the browser extension, or null when the link has none. */
export function sentIds(search: string): Set<number> | null {
  const v = new globalThis.URLSearchParams(search).get('sent');
  if (v === null) return null;
  return new Set(v.split(',').map(Number).filter((n) => Number.isInteger(n) && n > 0));
}

/** A new selection with `id` added, or removed when it was already there. */
export function toggleId(selected: ReadonlySet<number>, id: number): Set<number> {
  const next = new Set(selected);
  if (next.has(id)) next.delete(id);
  else next.add(id);
  return next;
}

/** Select every id in `ids`, or none when they are all selected already. */
export function toggleAllIds(selected: ReadonlySet<number>, ids: number[]): Set<number> {
  return ids.length > 0 && ids.every((i) => selected.has(i)) ? new Set() : new Set(ids);
}

/** The id one step up or down the list from `current`; the first when nothing is current. */
export function stepId(ids: number[], current: number | null, dir: 1 | -1): number | null {
  if (ids.length === 0) return null;
  const at = current == null ? -1 : ids.indexOf(current);
  if (at === -1) return ids[dir === 1 ? 0 : ids.length - 1];
  return ids[Math.min(ids.length - 1, Math.max(0, at + dir))];
}

/** "3 selected" style label for the bulk bar. */
export function selectedText(n: number): string {
  return `${n} selected`;
}

/** The ids of the jobs that fit one job type, or null for "all job types". */
export function jobsOfType(matches: { job: number; job_type: number }[], jobType: number | null): Set<number> | null {
  if (jobType == null) return null;
  return new Set(matches.filter((m) => m.job_type === jobType).map((m) => m.job));
}

/** The resume check split into what to add, what to ask yourself about, and what is covered. */
export function gapGroups(terms: { term: string; status: string }[]) {
  const pick = (s: string) => terms.filter((t) => t.status === s).map((t) => t.term);
  return { add: pick('profile'), ask: pick('missing'), covered: pick('shown') };
}

/** What starting an application did, as a few plain sentences. */
export function startSummary(r: StartResult): string[] {
  const out = [...r.notes];
  if (r.prepared) out.push(prepareSummary(r.prepared));
  else if (r.prepare_error) out.push(`The form was not opened: ${r.prepare_error}`);
  return out;
}

/** The most postings one click opens in the browser, so a big selection cannot flood it. */
export const OPEN_LIMIT = 5;

/** The jobs as CSV text (Role, Company, Place, Status, Pay, Fit, Source, Link), quoted where needed. */
export function jobsCsv(jobs: Pick<JobLine, 'title' | 'company' | 'location' | 'state' | 'fit' | 'source' | 'url' | 'pay' | 'pay_extras'>[]): string {
  const cell = (v: string | null | undefined) => {
    const t = v ?? '';
    return /[",\n\r]/.test(t) ? `"${t.replace(/"/g, '""')}"` : t;
  };
  const head = ['Role', 'Company', 'Place', 'Status', 'Pay', 'Fit', 'Source', 'Link'];
  const rows = jobs.map((j) => [j.title, j.company, j.location, j.state === 'saved' ? 'Saved' : 'New', j.pay ? payCell(j) : '', j.fit, j.source, j.url].map(cell).join(','));
  return [head.join(','), ...rows].join('\r\n');
}

/** The distinct company names of these jobs, for watching them. */
export function companyNames(jobs: Pick<JobLine, 'company'>[]): string[] {
  return [...new Set(jobs.map((j) => (j.company ?? '').trim()).filter((c) => c !== ''))];
}
