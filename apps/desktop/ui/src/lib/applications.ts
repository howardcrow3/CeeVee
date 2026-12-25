import type { ApplicationLine } from '$lib/bindings';

export const statuses = [
  { value: 'draft', label: 'Draft' },
  { value: 'sent', label: 'Applied' },
  { value: 'screening', label: 'Screening' },
  { value: 'interview', label: 'Interview' },
  { value: 'offer', label: 'Offer' },
  { value: 'accepted', label: 'Accepted' },
  { value: 'rejected', label: 'Rejected' },
  { value: 'declined', label: 'Declined' },
  { value: 'withdrawn', label: 'Withdrawn' }
] as const;

export function statusLabel(value: string): string {
  return statuses.find((s) => s.value === value)?.label ?? value;
}

/** Applications grouped by status in pipeline order; empty groups are left out. */
export function groupByStatus(items: ApplicationLine[]): { status: string; items: ApplicationLine[] }[] {
  return statuses
    .map((s) => ({ status: s.value as string, items: items.filter((i) => i.status === s.value) }))
    .filter((g) => g.items.length > 0);
}

/** "Title at Company", or just the title when the company is unknown. */
export function applicationName(a: ApplicationLine): string {
  return a.company ? `${a.title} at ${a.company}` : a.title;
}

const openStages = ['draft', 'sent', 'screening', 'interview', 'offer'] as const;

export type BoardColumn = { key: string; label: string; total: number; cards: ApplicationLine[]; more: number };

/**
 * Board columns: one per open stage plus "Closed" for everything that ended.
 * Each column shows at most `limit` cards (all of them when `expanded` has its key) and counts the rest.
 */
export function boardColumns(items: ApplicationLine[], limit = 5, expanded: ReadonlySet<string> = new Set()): BoardColumn[] {
  const cols = [
    ...openStages.map((s) => ({ key: s as string, label: statusLabel(s), all: items.filter((i) => i.status === s) })),
    { key: 'closed', label: 'Closed', all: items.filter((i) => !(openStages as readonly string[]).includes(i.status)) }
  ];
  return cols.map((c) => {
    const cards = expanded.has(c.key) ? c.all : c.all.slice(0, limit);
    return { key: c.key, label: c.label, total: c.all.length, cards, more: c.all.length - cards.length };
  });
}

/** The status a card takes when dropped on a board column, or null when nothing should change. */
export function dropStatus(columnKey: string, current: string): string | null {
  if (!(openStages as readonly string[]).includes(columnKey)) return null;
  return columnKey === current ? null : columnKey;
}

/** What to tell the person after importing a list of applications. */
export function importedText(r: { added: number; existing: number; skipped: number }): string {
  const parts = [`Added ${r.added} ${r.added === 1 ? 'application' : 'applications'}`];
  if (r.existing > 0) parts.push(`${r.existing} already tracked`);
  if (r.skipped > 0) parts.push(`${r.skipped} skipped for a missing company or job title`);
  return parts.join(', ') + '.';
}

/** "Interview Thu 3 Dec, 17:00" from the invitation's `YYYY-MM-DDTHH:MM`, or nothing when none is known. */
export function interviewText(at: string): string {
  const m = at.match(/^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})/);
  if (!m) return '';
  const months = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
  const days = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
  const [y, mo, d] = [Number(m[1]), Number(m[2]), Number(m[3])];
  if (mo < 1 || mo > 12) return '';
  const dow = days[new Date(Date.UTC(y, mo - 1, d)).getUTCDay()];
  return `Interview ${dow} ${d} ${months[mo - 1]}, ${m[4]}:${m[5]}`;
}

const shortMonths = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

/** "31 Dec" from `YYYY-MM-DD`, or nothing when the date is empty or not a date. */
export function dayText(day: string): string {
  const m = day.match(/^(\d{4})-(\d{2})-(\d{2})$/);
  if (!m) return '';
  const mo = Number(m[2]);
  if (mo < 1 || mo > 12) return '';
  return `${Number(m[3])} ${shortMonths[mo - 1]}`;
}

/** "Deadline 31 Dec · Follow up 10 Dec", leaving out what is not set. */
export function planText(a: { deadline: string; follow_up_on: string }): string {
  const parts: string[] = [];
  if (dayText(a.deadline)) parts.push(`Deadline ${dayText(a.deadline)}`);
  if (dayText(a.follow_up_on)) parts.push(`Follow up ${dayText(a.follow_up_on)}`);
  return parts.join(' · ');
}

/** "★★★☆☆" for 1 to 5, or nothing when not set. */
export function starsText(n: number): string {
  if (!Number.isInteger(n) || n < 1 || n > 5) return '';
  return '★'.repeat(n) + '☆'.repeat(5 - n);
}

/** True when a `YYYY-MM-DD` date is today or earlier. */
export function isDue(day: string, today: string): boolean {
  return /^\d{4}-\d{2}-\d{2}$/.test(day) && day <= today;
}

/** The title CeeVee uses when an email named the company but not the job. */
export function hasNoRole(a: { title: string }): boolean {
  return a.title.trim() === '' || a.title.startsWith('Role not stated');
}

/** What to show as the card title: the job title, or a plain prompt when the role was never found. */
export function cardTitle(a: ApplicationLine): string {
  return hasNoRole(a) ? 'Role not known yet' : a.title;
}

/** True for a job CeeVee found in email that the person has not yet kept or removed. */
export function needsConfirm(a: ApplicationLine): boolean {
  return a.review === 'pending';
}

/** Where an application came from, in the person's words. */
export function sourceText(a: ApplicationLine): string {
  return a.origin === 'email' ? 'Found in your email' : 'Added by you';
}

const DAY = 86_400_000;

/** Whole days from an ISO date or timestamp to `now`; 0 for today, null when it is not a date. */
export function daysSince(iso: string | null | undefined, now: Date): number | null {
  if (!iso) return null;
  const t = Date.parse(iso.length === 10 ? `${iso}T00:00:00` : iso);
  if (Number.isNaN(t)) return null;
  const start = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  const then = new Date(t);
  const day = new Date(then.getFullYear(), then.getMonth(), then.getDate()).getTime();
  return Math.max(0, Math.round((start - day) / DAY));
}

/** "today", "yesterday" or "3 days ago"; weeks and months once it is old enough. */
export function agoText(iso: string | null | undefined, now: Date): string {
  const d = daysSince(iso, now);
  if (d === null) return '';
  if (d === 0) return 'today';
  if (d === 1) return 'yesterday';
  if (d < 14) return `${d} days ago`;
  if (d < 60) return `${Math.floor(d / 7)} weeks ago`;
  return `${Math.floor(d / 30)} months ago`;
}

/** "Applied 3 days ago", or nothing for an application not sent yet. */
export function appliedText(a: ApplicationLine, now: Date): string {
  const ago = a.status === 'draft' ? '' : agoText(a.applied_at, now);
  return ago ? `Applied ${ago}` : '';
}

/** The next thing to do or wait for on an application, in one short line. */
export function nextStep(a: ApplicationLine, today: string): string {
  if (a.interview_at && a.interview_at.slice(0, 10) >= today) return interviewText(a.interview_at);
  if (dayText(a.follow_up_on)) return isDue(a.follow_up_on, today) ? `Follow up now (due ${dayText(a.follow_up_on)})` : `Follow up ${dayText(a.follow_up_on)}`;
  if (dayText(a.deadline)) return `Answer by ${dayText(a.deadline)}`;
  switch (a.status) {
    case 'draft': return 'Not sent yet';
    case 'sent': return 'Waiting to hear back';
    case 'screening': return 'In screening';
    case 'interview': return 'Interviewing';
    case 'offer': return 'Decide on the offer';
    default: return '';
  }
}

export type Attention = { key: string; label: string; count: number };

/** Whether an application belongs under one of the "Needs you" chips. */
export function matchesAttention(a: ApplicationLine, key: string, today: string): boolean {
  const open = (openStages as readonly string[]).includes(a.status);
  const weekOut = new Date(Date.parse(`${today}T00:00:00Z`) + 7 * DAY).toISOString().slice(0, 10);
  switch (key) {
    case 'confirm': return needsConfirm(a);
    case 'followup': return open && isDue(a.follow_up_on, today);
    case 'interview': return open && a.interview_at !== '' && a.interview_at.slice(0, 10) >= today && a.interview_at.slice(0, 10) <= weekOut;
    case 'deadline': return open && /^\d{4}-\d{2}-\d{2}$/.test(a.deadline) && a.deadline <= weekOut;
    default: return true;
  }
}

/** What needs the person today: follow-ups due, interviews in the next week, jobs to confirm. */
export function needsYou(items: ApplicationLine[], today: string): Attention[] {
  const defs = [
    { key: 'confirm', label: 'found in your email, to check' },
    { key: 'followup', label: 'to follow up on' },
    { key: 'interview', label: 'interviews this week' },
    { key: 'deadline', label: 'answers due soon' }
  ];
  return defs
    .map((d) => ({ ...d, count: items.filter((a) => matchesAttention(a, d.key, today)).length }))
    .filter((x) => x.count > 0);
}

/** One line telling an empty board column what belongs in it. */
export function columnHint(key: string): string {
  const hints: Record<string, string> = {
    draft: 'Jobs you plan to apply to',
    sent: 'Applied, waiting to hear back',
    screening: 'A recruiter or assessment is next',
    interview: 'Interviews booked or done',
    offer: 'Offers to weigh',
    closed: 'Rejected, withdrawn or accepted'
  };
  return hints[key] ?? '';
}

/** Short name for the colour of a status, used to tint badges and columns. */
export function statusTone(status: string): 'open' | 'active' | 'good' | 'ended' {
  if (status === 'offer' || status === 'accepted') return 'good';
  if (status === 'screening' || status === 'interview') return 'active';
  if (status === 'draft' || status === 'sent') return 'open';
  return 'ended';
}

/** "Thu 3 Dec 2026" from an ISO date or timestamp, or nothing when it is not a date. */
export function fullDateText(iso: string | null | undefined): string {
  if (!iso) return '';
  const m = iso.match(/^(\d{4})-(\d{2})-(\d{2})/);
  if (!m) return '';
  const mo = Number(m[2]);
  if (mo < 1 || mo > 12) return '';
  const days = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
  const dow = days[new Date(Date.UTC(Number(m[1]), mo - 1, Number(m[3]))).getUTCDay()];
  return `${dow} ${Number(m[3])} ${shortMonths[mo - 1]} ${m[1]}`;
}

/** Who or what moved an application, in plain words. */
export function causeText(cause: string): string {
  switch (cause) {
    case 'email': return 'from an email';
    case 'autofill': return 'when CeeVee filled the form';
    case 'agent': return 'by CeeVee';
    default: return 'by you';
  }
}

/** One line of status history: "Applied → Interview, from an email". */
export function stepText(s: { from?: string | null; to: string; cause: string }): string {
  const to = statusLabel(s.to);
  const head = s.from ? `${statusLabel(s.from)} → ${to}` : `Started as ${to}`;
  return `${head}, ${causeText(s.cause)}`;
}

/** True when a click came from a control inside a card, so it should not also open the card. */
export function isControlClick(target: EventTarget | null): boolean {
  const el = target as { closest?: (s: string) => unknown } | null;
  return !!el?.closest?.('button, a, input, select, textarea, label, details, form');
}

/** What the chat is told the person is looking at: the application, its documents and its emails, oldest first. */
export function applicationFocus(
  a: ApplicationLine,
  emails: { subject: string; from: string; received_at?: string | null; summary?: string | null }[],
  documents: { title: string }[]
): string {
  const parts = [`the application for ${applicationName(a)} (${statusLabel(a.status)})`];
  if (documents.length) parts.push(`documents: ${documents.map((d) => d.title).join('; ')}`);
  if (emails.length) {
    const lines = emails.slice(-5).map((m) => `${fullDateText(m.received_at) || 'undated'} ${m.from}: ${m.subject}${m.summary ? ` (${m.summary})` : ''}`);
    parts.push(`latest emails: ${lines.join(' | ')}`);
  }
  return parts.join('. ');
}
