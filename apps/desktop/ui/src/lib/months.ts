// Months and years for the Profile dates. Stored as "YYYY-MM", or "YYYY" when only the year is known.

export const monthNames = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];

export type MonthYear = { year: string; month: string };

/** Read what is stored (or what chat typed). Null means it is not a date we understand, so it is shown as it is. */
export function parseMonth(text: string): MonthYear | null {
  const t = text.trim();
  if (t === '') return { year: '', month: '' };
  let m = /^(\d{4})-(\d{1,2})$/.exec(t) ?? /^(\d{4})\/(\d{1,2})$/.exec(t);
  if (m && +m[2] >= 1 && +m[2] <= 12) return { year: m[1], month: m[2].padStart(2, '0') };
  m = /^(\d{1,2})[/-](\d{4})$/.exec(t);
  if (m && +m[1] >= 1 && +m[1] <= 12) return { year: m[2], month: m[1].padStart(2, '0') };
  if (/^\d{4}$/.test(t)) return { year: t, month: '' };
  m = /^([A-Za-z]{3,9})\.?,?\s+(\d{4})$/.exec(t);
  if (m) {
    const i = monthNames.findIndex((n) => n.toLowerCase().startsWith(m![1].toLowerCase().slice(0, 3)));
    if (i >= 0) return { year: m[2], month: String(i + 1).padStart(2, '0') };
  }
  return null;
}

/** What to store. A month with no year is not a date yet, so it stores nothing. */
export function formatMonth(v: MonthYear): string {
  if (v.year === '') return '';
  return v.month === '' ? v.year : `${v.year}-${v.month}`;
}

/** Years to offer, newest first: a few ahead for a job or degree still to come. */
export function yearChoices(now = new Date(), also = ''): string[] {
  const top = now.getFullYear() + 5;
  const out: string[] = [];
  for (let y = top; y >= 1960; y--) out.push(String(y));
  if (also !== '' && !out.includes(also)) out.push(also);
  return out;
}
