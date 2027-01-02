import { commands } from './bindings';
import { stripThink } from './chat';
import { payNumber, splitList, type JobTypeForm } from './categories';

/** One line of the talk beside a form. */
export type FormTurn = { from_person: boolean; text: string };

/** What the chat did to a form. */
export type FormUpdate = { reply: string; values: Record<string, unknown>; changed: string[]; notes: string[] };

/** Ask the AI to fill a form from a message. Saves nothing. `values` is the form as it stands. */
export async function askForm(form: string, values: Record<string, unknown>, history: FormTurn[], message: string): Promise<FormUpdate | { error: string }> {
  try {
    const r = await commands.formChat(form, JSON.stringify(values), history, message);
    if (r.status !== 'ok') return { error: r.error };
    return { reply: stripThink(r.data.reply), values: JSON.parse(r.data.values_json), changed: r.data.changed, notes: r.data.notes };
  } catch (e) {
    return { error: `Running outside the desktop app: ${String(e)}` };
  }
}

/** The job type form as the plain values the chat reads and writes. */
export function jobTypeValues(f: JobTypeForm): Record<string, unknown> {
  return {
    name: f.name.trim(),
    titles: splitList(f.titles),
    keywords: splitList(f.keywords),
    locations: splitList(f.locations),
    avoid: splitList(f.avoid),
    remote_ok: f.remote_ok,
    remote_only: f.remote_only,
    min_pay: payNumber(f.min_pay)
  };
}

function words(v: unknown): string {
  return Array.isArray(v) ? v.filter((x) => typeof x === 'string').join(', ') : '';
}

/** The chat's values put back into the form's text boxes. Anything missing keeps what the form has. */
export function jobTypeFormFrom(values: Record<string, unknown>, now: JobTypeForm): JobTypeForm {
  const pay = typeof values.min_pay === 'number' ? values.min_pay : payNumber(now.min_pay);
  return {
    name: typeof values.name === 'string' ? values.name : now.name,
    titles: 'titles' in values ? words(values.titles) : now.titles,
    keywords: 'keywords' in values ? words(values.keywords) : now.keywords,
    locations: 'locations' in values ? words(values.locations) : now.locations,
    avoid: 'avoid' in values ? words(values.avoid) : now.avoid,
    remote_ok: typeof values.remote_ok === 'boolean' ? values.remote_ok : now.remote_ok,
    remote_only: typeof values.remote_only === 'boolean' ? values.remote_only : now.remote_only,
    min_pay: pay > 0 ? String(pay) : ''
  };
}

/** The last few turns, trimmed, to send with the next message. */
export function recent(turns: FormTurn[], max = 6): FormTurn[] {
  return turns.slice(-max);
}

/** The add-application form as plain values. */
export function applicationValues(f: { company: string; title: string; status: string }): Record<string, unknown> {
  return { company: f.company.trim(), title: f.title.trim(), status: f.status };
}

/** The chat's values put back into the add-application form. */
export function applicationFormFrom(values: Record<string, unknown>, now: { company: string; title: string; status: string }) {
  return {
    company: typeof values.company === 'string' ? values.company : now.company,
    title: typeof values.title === 'string' ? values.title : now.title,
    status: typeof values.status === 'string' && values.status !== '' ? values.status : now.status
  };
}

/** The fields of the add-job form. */
export type AddJobForm = { url: string; company: string; title: string; location: string; pay: string };

/** The add-job form as plain values the chat reads and writes. */
export function addJobValues(f: AddJobForm): Record<string, unknown> {
  return { url: f.url.trim(), company: f.company.trim(), title: f.title.trim(), location: f.location.trim(), pay: f.pay.trim() };
}

/** The chat's values put back into the add-job form. Anything missing keeps what the form has. */
export function addJobFormFrom(values: Record<string, unknown>, now: AddJobForm): AddJobForm {
  const text = (k: keyof AddJobForm) => (typeof values[k] === 'string' ? (values[k] as string) : now[k]);
  return { url: text('url'), company: text('company'), title: text('title'), location: text('location'), pay: text('pay') };
}

/** Talk kept for a form while the person visits other pages, so the chat is still there when they return. */
const kept = new Map<string, FormTurn[]>();
export const keptTurns = (form: string): FormTurn[] => kept.get(form) ?? [];
export const keepTurns = (form: string, turns: FormTurn[]) => void kept.set(form, turns);
