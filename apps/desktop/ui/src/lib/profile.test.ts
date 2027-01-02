import { describe, expect, it } from 'vitest';
import { answersFrom, answerValues, blankEntry, blankProfile, chatEntryValues, entryFrom, isEmpty, joinNames, profileFrom, profileGaps, profileOpening, profileValues, splitNames, usedBy } from './profile';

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
  it('reads a job from the chat and keeps what it did not mention', () => {
    const now = { ...blankEntry(), title: 'Analyst', location: 'Dayton' };
    const out = entryFrom({ organization: 'Northfield', start_date: '2021-03', bullets: ['Built dashboards'], title: 7 }, now);
    expect(out).toMatchObject({ title: 'Analyst', organization: 'Northfield', location: 'Dayton', start_date: '2021-03', bullets: ['Built dashboards'] });
  });
  it('gives the chat only the fields a school has', () => {
    expect(Object.keys(chatEntryValues('school', blankEntry()))).toEqual(['title', 'organization', 'start_date', 'end_date']);
    expect(Object.keys(chatEntryValues('job', blankEntry()))).toEqual(['title', 'organization', 'location', 'start_date', 'end_date', 'bullets']);
  });
  it('asks about the biggest gap first and stops when the profile is complete', () => {
    const p = blankProfile();
    expect(profileGaps(p)).toMatch(/full name/);
    const job = { ...blankEntry(), title: 'Analyst' };
    const full = { ...p, full_name: 'Ana', email: 'a@b.co', phone: '1', location: 'Dayton', headline: 'Analyst', experience: [job], education: [job], skills: ['SQL'], summary: 's', links: ['x'] };
    expect(profileGaps({ ...full, experience: [] })).toMatch(/recent job/);
    expect(profileGaps({ ...full, skills: [] })).toMatch(/skills/);
    expect(profileGaps(full)).toBeNull();
    expect(profileOpening(p)).toMatch(/kept as you go/);
    expect(profileOpening(full)).toMatch(/complete/);
  });
});

describe('common application questions', () => {
  const list = [
    { id: 'race', label: 'Race', hint: '', options: ['Asian', 'Prefer not to answer'], value: '' },
    { id: 'gender', label: 'Gender', hint: '', options: ['Man', 'Woman'], value: 'Woman' }
  ];
  it('reads unanswered as Not answered for the chat', () => {
    expect(answerValues(list)).toEqual({ answer_race: 'Not answered', answer_gender: 'Woman' });
  });
  it('takes only real choices from the chat and never invents one', () => {
    const out = answersFrom({ answer_race: 'Prefer not to answer', answer_gender: 'Purple' }, list);
    expect(out.map((a) => a.value)).toEqual(['Prefer not to answer', 'Woman']);
    expect(answersFrom({ answer_gender: 'Not answered' }, list)[1].value).toBe('');
    expect(answersFrom({}, list)).toEqual(list);
  });
});
