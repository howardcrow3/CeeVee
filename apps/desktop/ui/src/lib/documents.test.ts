import { describe, expect, it } from 'vitest';
import { defaultPrompt, describeEdit, isResume, jobName, kindLabel, shelf, starter, tabOf } from './documents';

describe('documents', () => {
  it('names kinds in plain words', () => {
    expect(kindLabel('cover_letter')).toBe('Cover letter');
    expect(kindLabel('tailored_resume')).toBe('Tailored resume');
    expect(kindLabel('odd')).toBe('odd');
  });
  it('knows which kinds are resumes', () => {
    expect(isResume('base_resume')).toBe(true);
    expect(isResume('resume_variant')).toBe(true);
    expect(isResume('tailored_resume')).toBe(true);
    expect(isResume('cover_letter')).toBe(false);
  });
  it('starts resumes with valid JSON', () => {
    expect(() => JSON.parse(starter('base_resume'))).not.toThrow();
    expect(starter('cover_letter')).toBe('');
  });
});

describe('describeEdit', () => {
  it('says when a change is saved cleanly', () => {
    expect(describeEdit({ applied: true, flagged: [] })).toContain('new version');
  });
  it('lists what was held back', () => {
    const t = describeEdit({ applied: false, flagged: ['40', 'Initech'] });
    expect(t).toContain('Held back');
    expect(t).toContain('Initech');
  });
  it('warns when flagged changes were accepted', () => {
    expect(describeEdit({ applied: true, flagged: ['40'] })).toContain('Check these');
  });
});

describe('documents home page', () => {
  const docs = [
    { id: 1, kind: 'base_resume', title: 'My resume', for_job: false },
    { id: 2, kind: 'tailored_resume', title: 'Resume: Acme, Designer', for_job: true },
    { id: 3, kind: 'cover_letter', title: 'Cover letter: Acme, Designer', for_job: true },
    { id: 4, kind: 'email', title: 'Reply', for_job: false }
  ];
  it('files each kind on its shelf', () => {
    expect(tabOf('base_resume')).toBe('resume');
    expect(tabOf('resume_variant')).toBe('resume');
    expect(tabOf('cover_letter')).toBe('cover_letter');
    expect(tabOf('email')).toBe('email');
  });
  it('splits master copies from per-job copies', () => {
    const r = shelf(docs, 'resume');
    expect(r.mine.map((d) => d.id)).toEqual([1]);
    expect(r.perJob.map((d) => d.id)).toEqual([2]);
    expect(shelf(docs, 'cover_letter').perJob.map((d) => d.id)).toEqual([3]);
  });
  it('shows the job, not the document type, in a per-job title', () => {
    expect(jobName('Cover letter: Acme, Designer')).toBe('Acme, Designer');
    expect(jobName('Plain')).toBe('Plain');
  });
  it('starts the AI box with a plain request', () => {
    expect(defaultPrompt('cover_letter', 'Acme, Designer')).toBe('Write a cover letter for Acme, Designer');
    expect(defaultPrompt('tailored_resume', '')).toBe('Tailor my resume for the job I pick');
  });
});
