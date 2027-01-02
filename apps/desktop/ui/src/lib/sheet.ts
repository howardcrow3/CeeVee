import type { SheetJob } from '$lib/bindings';

/** The kinds of file the picker offers for a job list. */
export const SHEET_ACCEPT = '.xlsx,.csv,.tsv,.txt,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet,text/csv';
/** The biggest list the app will read. */
export const MAX_SHEET_BYTES = 8 * 1024 * 1024;

/** A sentence for a file that cannot be used, or null when it is fine. */
export function fileProblem(name: string, size: number): string | null {
  if (size > MAX_SHEET_BYTES) return 'That file is too large. Choose a list under 8 MB.';
  if (!/\.(xlsx|csv|tsv|txt)$/i.test(name)) return 'CeeVee reads .xlsx and .csv files. Export the list from the site as a spreadsheet and choose it here.';
  return null;
}

const WORDS: Record<string, string> = {
  waiting: 'Not checked yet',
  live: 'Still posted',
  moved: 'Link moved',
  repaired: 'Link repaired',
  expired: 'Closed or gone',
  unchecked: 'Could not check',
  no_link: 'No link'
};

/** The plain word for a job's check result. */
export function statusWord(status: string): string {
  return WORDS[status] ?? status;
}

export type Tone = 'ok' | 'warn' | 'bad' | 'idle';

export function toneOf(status: string): Tone {
  if (status === 'live' || status === 'moved' || status === 'repaired') return 'ok';
  if (status === 'expired' || status === 'no_link') return 'bad';
  if (status === 'unchecked') return 'warn';
  return 'idle';
}

/** The jobs ticked to be added when the check finishes. */
export function defaultPicked(jobs: SheetJob[]): Set<number> {
  return new Set(jobs.filter((j) => j.selected).map((j) => j.index));
}

/** "Add 3 jobs", "Add 1 job", or the plain label when none are ticked. */
export function addLabel(n: number): string {
  return n === 0 ? 'Add jobs' : `Add ${n} ${n === 1 ? 'job' : 'jobs'}`;
}

/** "Watch 4 companies". */
export function watchLabel(n: number): string {
  return n === 0 ? 'Watch companies' : `Watch ${n} ${n === 1 ? 'company' : 'companies'}`;
}

/** The line under the progress bar in the Downloads panel. */
export function progressMeta(done: number, total: number): string {
  return `${done} of ${total} links checked`;
}

/** Whether a job can be ticked: not already in CeeVee, and it has a link to keep. */
export function canPick(j: SheetJob): boolean {
  return !j.known && j.status !== 'waiting' && (j.status !== 'no_link');
}

/** Why a row cannot be ticked, for its tooltip, or empty when it can. */
export function whyNotPick(j: SheetJob): string {
  if (j.known) return 'Already in CeeVee';
  if (j.status === 'waiting') return 'Wait for the check to finish';
  if (j.status === 'no_link') return 'This row has no link to keep';
  return '';
}

export function toggle<T>(set: Set<T>, i: T): Set<T> {
  const next = new Set(set);
  if (!next.delete(i)) next.add(i);
  return next;
}

/** Names of the columns for a picker: "A: Company". */
export function columnName(headers: string[], i: number): string {
  const letter = String.fromCharCode(65 + (i % 26));
  return `${letter}: ${headers[i] || '(blank)'}`;
}
