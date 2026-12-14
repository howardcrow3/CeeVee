import { describe, expect, it } from 'vitest';
import { blankProfile, isEmpty, joinNames, profileFrom, profileValues, splitNames, usedBy } from './profile';

describe('profile', () => {
  it('splits and joins names', () => {
    expect(splitNames('SQL, Python,\n Go ,')).toEqual(['SQL', 'Python', 'Go']);
    expect(joinNames(['SQL', 'Go'])).toBe('SQL, Go');
  });
  it('reads the chat values back without touching work history', () => {
    const now = { ...blankProfile(), full_name: 'Ana', experience: [{ title: 'Analyst', organization: '', location: '', start_date: '', end_date: '', bullets: [] }] };
    const out = profileFrom({ phone: '614', skills: ['SQL'], headline: 5 }, now);
    expect(out.phone).toBe('614');
    expect(out.skills).toEqual(['SQL']);
    expect(out.full_name).toBe('Ana');
    expect(out.headline).toBe('');
    expect(out.experience).toHaveLength(1);
  });
  it('hands the chat the form fields and no more', () => {
    expect(Object.keys(profileValues(blankProfile()))).toEqual(['full_name', 'headline', 'email', 'phone', 'location', 'summary', 'links', 'skills']);
  });
  it('says which documents use a part', () => {
    expect(usedBy(undefined)).toBe('Not used in any document yet.');
    const d = (id: number, title: string) => ({ id, title, kind: 'base_resume' });
    expect(usedBy({ section: 'skills', documents: [d(1, 'A')] })).toBe('Used in 1 document: A.');
    expect(usedBy({ section: 'skills', documents: [d(1, 'A'), d(2, 'B'), d(3, 'C'), d(4, 'D')] })).toBe('Used in 4 documents: A, B, C and 1 more.');
  });
  it('knows an empty profile', () => {
    expect(isEmpty(blankProfile())).toBe(true);
    expect(isEmpty({ ...blankProfile(), skills: ['SQL'] })).toBe(false);
  });
});
