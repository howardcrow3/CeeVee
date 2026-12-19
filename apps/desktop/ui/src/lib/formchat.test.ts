import { describe, expect, it } from 'vitest';
import { blankForm } from './categories';
import { applicationFormFrom, applicationValues, jobTypeFormFrom, jobTypeValues, recent } from './formchat';

describe('chat to form', () => {
  it('reads the form as plain values', () => {
    const v = jobTypeValues({ ...blankForm(), name: ' PM ', titles: 'product manager, analyst', min_pay: '$120k' });
    expect(v).toEqual({ name: 'PM', titles: ['product manager', 'analyst'], keywords: [], locations: [], avoid: [], remote_ok: true, remote_only: false, min_pay: 120000 });
  });

  it('puts the chat values back into the boxes', () => {
    const now = { ...blankForm(), name: 'Mine', locations: 'Denver' };
    const f = jobTypeFormFrom({ name: 'Mine', titles: ['product manager', 'analyst'], remote_only: true, min_pay: 120000 }, now);
    expect(f.titles).toBe('product manager, analyst');
    expect(f.remote_only).toBe(true);
    expect(f.min_pay).toBe('120000');
    // A field the chat did not send is left as the person has it.
    expect(f.locations).toBe('Denver');
  });

  it('round trips through values', () => {
    const f = { ...blankForm(), name: 'x', titles: 'a, b', avoid: 'intern', min_pay: '95000', remote_only: true };
    expect(jobTypeFormFrom(jobTypeValues(f), blankForm())).toEqual(f);
  });

  it('keeps only the latest turns', () => {
    const t = Array.from({ length: 9 }, (_, i) => ({ from_person: true, text: String(i) }));
    expect(recent(t)).toHaveLength(6);
    expect(recent(t)[0].text).toBe('3');
  });
});

describe('applications', () => {
  it('round trips and keeps what the chat left out', () => {
    const now = { company: 'Acme', title: '', status: 'sent' };
    expect(applicationValues({ ...now, title: ' PM ' })).toEqual({ company: 'Acme', title: 'PM', status: 'sent' });
    expect(applicationFormFrom({ title: 'Analyst', status: 'interview' }, now)).toEqual({ company: 'Acme', title: 'Analyst', status: 'interview' });
  });
});

import { addJobFormFrom, addJobValues } from './formchat';

describe('add-job form', () => {
  const now = { url: 'https://a.com/1', company: 'Acme', title: 'PM', location: '', pay: '' };
  it('reads and writes plain values', () => {
    expect(addJobValues({ ...now, company: ' Acme ' })).toEqual({ url: 'https://a.com/1', company: 'Acme', title: 'PM', location: '', pay: '' });
  });
  it('keeps what the chat did not mention', () => {
    expect(addJobFormFrom({ title: 'Senior PM', pay: 5 }, now)).toEqual({ ...now, title: 'Senior PM' });
  });
});
