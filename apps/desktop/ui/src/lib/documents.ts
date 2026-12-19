export const docKinds = [
  { value: 'cover_letter', label: 'Cover letter' },
  { value: 'base_resume', label: 'Base resume' },
  { value: 'resume_variant', label: 'Resume variant' },
  { value: 'email', label: 'Email' }
];

const labels: Record<string, string> = {
  ...Object.fromEntries(docKinds.map((k) => [k.value, k.label])),
  tailored_resume: 'Tailored resume'
};

export function kindLabel(kind: string): string {
  return labels[kind] ?? kind;
}

/** Resumes are stored as JSON; letters and emails as plain text. */
export function isResume(kind: string): boolean {
  return kind.endsWith('resume') || kind === 'resume_variant';
}

/** The starting text for a new document of this kind. */
export function starter(kind: string): string {
  return isResume(kind) ? '{\n  "basics": { "name": "" },\n  "work": []\n}' : '';
}

/** What to tell the user after they asked the assistant for a change. */
export function describeEdit(r: { applied: boolean; flagged: string[] }): string {
  if (r.applied && r.flagged.length === 0) return 'Done. It is saved as a new version, so Undo brings the old text back.';
  if (r.applied) return `Saved as a new version, as you asked. Check these, they were not in the original: ${r.flagged.join(', ')}.`;
  return `Held back, nothing was saved. The change adds things that were not in your document or your request: ${r.flagged.join(', ')}.`;
}

/** The three shelves on the Documents home page. */
export const docTabs = [
  { id: 'resume', label: 'Resumes' },
  { id: 'cover_letter', label: 'Cover letters' },
  { id: 'email', label: 'Emails' }
] as const;
export type DocTab = (typeof docTabs)[number]['id'];

export function tabOf(kind: string): DocTab {
  if (kind === 'cover_letter') return 'cover_letter';
  if (kind === 'email') return 'email';
  return 'resume';
}

type Line = { id: number; kind: string; title: string; for_job: boolean };

/** Documents on one shelf, split into the ones you keep (master copies) and the ones written for a job. */
export function shelf<T extends Line>(docs: T[], tab: DocTab): { mine: T[]; perJob: T[] } {
  const here = docs.filter((d) => tabOf(d.kind) === tab);
  return { mine: here.filter((d) => !d.for_job), perJob: here.filter((d) => d.for_job) };
}

/** "Cover letter: Acme, Designer" becomes "Acme, Designer". */
export function jobName(title: string): string {
  const i = title.indexOf(': ');
  return i < 0 ? title : title.slice(i + 2);
}

/** What the Documents page says a shelf is for. */
export function tabBlurb(tab: DocTab): string {
  if (tab === 'resume') return 'Your resume is the master copy. When you apply, CeeVee makes a tailored copy for that job and keeps it with the job.';
  if (tab === 'cover_letter') return 'A cover letter is written for one job. Pick the job and CeeVee drafts it; you change it by chatting or typing.';
  return 'Replies to recruiters. CeeVee drafts them from your Inbox; they are kept here too.';
}

/** The sentence the AI box starts with. */
export function defaultPrompt(kind: string, jobLabel: string): string {
  const what = kind === 'tailored_resume' ? 'Tailor my resume' : 'Write a cover letter';
  return jobLabel === '' ? `${what} for the job I pick` : `${what} for ${jobLabel}`;
}
