import { describe, expect, it } from 'vitest';
import { firstSteps, hasOwnResume, needsFirstSteps } from './first-steps';

const states = (f: Parameters<typeof firstSteps>[0]) => firstSteps(f).map((s) => s.state);

describe('first steps on the home page', () => {
  it('starts with the resume as the one to do now', () => {
    expect(states({ hasResume: false, jobTypes: 0, jobs: 0 })).toEqual(['current', 'todo', 'todo']);
    expect(firstSteps({ hasResume: false, jobTypes: 0, jobs: 0 })[0].action?.label).toBe('Upload resume');
  });

  it('moves on to the job type once the resume is in', () => {
    expect(states({ hasResume: true, jobTypes: 0, jobs: 0 })).toEqual(['done', 'current', 'todo']);
  });

  it('lets the job type come first', () => {
    expect(states({ hasResume: false, jobTypes: 1, jobs: 0 })).toEqual(['current', 'done', 'todo']);
  });

  it('shows the search running once both are set, with no button until then', () => {
    expect(firstSteps({ hasResume: true, jobTypes: 0, jobs: 0 })[2].action).toBeUndefined();
    const s = firstSteps({ hasResume: true, jobTypes: 2, jobs: 0 })[2];
    expect(s.state).toBe('current');
    expect(s.why).toMatch(/Searching now/);
    expect(firstSteps({ hasResume: true, jobTypes: 2, jobs: 5 })[2].state).toBe('done');
  });

  it('leads with the steps only until the resume and a job type are in', () => {
    expect(needsFirstSteps({ hasResume: false, jobTypes: 3, jobs: 9 })).toBe(true);
    expect(needsFirstSteps({ hasResume: true, jobTypes: 0, jobs: 0 })).toBe(true);
    expect(needsFirstSteps({ hasResume: true, jobTypes: 1, jobs: 0 })).toBe(false);
  });

  it('counts only the person\'s own resume, not one tailored for a job', () => {
    expect(hasOwnResume([])).toBe(false);
    expect(hasOwnResume([{ kind: 'tailored_resume', for_job: true }, { kind: 'cover_letter', for_job: false }])).toBe(false);
    expect(hasOwnResume([{ kind: 'base_resume', for_job: false }])).toBe(true);
  });
});

describe('step buttons', () => {
  it('open the form itself, except when the step is done and the button only shows it', () => {
    expect(firstSteps({ hasResume: false, jobTypes: 0, jobs: 0 }).map((s) => s.action?.opens)).toEqual(['resume_upload', 'new_job_type', undefined]);
    expect(firstSteps({ hasResume: true, jobTypes: 0, jobs: 0 })[0].action).toEqual({ label: 'See it', path: '/documents' });
  });
});
