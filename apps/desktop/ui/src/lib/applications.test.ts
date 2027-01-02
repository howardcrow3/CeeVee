import { describe, expect, it } from 'vitest';
import { applicationName, boardColumns, dayText, groupByStatus, importedText, interviewText, isDue, planText, starsText, statusLabel } from './applications';

const a = (id: number, status: string, company: string | null = 'Acme') => ({
  id,
  title: 'Engineer',
  company,
  url: null,
  status,
  applied_at: null,
  interview_at: '',
  deadline: '',
  follow_up_on: '',
  excitement: 0,
  origin: 'manual',
  review: 'confirmed',
  last_activity: '2026-12-10T10:00:00Z'
});

describe('applications', () => {
  it('groups in pipeline order and drops empty groups', () => {
    const g = groupByStatus([a(1, 'interview'), a(2, 'draft'), a(3, 'draft')]);
    expect(g.map((x) => x.status)).toEqual(['draft', 'interview']);
    expect(g[0].items).toHaveLength(2);
  });

  it('names an application', () => {
    expect(applicationName(a(1, 'draft'))).toBe('Engineer at Acme');
    expect(applicationName(a(1, 'draft', null))).toBe('Engineer');
  });

  it('labels statuses', () => {
    expect(statusLabel('screening')).toBe('Screening');
    expect(statusLabel('odd')).toBe('odd');
  });
});

describe('boardColumns', () => {
  it('has a column per open stage plus Closed, even when empty', () => {
    const cols = boardColumns([]);
    expect(cols.map((c) => c.label)).toEqual(['Draft', 'Applied', 'Screening', 'Interview', 'Offer', 'Closed']);
    expect(cols.every((c) => c.total === 0)).toBe(true);
  });
  it('puts ended applications in Closed', () => {
    const cols = boardColumns([a(1, 'rejected'), a(2, 'withdrawn'), a(3, 'offer')]);
    expect(cols.find((c) => c.key === 'closed')?.total).toBe(2);
    expect(cols.find((c) => c.key === 'offer')?.total).toBe(1);
  });
  it('shows the top cards and counts the rest, until expanded', () => {
    const many = [1, 2, 3, 4, 5, 6, 7].map((i) => a(i, 'sent'));
    const col = boardColumns(many, 5).find((c) => c.key === 'sent')!;
    expect(col.cards).toHaveLength(5);
    expect(col.more).toBe(2);
    const open = boardColumns(many, 5, new Set(['sent'])).find((c) => c.key === 'sent')!;
    expect(open.cards).toHaveLength(7);
    expect(open.more).toBe(0);
  });
});

import { dropStatus } from './applications';

describe('dropStatus', () => {
  it('moves a card to the column it lands on', () => expect(dropStatus('interview', 'sent')).toBe('interview'));
  it('ignores a drop on its own column', () => expect(dropStatus('sent', 'sent')).toBeNull());
  it('does not drop on Closed, where the reason matters', () => expect(dropStatus('closed', 'sent')).toBeNull());
});

describe('importedText', () => {
  it('says what an import did', () => {
    expect(importedText({ added: 1, existing: 0, skipped: 0 })).toBe('Added 1 application.');
    expect(importedText({ added: 12, existing: 3, skipped: 2 })).toBe('Added 12 applications, 3 already tracked, 2 skipped for a missing company or job title.');
  });
});

describe('interviewText', () => {
  it('reads the invitation time in words', () => {
    expect(interviewText('2026-12-03T17:00')).toBe('Interview Thu 3 Dec, 17:00');
    expect(interviewText('')).toBe('');
    expect(interviewText('soon')).toBe('');
  });
});

describe('plan fields', () => {
  it('writes dates in words and leaves out what is not set', () => {
    expect(dayText('2026-12-31')).toBe('31 Dec');
    expect(dayText('')).toBe('');
    expect(dayText('2026-13-01')).toBe('');
    expect(planText({ deadline: '2026-12-31', follow_up_on: '2026-12-10' })).toBe('Deadline 31 Dec · Follow up 10 Dec');
    expect(planText({ deadline: '', follow_up_on: '2026-12-10' })).toBe('Follow up 10 Dec');
    expect(planText({ deadline: '', follow_up_on: '' })).toBe('');
  });

  it('shows stars for 1 to 5 only', () => {
    expect(starsText(4)).toBe('★★★★☆');
    expect(starsText(0)).toBe('');
    expect(starsText(6)).toBe('');
  });

  it('knows when a date has come', () => {
    expect(isDue('2026-12-09', '2026-12-09')).toBe(true);
    expect(isDue('2026-12-08', '2026-12-09')).toBe(true);
    expect(isDue('2026-12-10', '2026-12-09')).toBe(false);
    expect(isDue('', '2026-12-09')).toBe(false);
  });
});

import { agoText, appliedText, cardTitle, columnHint, daysSince, matchesAttention, needsConfirm, needsYou, nextStep, sourceText, statusTone } from './applications';

describe('applications page helpers', () => {
  const now = new Date(2026, 11, 14, 12, 0, 0);
  it('says how long ago in plain words', () => {
    expect(agoText('2026-12-14T08:00:00', now)).toBe('today');
    expect(agoText('2026-12-13T08:00:00', now)).toBe('yesterday');
    expect(agoText('2026-12-11', now)).toBe('3 days ago');
    expect(agoText('2026-11-14', now)).toBe('4 weeks ago');
    expect(agoText('', now)).toBe('');
    expect(daysSince('nope', now)).toBeNull();
  });
  it('shows the applied date only once sent', () => {
    expect(appliedText({ ...a(1, 'sent'), applied_at: '2026-12-11' }, now)).toBe('Applied 3 days ago');
    expect(appliedText({ ...a(1, 'draft'), applied_at: '2026-12-11' }, now)).toBe('');
    expect(appliedText(a(1, 'sent'), now)).toBe('');
  });
  it('replaces the placeholder role', () => {
    expect(cardTitle({ ...a(1, 'sent'), title: 'Role not stated in email' })).toBe('Role not known yet');
    expect(cardTitle(a(1, 'sent'))).toBe('Engineer');
  });
  it('names the source and whether it needs a check', () => {
    expect(sourceText({ ...a(1, 'sent'), origin: 'email' })).toBe('Found in your email');
    expect(sourceText(a(1, 'sent'))).toBe('Added by you');
    expect(needsConfirm({ ...a(1, 'sent'), review: 'pending' })).toBe(true);
    expect(needsConfirm(a(1, 'sent'))).toBe(false);
  });
  it('picks the most useful next step', () => {
    expect(nextStep({ ...a(1, 'interview'), interview_at: '2026-12-16T10:00' }, '2026-12-14')).toMatch(/^Interview Wed 16 Dec/);
    expect(nextStep({ ...a(1, 'sent'), follow_up_on: '2026-12-10' }, '2026-12-14')).toBe('Follow up now (due 10 Dec)');
    expect(nextStep({ ...a(1, 'sent'), follow_up_on: '2026-12-20' }, '2026-12-14')).toBe('Follow up 20 Dec');
    expect(nextStep({ ...a(1, 'offer'), deadline: '2026-12-30' }, '2026-12-14')).toBe('Answer by 30 Dec');
    expect(nextStep(a(1, 'sent'), '2026-12-14')).toBe('Waiting to hear back');
    expect(nextStep(a(1, 'rejected'), '2026-12-14')).toBe('');
  });
  it('counts what needs attention and leaves out zeros', () => {
    const items = [
      { ...a(1, 'sent'), follow_up_on: '2026-12-01' },
      { ...a(2, 'interview'), interview_at: '2026-12-15T09:00' },
      { ...a(3, 'sent'), review: 'pending' },
      { ...a(4, 'rejected'), follow_up_on: '2026-12-01' }
    ];
    const n = needsYou(items, '2026-12-14');
    expect(n.map((x) => [x.key, x.count])).toEqual([['confirm', 1], ['followup', 1], ['interview', 1]]);
    expect(needsYou([a(1, 'sent')], '2026-12-14')).toEqual([]);
    // Each chip picks out exactly the applications it counted.
    for (const x of n) expect(items.filter((i) => matchesAttention(i, x.key, '2026-12-14')).length).toBe(x.count);
  });
  it('hints at what each column holds and tints statuses', () => {
    expect(columnHint('offer')).toBe('Offers to weigh');
    expect(columnHint('zzz')).toBe('');
    expect(statusTone('offer')).toBe('good');
    expect(statusTone('interview')).toBe('active');
    expect(statusTone('sent')).toBe('open');
    expect(statusTone('rejected')).toBe('ended');
  });
});

describe('application detail helpers', () => {
  it('writes a full date with its weekday', async () => {
    const { fullDateText } = await import('./applications');
    expect(fullDateText('2026-12-03T10:00:00Z')).toBe('Thu 3 Dec 2026');
    expect(fullDateText('')).toBe('');
    expect(fullDateText('nope')).toBe('');
  });
  it('describes a history step', async () => {
    const { stepText } = await import('./applications');
    expect(stepText({ from: null, to: 'draft', cause: 'manual' })).toBe('Started as Draft, by you');
    expect(stepText({ from: 'sent', to: 'interview', cause: 'email' })).toBe('Applied → Interview, from an email');
  });
});

describe('applicationFocus', () => {
  it('names the application, its documents and its latest emails', async () => {
    const { applicationFocus } = await import('./applications');
    const text = applicationFocus(
      { title: 'Analyst', company: 'Acme', status: 'interview' } as never,
      [{ subject: 'Interview invitation', from: 'hr@acme.com', received_at: '2026-12-05T09:00:00Z', summary: 'Asks for Friday' }],
      [{ title: 'Cover letter: Acme' }]
    );
    expect(text).toContain('Analyst at Acme (Interview)');
    expect(text).toContain('Cover letter: Acme');
    expect(text).toContain('Sat 5 Dec 2026 hr@acme.com: Interview invitation (Asks for Friday)');
  });
});
