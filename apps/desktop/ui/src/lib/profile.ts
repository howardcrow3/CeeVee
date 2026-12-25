import type { AnswerView, ProfileEntryView, ProfileUse, ProfileView } from './bindings';

/** The parts of the profile, in the order the page shows them. */
export const sectionIds = ['contact', 'headline', 'summary', 'experience', 'education', 'skills', 'links'] as const;
export type SectionId = (typeof sectionIds)[number];

export function blankProfile(): ProfileView {
  return { full_name: '', headline: '', email: '', phone: '', location: '', summary: '', links: [], experience: [], education: [], skills: [] };
}

export function blankEntry(): ProfileEntryView {
  return { title: '', organization: '', location: '', start_date: '', end_date: '', bullets: [] };
}

/** One text box of comma-separated names, as a list. */
export function splitNames(text: string): string[] {
  return text
    .split(/[,\n]/)
    .map((x) => x.trim())
    .filter(Boolean);
}

export function joinNames(list: string[]): string {
  return list.join(', ');
}

/** The chat's fields as plain values: what the chat reads and writes for the profile form. */
export function profileValues(p: ProfileView): Record<string, unknown> {
  return {
    full_name: p.full_name.trim(),
    headline: p.headline.trim(),
    email: p.email.trim(),
    phone: p.phone.trim(),
    location: p.location.trim(),
    summary: p.summary.trim(),
    links: p.links.map((l) => l.trim()).filter(Boolean),
    skills: p.skills.map((s) => s.trim()).filter(Boolean)
  };
}

function words(v: unknown): string[] | null {
  return Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : null;
}

/** The chat's values put back into the profile. Anything the chat did not mention stays as it is,
 * and so do the work history and education, which the chat does not edit. */
export function profileFrom(values: Record<string, unknown>, now: ProfileView): ProfileView {
  const text = (k: 'full_name' | 'headline' | 'email' | 'phone' | 'location' | 'summary') => (typeof values[k] === 'string' ? (values[k] as string) : now[k]);
  return {
    ...now,
    full_name: text('full_name'),
    headline: text('headline'),
    email: text('email'),
    phone: text('phone'),
    location: text('location'),
    summary: text('summary'),
    links: words(values.links) ?? now.links,
    skills: words(values.skills) ?? now.skills
  };
}

/** A part of the profile with a heading and a line about it. */
export const sectionInfo: Record<SectionId, { title: string; blurb: string }> = {
  contact: { title: 'Contact', blurb: 'Name, email, phone and place. Printed at the top of every resume.' },
  headline: { title: 'Headline', blurb: 'One line under your name.' },
  summary: { title: 'Summary', blurb: 'A few sentences about your work. Resumes open with it.' },
  experience: { title: 'Work history', blurb: 'Jobs, newest first. Tailored resumes pick the bullets that fit each job.' },
  education: { title: 'Education', blurb: 'Schools and degrees.' },
  skills: { title: 'Skills', blurb: 'Tools, languages and strengths. Used to match you to jobs.' },
  links: { title: 'Links', blurb: 'LinkedIn, GitHub or a portfolio.' }
};

/** "Used in 2 documents: Base resume, Letter" or the reason none do. */
export function usedBy(use: ProfileUse | undefined): string {
  const docs = use?.documents ?? [];
  if (docs.length === 0) return 'Not used in any document yet.';
  const names = docs.slice(0, 3).map((d) => d.title);
  const more = docs.length > 3 ? ` and ${docs.length - 3} more` : '';
  return `Used in ${docs.length === 1 ? '1 document' : `${docs.length} documents`}: ${names.join(', ')}${more}.`;
}

/** True when there is nothing on the profile yet, so the page can offer the quick ways to fill it. */
export function isEmpty(p: ProfileView): boolean {
  return p.full_name.trim() === '' && p.experience.length === 0 && p.education.length === 0 && p.skills.length === 0 && p.summary.trim() === '';
}

/** Which list a draft entry belongs to. */
export type EntryKind = 'job' | 'school';

/** The chat's form for each kind of entry. */
export const entryForm: Record<EntryKind, string> = { job: 'profile_job', school: 'profile_school' };

/** One job or school as the plain values the chat reads and writes. */
export function entryValues(e: ProfileEntryView): Record<string, unknown> {
  return {
    title: e.title.trim(),
    organization: e.organization.trim(),
    ...('location' in e ? { location: e.location.trim() } : {}),
    start_date: e.start_date.trim(),
    end_date: e.end_date.trim(),
    bullets: e.bullets.map((b) => b.trim()).filter(Boolean)
  };
}

/** The values the chat uses for a job or school: schools have no place or bullets. */
export function chatEntryValues(kind: EntryKind, e: ProfileEntryView): Record<string, unknown> {
  const v = entryValues(e);
  if (kind === 'school') {
    delete v.location;
    delete v.bullets;
  }
  return v;
}

/** The chat's values put back into a job or school. Anything not mentioned stays as it is. */
export function entryFrom(values: Record<string, unknown>, now: ProfileEntryView): ProfileEntryView {
  const text = (k: 'title' | 'organization' | 'location' | 'start_date' | 'end_date') => (typeof values[k] === 'string' ? (values[k] as string) : now[k]);
  return {
    title: text('title'),
    organization: text('organization'),
    location: text('location'),
    start_date: text('start_date'),
    end_date: text('end_date'),
    bullets: words(values.bullets) ?? now.bullets
  };
}

/** What the chat should ask next to fill the biggest gap in the profile, or null when it is complete. */
export function profileGaps(p: ProfileView): string | null {
  if (p.full_name.trim() === '') return 'What is your full name?';
  if (p.email.trim() === '' || p.phone.trim() === '') return 'What email address and phone number should go on your resumes?';
  if (p.location.trim() === '') return 'Where are you based? A city and state is enough.';
  if (p.headline.trim() === '') return 'What is your current or target job title? It goes in one line under your name.';
  if (p.experience.length === 0) return 'Tell me about your most recent job: the title, the company, when you started and ended, and a few things you did there.';
  if (p.education.length === 0) return 'Where did you study? Give me the school, the degree and the year.';
  if (p.skills.length === 0) return 'Which skills, tools and languages do you know best?';
  if (p.summary.trim() === '') return 'Want a short summary at the top of your resume? Tell me what you are best at and I will write it.';
  if (p.links.length === 0) return 'Do you have a LinkedIn, GitHub or portfolio link to add?';
  return null;
}

/** The first thing the chat says on the Profile page. */
export function profileOpening(p: ProfileView): string {
  const next = profileGaps(p);
  if (next === null) return 'Your profile looks complete. Tell me anything you want to add or change, and I will update the form. Your changes are kept as you go.';
  return `I will help you fill in your profile by chatting. I fill in the form as we go, and your changes are kept as you go. ${next}`;
}

/** What the chat calls a common question the person has not answered. */
export const NOT_ANSWERED = 'Not answered';

/** The common application questions as chat values: `answer_<id>`, "Not answered" until given. */
export function answerValues(list: AnswerView[]): Record<string, unknown> {
  return Object.fromEntries(list.map((a) => [`answer_${a.id}`, a.value === '' ? NOT_ANSWERED : a.value]));
}

/** The chat's values put back into the answers. Only a real choice counts; anything else, and
 * anything the chat did not mention, stays as it is, so a question is never answered by a guess. */
export function answersFrom(values: Record<string, unknown>, now: AnswerView[]): AnswerView[] {
  return now.map((a) => {
    const v = values[`answer_${a.id}`];
    if (typeof v !== 'string') return a;
    if (v === NOT_ANSWERED) return { ...a, value: '' };
    return a.options.includes(v) ? { ...a, value: v } : a;
  });
}
