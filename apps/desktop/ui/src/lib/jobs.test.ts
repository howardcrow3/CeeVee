import { describe, expect, it } from 'vitest';
import { byMatch, foundText, foundWithin, sortJobs, draftLabel, draftNote, fitWord, gapGroups, knownText, matchText, placeText, statusWord, placeCell, fitCell, sourceText, sourcesSummary, titleNeedsCheck, statusOf, statusLabel, loadSeen, saveSeen, jobsCsv, companyNames, payCell, payTitle } from './jobs';

describe('jobs helpers', () => {
  it('words the status', () => {
    expect(statusWord('saved')).toBe('Saved');
    expect(statusWord('new')).toBe('New');
  });
  it('formats the match', () => {
    expect(matchText(92.4)).toBe('92%');
    expect(matchText(null)).toBe('Not scored');
  });
  it('handles a missing location', () => {
    expect(placeText({ location: null })).toBe('Location not listed');
  });
});

describe('prepareSummary', () => {
  it('lists what is left for the person', async () => {
    const { prepareSummary } = await import('./jobs');
    const t = prepareSummary({ filled: 5, missing: ['Visa sponsorship'], resume: 'Base resume' });
    expect(t).toContain('Filled 5 fields');
    expect(t).toContain('Visa sponsorship');
    expect(t).toContain('press Submit yourself');
  });
  it('mentions the cover letter when one is attached', async () => {
    const { prepareSummary } = await import('./jobs');
    const t = prepareSummary({ filled: 2, missing: [], resume: 'Tailored', cover_letter: 'Letter for Acme' });
    expect(t).toContain('Cover letter attached: Letter for Acme.');
  });
  it('says when there was no resume', async () => {
    const { prepareSummary } = await import('./jobs');
    expect(prepareSummary({ filled: 1, missing: [], resume: null })).toContain('No resume was attached');
  });
});

describe('byMatch', () => {
  it('puts the best matches first and keeps ties in order', () => {
    const jobs = [
      { id: 1, score: 40 },
      { id: 2, score: null },
      { id: 3, score: 90 },
      { id: 4, score: 40 }
    ];
    expect(byMatch(jobs).map((j) => j.id)).toEqual([3, 1, 4, 2]);
  });
  it('clamps odd scores', () => {
    expect(matchText(250)).toBe('100%');
  });
});

describe('knownText', () => {
  it('says how many people you know', () => {
    expect(knownText(0)).toBe('');
    expect(knownText(1)).toBe('You know 1 person');
    expect(knownText(4)).toBe('You know 4 people');
  });
});

describe('drafts', () => {
  it('notes what to check', () => {
    expect(draftNote([])).toContain('matches');
    expect(draftNote(['Google', '40%'])).toBe(
      'Check these, they are not in your profile or the posting: Google, 40%.'
    );
    expect(draftLabel('cover_letter')).toBe('cover letter');
    expect(draftLabel('tailored_resume')).toBe('tailored resume');
  });
});

import { filterJobs } from './jobs';

describe('filterJobs', () => {
  const jobs = [
    { id: 1, title: 'Product Manager', company: 'Acme', location: 'Denver', state: 'new' },
    { id: 2, title: 'Designer', company: 'Globex', location: null, state: 'saved' }
  ];
  it('keeps everything with no filter', () => {
    expect(filterJobs(jobs, { state: 'all', text: '' })).toHaveLength(2);
  });
  it('filters by status', () => {
    expect(filterJobs(jobs, { state: 'saved', text: '' }).map((j) => j.title)).toEqual(['Designer']);
    expect(filterJobs(jobs, { state: 'new', text: '' }).map((j) => j.title)).toEqual(['Product Manager']);
  });
  it('matches every typed word across title, company and place', () => {
    expect(filterJobs(jobs, { state: 'all', text: 'acme denver' })).toHaveLength(1);
    expect(filterJobs(jobs, { state: 'all', text: 'acme tokyo' })).toHaveLength(0);
  });
});

import { selectedText, stepId, toggleAllIds, toggleId } from './jobs';

describe('selection', () => {
  it('adds and removes one id without changing the original', () => {
    const a = new Set([1]);
    const b = toggleId(a, 2);
    expect([...b].sort()).toEqual([1, 2]);
    expect([...a]).toEqual([1]);
    expect([...toggleId(b, 1)]).toEqual([2]);
  });
  it('selects all, then none', () => {
    const all = toggleAllIds(new Set(), [1, 2, 3]);
    expect(all.size).toBe(3);
    expect(toggleAllIds(all, [1, 2, 3]).size).toBe(0);
    expect(toggleAllIds(new Set(), []).size).toBe(0);
  });
  it('steps through the list and stops at the ends', () => {
    expect(stepId([4, 5, 6], null, 1)).toBe(4);
    expect(stepId([4, 5, 6], null, -1)).toBe(6);
    expect(stepId([4, 5, 6], 5, 1)).toBe(6);
    expect(stepId([4, 5, 6], 6, 1)).toBe(6);
    expect(stepId([4, 5, 6], 4, -1)).toBe(4);
    expect(stepId([], 1, 1)).toBeNull();
  });
  it('labels the bulk bar', () => expect(selectedText(3)).toBe('3 selected'));
});

import { jobsOfType } from './jobs';

describe('by job type', () => {
  const jobs = [
    { id: 1, title: 'PM', company: 'A', location: null, state: 'new' },
    { id: 2, title: 'Designer', company: 'B', location: null, state: 'new' }
  ];
  const matches = [{ job: 1, job_type: 10 }, { job: 2, job_type: 20 }];
  it('keeps only the jobs of the chosen type', () => {
    expect(filterJobs(jobs, { state: 'all', text: '', only: jobsOfType(matches, 20) }).map((j) => j.id)).toEqual([2]);
  });
  it('shows everything for all job types', () => {
    expect(jobsOfType(matches, null)).toBeNull();
    expect(filterJobs(jobs, { state: 'all', text: '', only: null })).toHaveLength(2);
  });
});

describe('fitWord', () => {
  it('names the three states', () => {
    expect(fitWord('strong')).toBe('Strong');
    expect(fitWord('possible')).toBe('Possible');
    expect(fitWord('skip')).toBe('Skip');
    expect(fitWord('')).toBe('Not scored');
  });
});

describe('gapGroups', () => {
  it('splits the resume check by what the person can do', () => {
    const g = gapGroups([
      { term: 'sql', status: 'profile' },
      { term: 'kubernetes', status: 'missing' },
      { term: 'python', status: 'shown' }
    ]);
    expect(g).toEqual({ add: ['sql'], ask: ['kubernetes'], covered: ['python'] });
  });
});

describe('byMatch and watched companies', () => {
  it('puts a watched company first at the same match', async () => {
    const { byMatch } = await import('./jobs');
    const out = byMatch([
      { id: 1, score: 70, watching: false },
      { id: 2, score: 70, watching: true },
      { id: 3, score: 80, watching: false }
    ]);
    expect(out.map((j) => j.id)).toEqual([3, 2, 1]);
  });
});

describe('found dates', () => {
  const now = new Date(2026, 11, 1, 15, 0, 0);
  const at = (y: number, m: number, d: number) => new Date(y, m, d, 9).toISOString();
  it('words when a job was found', () => {
    expect(foundText(at(2026, 11, 1), now)).toBe('Today');
    expect(foundText(at(2026, 10, 30), now)).toBe('Yesterday');
    expect(foundText(at(2026, 10, 27), now)).toBe('4 days ago');
    expect(foundText(at(2026, 10, 12), now)).toBe('Nov 12');
    expect(foundText(at(2025, 10, 12), now)).toBe('Nov 12, 2025');
    expect(foundText('', now)).toBe('Date not known');
  });
  it('filters by window', () => {
    expect(foundWithin(at(2026, 11, 1), 'today', now)).toBe(true);
    expect(foundWithin(at(2026, 10, 30), 'today', now)).toBe(false);
    expect(foundWithin(at(2026, 10, 26), 'week', now)).toBe(true);
    expect(foundWithin(at(2026, 10, 24), 'week', now)).toBe(false);
    expect(foundWithin(at(2026, 10, 5), 'month', now)).toBe(true);
    expect(foundWithin(at(2026, 9, 1), 'month', now)).toBe(false);
    expect(foundWithin('', 'any', now)).toBe(true);
    expect(foundWithin('', 'week', now)).toBe(false);
  });
  it('sorts by date found', () => {
    const jobs = [
      { id: 1, found: '2026-11-10T00:00:00Z', score: 90 },
      { id: 2, found: '2026-11-30T00:00:00Z', score: 10 },
      { id: 3, found: '2026-11-20T00:00:00Z', score: 50 }
    ];
    expect(sortJobs(jobs, 'newest').map((j) => j.id)).toEqual([2, 3, 1]);
    expect(sortJobs(jobs, 'oldest').map((j) => j.id)).toEqual([1, 3, 2]);
    expect(sortJobs(jobs, 'fit').map((j) => j.id)).toEqual([1, 3, 2]);
  });
});

import { startSummary } from './jobs';

describe('startSummary', () => {
  it('lists the drafts and the form result', () => {
    const r = { notes: ['Saved a cover letter in Documents.'], prepared: { message: '', filled: 3, missing: [], resume: 'Resume: PM', cover_letter: null }, prepare_error: null };
    const out = startSummary(r);
    expect(out[0]).toBe('Saved a cover letter in Documents.');
    expect(out[1]).toContain('Filled 3 fields.');
  });
  it('says why the form did not open', () => {
    expect(startSummary({ notes: [], prepared: null, prepare_error: 'Install Chrome' })).toEqual(['The form was not opened: Install Chrome']);
  });
});

describe('empty cells', () => {
  it('shows a dash instead of repeating "not listed"', () => {
    expect(placeCell({ location: null })).toBe('–');
    expect(placeCell({ location: '  ' })).toBe('–');
    expect(placeCell({ location: 'Remote' })).toBe('Remote');
    expect(fitCell('')).toBe('–');
    expect(fitCell('strong')).toBe('Strong');
  });
});

describe('sources', () => {
  it('names where a job came from', () => {
    expect(sourceText('email')).toBe('Gmail');
    expect(sourceText('manual')).toBe('Link you added');
    expect(sourceText('Greenhouse job board')).toBe('Greenhouse job board');
    expect(sourceText('indeed')).toBe('Search: indeed');
  });
  it('summarises the sources of a list', () => {
    expect(sourcesSummary([{ source: 'email' }, { source: 'email' }])).toBe('Found in your Gmail');
    expect(sourcesSummary([{ source: 'email' }, { source: 'manual' }])).toBe('Found in your Gmail and links you added');
    expect(sourcesSummary([])).toBe('');
  });
});

describe('titleNeedsCheck', () => {
  it('flags placeholder and company-only titles', () => {
    expect(titleNeedsCheck('Role not stated in email', 'OpenAI')).toBe(true);
    expect(titleNeedsCheck('Toptal Network', 'Toptal')).toBe(true);
    expect(titleNeedsCheck('', 'Acme')).toBe(true);
    expect(titleNeedsCheck('SVP, Product', 'Axios')).toBe(false);
    expect(titleNeedsCheck('Acme Senior Product Manager, Payments', 'Acme')).toBe(false);
  });
});

describe('status and seen', () => {
  it('is New until opened, then Saved or Seen', () => {
    expect(statusOf('saved', false)).toBe('new');
    expect(statusOf('saved', true)).toBe('saved');
    expect(statusOf('new', true)).toBe('seen');
    expect(statusLabel('seen')).toBe('Seen');
  });
  it('filters New by what has not been opened', () => {
    const jobs = [
      { id: 1, title: 'A', company: 'X', location: null, state: 'saved' },
      { id: 2, title: 'B', company: 'X', location: null, state: 'saved' }
    ];
    expect(filterJobs(jobs, { state: 'new', text: '', seen: new Set([1]) }).map((j) => j.id)).toEqual([2]);
  });
  it('keeps the seen ids', () => {
    const mem: Record<string, string> = {};
    const store = { getItem: (k: string) => mem[k] ?? null, setItem: (k: string, v: string) => void (mem[k] = v) };
    saveSeen(new Set([3, 4]), store);
    expect([...loadSeen(store)]).toEqual([3, 4]);
    expect(loadSeen({ getItem: () => 'oops' }).size).toBe(0);
  });
});

describe('pay cell', () => {
  it('shows a dash when the posting states no pay', () => {
    expect(payCell({ pay: '', pay_extras: '' })).toBe('–');
    expect(payTitle({ pay: '', pay_extras: '' })).toMatch(/does not state pay/);
  });
  it('shows plain salary without a plus', () => {
    expect(payCell({ pay: '$120k-$160k', pay_extras: '' })).toBe('$120k-$160k');
    expect(payTitle({ pay: '$120k-$160k', pay_extras: '' })).toMatch(/does not mention bonus/);
  });
  it('adds a plus and says what it is when there is more than salary', () => {
    expect(payCell({ pay: '$120k-$160k', pay_extras: 'bonus, equity' })).toBe('$120k-$160k +');
    expect(payTitle({ pay: '$120k-$160k', pay_extras: 'bonus, equity' })).toMatch(/plus bonus, equity/);
  });
});

describe('bulk helpers', () => {
  it('quotes CSV cells', () => {
    const csv = jobsCsv([{ title: 'VP, Product', company: 'Acme "Co"', location: null, state: 'saved', fit: 'strong', source: 'x', url: 'https://a', pay: '$200k-$240k', pay_extras: 'bonus' }]);
    expect(csv.split('\r\n')[1]).toBe('"VP, Product","Acme ""Co""",,Saved,$200k-$240k +,strong,x,https://a');
  });
  it('lists each company once', () => {
    expect(companyNames([{ company: 'A' }, { company: ' A ' }, { company: null }, { company: 'B' }])).toEqual(['A', 'B']);
  });
});
