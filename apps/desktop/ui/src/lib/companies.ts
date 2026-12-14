/** Helpers for the Companies page. */

/** True when the text is a web address rather than a company name. */
export function isLink(text: string): boolean {
  const t = text.trim();
  return /^https?:\/\//i.test(t) || (/\./.test(t) && /\//.test(t));
}

/** The board systems CeeVee reads, and the one still to come. */
export const boardSystems = [
  { name: 'Greenhouse', note: 'Read now. Found from the company website, its name or a boards.greenhouse.io link.', ready: true },
  { name: 'Lever', note: 'Read now. Found from the company name or a jobs.lever.co link.', ready: true },
  { name: 'Ashby', note: 'Read now. Found from the company name or a jobs.ashbyhq.com link.', ready: true },
  { name: 'Workday', note: 'Read now. Needs the careers link, such as acme.wd5.myworkdayjobs.com/External, because its name cannot be guessed.', ready: true }
] as const;

/** One plain line about a watched company's job board. */
export function boardLine(c: { board?: string | null; note?: string | null }): string {
  if (c.board) return `Reads its ${c.board} job board`;
  return c.note ?? 'No job board found yet';
}

/** What to say once a company has been added. */
export function addedMessage(c: { name: string; board?: string | null; note?: string | null }): string {
  return c.board
    ? `Watching ${c.name}. Found its ${c.board} job board.`
    : `Watching ${c.name}. ${c.note ?? ''}`.trim();
}

/** Whether any watched company still has no job board, so a lookup is worth running. */
export function needsLookup(items: { board?: string | null }[]): boolean {
  return items.some((c) => !c.board);
}
