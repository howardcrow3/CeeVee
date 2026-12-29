/** The batch page: sorting its jobs into what the person does next, and the words for each. */
import { usesCloud } from './ai';
import type { AiSettings_Serialize, AiView, BatchLine, BatchQuestion, BatchView } from './bindings';

export type Group = 'review' | 'needs' | 'going' | 'reading' | 'sent';

const GROUP_OF: Record<string, Group> = {
  review: 'review',
  needs_you: 'needs',
  failed: 'needs',
  approved: 'going',
  sending: 'going',
  queued: 'reading',
  checking: 'reading',
  sent: 'sent'
};

export const GROUPS: { group: Group; label: string; note: string }[] = [
  { group: 'needs', label: 'Needs you', note: 'CeeVee stopped on these.' },
  { group: 'review', label: 'To check', note: 'Read what CeeVee would send, then approve.' },
  { group: 'going', label: 'Approved', note: 'CeeVee sends these one at a time.' },
  { group: 'reading', label: 'Being prepared', note: 'CeeVee is writing the documents and reading the forms. Nothing is sent.' },
  { group: 'sent', label: 'Sent', note: 'These are in Applications too.' }
];

export const inGroup = (items: BatchLine[], g: Group) => items.filter((i) => GROUP_OF[i.state] === g);

/** Required questions with no answer yet. */
export const openQuestions = (i: BatchLine) => i.questions.filter((q) => q.required && q.answer.trim() === '');

/** CeeVee wrote something the profile does not back up, so the person reads this one before it goes. */
export const hasDoubts = (i: BatchLine) => i.note !== '' || i.questions.some((q) => q.unsupported.length > 0);

/** The ones that can be approved together, without opening each. */
export const readyIds = (items: BatchLine[]) => items.filter((i) => i.state === 'review' && openQuestions(i).length === 0 && !hasDoubts(i)).map((i) => i.id);

const count = (n: number, one: string) => `${n} ${one}${n === 1 ? '' : 's'}`;

/** One line about a job in the list. */
export function lineNote(i: BatchLine): string {
  if (i.state === 'queued') return i.note === '' ? 'Waiting its turn' : `Trying again soon. ${i.note}`;
  if (i.state === 'checking') return 'Writing the documents and reading the form';
  if (i.state === 'sending') return 'Sending now';
  if (i.state === 'approved') return 'Waiting to be sent';
  if (i.state === 'sent') return '';
  if (i.state !== 'review') return i.note;
  const open = openQuestions(i).length;
  if (open > 0) return `${count(open, 'question')} for you to answer`;
  const drafted = i.questions.filter((q) => q.drafted).length;
  const parts = [count(i.questions.length, 'answer')];
  if (drafted > 0) parts.push(`${drafted} written by CeeVee`);
  if (hasDoubts(i)) parts.push('open it to double-check');
  return parts.join(', ');
}

/** Why approved applications are not going out, or how they will. */
export function sendingNote(v: BatchView): string {
  const n = inGroup(v.items, 'going').length;
  if (n === 0) return '';
  if (v.paused) return 'Sending is paused.';
  if (v.waiting === 'day_full') return `Today's limit of ${v.per_day} is reached. The rest go out within a day.`;
  if (v.waiting === 'company_wait') return `You applied to these companies in the last ${count(v.company_days, 'day')}, so they wait.`;
  return `CeeVee sends these one at a time, at most ${v.per_day} a day. Keep your computer on; you can close the window.`;
}

/** A tick box is stored as "yes" or nothing. */
export const isTick = (q: BatchQuestion) => q.options.length === 1 && q.options[0] === 'yes';

/** The choices picked for a question that takes several, one a line in the answer. */
export const picked = (value: string) => value.split('\n').filter((v) => v !== '');

/** The answer after ticking or clearing one choice, in the order the form lists them. */
export function pickedText(q: BatchQuestion, value: string, option: string, on: boolean): string {
  const now = picked(value);
  return q.options.filter((o) => (o === option ? on : now.includes(o))).join('\n');
}

export function addedText(added: number, leftOut: string[]): string {
  const first = added === 0 ? 'Nothing was added to the batch.' : `Added ${count(added, 'job')} to the batch. CeeVee writes the documents and reads each form, then you approve them.`;
  return [first, ...leftOut].join(' ');
}

/** What writing the documents for several jobs costs, when the cloud writes them. Empty otherwise. */
export function documentsCost(jobs: number, v: AiView | null): string {
  if (!v) return '';
  const settings = v.settings as AiSettings_Serialize;
  const each = v.features.filter((f) => (f.feature === 'cover_letter' || f.feature === 'tailor') && usesCloud(settings, f.feature)).reduce((sum, f) => sum + f.credits, 0);
  if (each === 0) return '';
  return `Writing the documents for ${count(jobs, 'job')} uses about ${each * jobs} Turtle AI cloud credits.`;
}
