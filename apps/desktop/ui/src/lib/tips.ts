/**
 * The tips. Each shows once, at the moment it would save the person work; `when` says which moment, for the
 * reader and for the test that checks every tip is used. All of them are also listed in the Help panel.
 * The rules for showing one are in `tips.svelte.ts`.
 *
 * `text` is written like a help article: bold only for words on screen in CeeVee.
 */
export type Tip = { id: string; about: string; text: string; article: string; when: string };

export const tips = [
  { id: 'ask-best', about: 'Home', article: 'ask-ceevee', when: 'Home is opened with jobs in the list', text: 'Ask chat "Which jobs match me best?" and it names them.' },
  { id: 'keeps-searching', about: 'Home', article: 'background-searches', when: 'Home is opened on a second day', text: 'You can close the window and CeeVee keeps searching. Pause it from its icon in the menu bar or system tray.' },
  { id: 'backup-folder', about: 'Home', article: 'back-up', when: 'Home is opened after a week, with backups still in the usual folder', text: 'Keep your backups on another drive or in a cloud folder, in case this computer fails. Choose where in **Settings**, **Backups**.' },

  { id: 'describe-type', about: 'Job types and companies', article: 'chat-fills-forms', when: 'A new job type is opened', text: 'You can describe it in chat instead: "product manager jobs in Denver or remote, at least 120k".' },
  { id: 'firm-rules', about: 'Job types and companies', article: 'fit', when: 'A second job type is added', text: '**Lowest yearly pay** and **Only remote jobs** are firm rules. A job that breaks one is left out, however good the rest is.' },
  { id: 'words-to-avoid', about: 'Job types and companies', article: 'no-jobs', when: 'Five jobs are deleted', text: 'Seeing the same wrong jobs? Open the job type and add a word from their titles under **Words to avoid**.' },
  { id: 'watch-several', about: 'Job types and companies', article: 'watch-company', when: 'A second company is added by hand', text: 'Add several companies at once by telling chat "watch Stripe and Figma".' },
  { id: 'careers-link', about: 'Job types and companies', article: 'board-not-read', when: 'A company is added and no job board is found', text: 'No job board found? Press **Paste careers link** beside the company and paste the address of its jobs page.' },
  { id: 'job-alerts', about: 'Job types and companies', article: 'email-alerts', when: 'The inbox is opened with an account connected', text: 'Turn on job alert emails at Indeed or LinkedIn, and CeeVee adds the jobs in them for you.' },

  { id: 'list-keys', about: 'Jobs', article: 'long-list', when: 'Ten jobs are opened', text: 'Go faster with the keyboard: the arrow keys or J and K move, X ticks a job and Enter opens it.' },
  { id: 'select-range', about: 'Jobs', article: 'long-list', when: 'Several jobs are ticked', text: 'Hold Shift with the arrow keys to select several jobs in a row. Ctrl+A, or Cmd+A on a Mac, selects every job shown.' },
  { id: 'tick-several', about: 'Jobs', article: 'long-list', when: 'Three jobs are deleted one at a time', text: 'Tick a few jobs to save, delete or start applications for all of them together.' },
  { id: 'found-today', about: 'Jobs', article: 'long-list', when: 'The list has over 100 jobs', text: 'Long list? Choose **Found today** above it to see only what is new.' },
  { id: 'paste-link', about: 'Jobs', article: 'add-a-job', when: 'A job is typed in without a link', text: 'Paste a link to the job, here or in chat, and CeeVee fills in the rest.' },
  { id: 'check-resume', about: 'Jobs', article: 'tailor-resume', when: 'A strong fit is opened', text: 'Press **Check my resume** on a job to see what the posting asks for that your resume does not mention.' },

  { id: 'save-answers', about: 'Applying', article: 'application-answers', when: 'A form is filled in with questions left over', text: 'Save your answers to common questions in **Profile**, and CeeVee can use them on every form.' },
  { id: 'fill-this-page', about: 'Applying', article: 'extension-problems', when: 'A posting is opened with the extension connected', text: 'No **Fill with CeeVee** button on a form? Click the CeeVee icon in your browser and press **Fill this page**.' },

  { id: 'chat-letter', about: 'Documents', article: 'cover-letter', when: 'A cover letter is opened', text: 'Tell chat what to change in a letter, such as "make the opening shorter and warmer".' },
  { id: 'every-version', about: 'Documents', article: 'edit-documents', when: 'Chat rewrites a document', text: 'Every version is kept. Press **Undo** to go back to the one before.' },

  { id: 'drag-card', about: 'Applications and email', article: 'applications', when: 'The board is opened with applications on it', text: 'Drag a card to another column to change its status.' },
  { id: 'follow-up', about: 'Applications and email', article: 'applications', when: 'An application has had no news for a week and has no follow-up date', text: 'Set a **Follow up** date in the **Table**, so an application does not go quiet without you noticing.' },
  { id: 'interview-calendar', about: 'Applications and email', article: 'interviews', when: 'An application has an interview time', text: 'Press **Add to Google Calendar** in the interview guide, or **Other calendar** for any other one. Check the time zone against the email.' },
  { id: 'practice', about: 'Applications and email', article: 'interviews', when: 'An application is at the interview stage', text: 'Press **Open the guide** on the application for what the company does, who you will meet, likely questions with feedback on your answers, and what to ask.' },

  { id: 'import-people', about: 'Network', article: 'import-contacts', when: 'A strong fit is opened, after the resume tip', text: 'Import your LinkedIn connections on **Network**, and **Find an introduction** on a job shows who you know there.' }
] as const satisfies readonly Tip[];

export type TipId = (typeof tips)[number]['id'];

/** What is remembered between visits. Days are local, `YYYY-MM-DD`. */
export type TipMemory = { on: boolean; seen: string[]; last: string; since: string };

export const localDay = (d = new Date()): string => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;

/** Whole days from one local day to another. */
export const daysBetween = (from: string, to: string): number => Math.round((Date.parse(to) - Date.parse(from)) / 86_400_000) || 0;

/** Whether a tip may show now: tips are on, Setup is over, none is showing, none showed today, and this one is new. */
export function mayShow(id: string, m: TipMemory, now: { today: string; setupFinished: boolean; showing: boolean }): boolean {
  return m.on && now.setupFinished && !now.showing && m.last !== now.today && !m.seen.includes(id);
}

export function readMemory(raw: string | null, today: string): TipMemory {
  const fresh: TipMemory = { on: true, seen: [], last: '', since: today };
  try {
    const v = JSON.parse(raw ?? 'null');
    if (!v || typeof v !== 'object') return fresh;
    return {
      on: v.on !== false,
      seen: Array.isArray(v.seen) ? v.seen.filter((x: unknown) => typeof x === 'string') : [],
      last: typeof v.last === 'string' ? v.last : '',
      since: typeof v.since === 'string' && v.since ? v.since : today
    };
  } catch {
    return fresh;
  }
}
