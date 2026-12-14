/** The steps on the empty home page that get a new person to their first matched jobs. */

export type FirstStepId = 'resume' | 'job_type' | 'search';
export type FirstStepState = 'done' | 'current' | 'todo';

export type FirstStep = {
  id: FirstStepId;
  title: string;
  why: string;
  state: FirstStepState;
  /** The button that does the step; none for the search, which runs by itself. */
  action?: { label: string; path: '/documents' | '/job-types' | '/jobs'; /** What the page opens on arrival, so the button lands on the form itself. */ opens?: OpenForm };
};

/** A form the next page opens straight away. */
export type OpenForm = 'resume_upload' | 'new_job_type';

export type FirstStepFacts = { hasResume: boolean; jobTypes: number; jobs: number };

/** The three steps, with the first one not done marked as the one to do now. */
export function firstSteps(f: FirstStepFacts): FirstStep[] {
  const done: Record<FirstStepId, boolean> = {
    resume: f.hasResume,
    job_type: f.jobTypes > 0,
    search: f.jobs > 0
  };
  const order: FirstStepId[] = ['resume', 'job_type', 'search'];
  const current = order.find((id) => !done[id]);
  const state = (id: FirstStepId): FirstStepState => (done[id] ? 'done' : id === current ? 'current' : 'todo');
  const searchReady = done.resume && done.job_type;
  return [
    { id: 'resume', title: 'Add your resume', why: 'CeeVee scores every job against it.', state: state('resume'), action: done.resume ? { label: 'See it', path: '/documents' } : { label: 'Upload resume', path: '/documents', opens: 'resume_upload' } },
    { id: 'job_type', title: 'Choose a job type', why: 'The role, place and pay you are looking for.', state: state('job_type'), action: { label: done.job_type ? 'Add another' : 'Add job type', path: '/job-types', opens: 'new_job_type' } },
    {
      id: 'search',
      title: 'CeeVee searches for you',
      why: done.search ? 'New matches land in Jobs, best fit first.' : searchReady ? 'Searching now. Matches show up in Jobs.' : 'Starts by itself once steps 1 and 2 are done.',
      state: done.search ? 'done' : searchReady ? 'current' : 'todo',
      action: done.search || searchReady ? { label: 'Open Jobs', path: '/jobs' } : undefined
    }
  ];
}

/** True while the home page should lead with the steps instead of the chat. */
export function needsFirstSteps(f: FirstStepFacts): boolean {
  return !f.hasResume || f.jobTypes === 0;
}

/** True when any of these documents is the person's own resume (not one written for a job). */
export function hasOwnResume(docs: { kind: string; for_job: boolean }[]): boolean {
  return docs.some((d) => !d.for_job && (d.kind === 'base_resume' || d.kind === 'resume_variant'));
}
