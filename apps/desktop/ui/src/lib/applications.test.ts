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
  excitement: 0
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
