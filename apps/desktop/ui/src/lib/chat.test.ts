import { describe, expect, it } from 'vitest';
import { sections } from './nav';
import { settingsTabs } from './settings';
import { RESUME_ACCEPT } from './resume-upload';
import { stripThink, buildPrompt, contextChip, contextSummary, friendlyError, suggestions, type ChatContext } from './chat';

const ctx: ChatContext = {
  jobs: [
    { id: 1, title: 'PM', company: 'Acme', score: 90, state: 'new' },
    { id: 2, title: 'Designer', company: null, score: 70, state: 'saved' },
    { id: 3, title: 'Writer', company: 'Globex', score: null, state: 'new' }
  ],
  applications: [
    { id: 4, title: 'PM', company: 'Acme', status: 'sent' },
    { id: 5, title: 'Dev', company: 'Initech', status: 'sent' },
    { id: 6, title: 'Lead', company: 'Hooli', status: 'interview' }
  ],
  jobTypes: [
    { name: 'Product', active: true },
    { name: 'Old', active: false }
  ],
  waiting: 1
};

describe('chat', () => {
  it('summarizes the search from facts only', () => {
    const s = contextSummary(ctx);
    expect(s).toContain('Job types: Product.');
    expect(s).toContain('Jobs found: 3 (2 new, 1 saved).');
    expect(s).toContain('PM at Acme (90%); Designer (70%)');
    expect(s).toContain('Applications: 3 (2 applied, 1 interview).');
    expect(s).toContain('1 item is waiting for approval.');
  });
  it('says so when nothing is set up', () => {
    const s = contextSummary({ jobs: [], applications: [], jobTypes: [], waiting: 0 });
    expect(s).toContain('No job types are set up yet.');
    expect(s).toContain('No applications are tracked yet.');
  });
  it('builds a prompt with recent turns only and the new question last', () => {
    const history = Array.from({ length: 14 }, (_, i) => ({ role: i % 2 ? 'assistant' : 'user', text: `turn ${i}` })) as never;
    const p = buildPrompt('Facts here', history, 'What now?');
    expect(p).toContain('Facts here');
    expect(p).not.toContain('turn 3');
    expect(p).toContain('turn 4');
    expect(p).toContain('turn 13');
    expect(p.trimEnd().endsWith('CeeVee:')).toBe(true);
    expect(p).toContain('Person: What now?');
  });
  it('clips very long turns', () => {
    expect(buildPrompt('f', [], 'x'.repeat(2000)).length - buildPrompt('f', [], '').length).toBeLessThan(700);
  });
  it('labels what the assistant sees', () => {
    expect(contextChip(ctx)).toBe('Sees 3 jobs, 3 applications');
  });
  it('detects a missing model', () => {
    expect(friendlyError('Download the model in Settings first.').needsModel).toBe(true);
    expect(friendlyError('boom')).toEqual({ text: 'boom', needsModel: false });
  });
  it('suggests only what applies', () => {
    expect(suggestions({ jobs: [], applications: [], jobTypes: [], waiting: 0 })).toEqual(['What can you help me with?']);
    expect(suggestions(ctx)).toHaveLength(4);
  });
});

import { focusLine, jobFocus } from './chat';

describe('focus', () => {
  it('adds nothing when nothing is open', () => expect(focusLine('  ')).toBe(''));
  it('names what the person is looking at', () => expect(focusLine('the job PM')).toContain('looking at: the job PM'));
  it('describes a job with company and match', () =>
    expect(jobFocus({ id: 1, title: 'PM', company: 'Acme', score: 89.6, state: 'new' })).toBe('the job PM at Acme (new, 90% match)'));
  it('copes with a missing company and score', () =>
    expect(jobFocus({ id: 2, title: 'PM', company: null, score: null, state: 'saved' })).toBe('the job PM (saved)'));
});

import { actionNotes, wantsAction, wantsNewApplication, wantsNewJobType, wantsProfileUpdate, profileEntryKind } from './chat';

describe('actions', () => {
  it('sends change requests to the agent', () => {
    expect(wantsAction('Add a job type for product managers')).toBe(true);
    expect(wantsAction('turn off my design job type')).toBe(true);
    expect(wantsAction('Start looking for remote designer jobs')).toBe(true);
  });
  it('keeps questions on the plain path', () => {
    expect(wantsAction('Which jobs match me best?')).toBe(false);
    expect(wantsAction('What job types do I have?')).toBe(false);
  });
  it('lists what happened and what waits', () => {
    expect(actionNotes(['Added the job type X'], 2)).toEqual(['Added the job type X', '2 changes are waiting for your approval']);
    expect(actionNotes([], 0)).toEqual([]);
    expect(actionNotes([], 1)).toEqual(['1 change is waiting for your approval']);
  });
});

describe('new job types go to the form', () => {
  it('sends requests to add one to the form', () => {
    expect(wantsNewJobType('Add a job type for product managers')).toBe(true);
    expect(wantsNewJobType('Start looking for remote designer jobs')).toBe(true);
  });
  it('leaves switching one on or off to the agent', () => {
    expect(wantsNewJobType('turn off my design job type')).toBe(false);
    expect(wantsNewJobType('Which jobs match me best?')).toBe(false);
  });
});

describe('new applications go to the form', () => {
  it('catches "I applied" and "track an application"', () => {
    expect(wantsNewApplication('I applied to Acme as a product manager')).toBe(true);
    expect(wantsNewApplication('Please track an application at Globex')).toBe(true);
    expect(wantsNewApplication('How are my applications going?')).toBe(false);
  });
});

describe('natural answers', () => {
  it('speaks to the person and asks for real names', () => {
    const p = buildPrompt('f', [], 'q');
    expect(p).toContain('say "you" and "your"');
    expect(p).toContain('name the actual ones');
  });
  it('lists applications, not just counts', () => {
    const s = contextSummary(ctx);
    expect(s).toContain('Applications listed: PM at Acme (applied); Dev at Initech (applied); Lead at Hooli (interview).');
  });
  it('does not claim there are no job types when jobs exist', () => {
    const s = contextSummary({ ...ctx, jobTypes: [] });
    expect(s).not.toContain('No job types');
  });
  it('strips reasoning', () => {
    expect(stripThink('<think>\nthe user asks\n</think>\n\nYou have 3 jobs.')).toBe('You have 3 jobs.');
    expect(stripThink('<think>unfinished')).toBe('');
    expect(stripThink('plan</think>Hi')).toBe('Hi');
    expect(stripThink('Plain.')).toBe('Plain.');
  });
});

import { jobLinkIn } from './chat';

describe('job links go to the add-job form', () => {
  it('takes a bare link or one with an add/apply request', () => {
    expect(jobLinkIn('https://jobs.lever.co/acme/123')).toBe('https://jobs.lever.co/acme/123');
    expect(jobLinkIn('Please add this job https://acme.com/careers/pm, thanks.')).toBe('https://acme.com/careers/pm');
    expect(jobLinkIn('apply to https://acme.com/j/1')).toBe('https://acme.com/j/1');
  });
  it('leaves questions and messages without a link alone', () => {
    expect(jobLinkIn('what do you think of https://acme.com/j/1')).toBeNull();
    expect(jobLinkIn('add a job type for designers')).toBeNull();
  });
});

describe('the app map in the prompt', () => {
  const p = buildPrompt('f', [], 'where do I put my resume');
  it('names every page in the left navigation', () => {
    for (const s of sections) expect(p).toContain(s.label);
  });
  it('names every settings tab', () => {
    for (const t of settingsTabs) expect(p).toContain(t.label);
  });
  it('lists the resume file types the upload really accepts', () => {
    for (const ext of ['.pdf', '.docx', '.txt', '.md']) expect(RESUME_ACCEPT).toContain(ext);
    for (const kind of ['PDF', 'DOCX', '.txt', '.md']) expect(p).toContain(kind);
  });
  it('keeps the model from inventing screens', () => {
    expect(p).toContain('There is no page called "My Profile"');
    expect(p).toContain('Never mention a page, tab, menu or button that is not in the app map');
  });
});

describe('wantsProfileUpdate', () => {
  it('catches details about the person', () => {
    for (const m of ['My phone number is 614-555-0100', 'Update my headline to Senior analyst', 'Add Python to my skills', 'I moved to Denver', 'change my email']) {
      expect(wantsProfileUpdate(m), m).toBe(true);
    }
  });
  it('leaves other messages alone', () => {
    for (const m of ['What jobs fit me?', 'Add a job type for designers', 'How do I update the app?', 'hello']) {
      expect(wantsProfileUpdate(m), m).toBe(false);
    }
  });
});

describe('profileEntryKind', () => {
  it('spots a job and a school', () => {
    expect(profileEntryKind('I worked at Northfield as a senior analyst from 2021 to 2024')).toBe('job');
    expect(profileEntryKind('I started a new job at Acme')).toBe('job');
    expect(profileEntryKind('I graduated from Ohio State with a B.S. in engineering')).toBe('school');
  });
  it('ignores other messages', () => {
    for (const m of ['What jobs fit me?', 'Add a job type for designers', 'hello', 'I applied to Acme']) {
      expect(profileEntryKind(m), m).toBeNull();
    }
  });
});
