import { describe, expect, it } from 'vitest';
import type { ApplicationLine, Interviewer, QuestionLine } from './bindings';
import { answered, blankRow, daysText, fitsText, giveIds, namesText, nextWithGuide, orMake, peopleValues, rowsFor, rowsFromChat, whenText, withBlank } from './guide';

const app = (id: number, more = {}) => ({ id, title: 'Analyst', company: 'Acme', status: 'interview', interview_at: '', ...more }) as ApplicationLine;
const fact = (text: string) => ({ text, job: 'Analyst, Acme', years: '2020' });
const q = (text: string, answer = '') => ({ question: 'Q', why: '', fact: fact(text), story: '', answer, feedback: '' }) as QuestionLine;
const kept = (id: number, name: string, role = ''): Interviewer => ({ id, name, role }) as Interviewer;

describe('when the interview is', () => {
  it('says the time and how far off it is', () => {
    expect(whenText('2027-01-12T10:00')).toBe('Tue 12 Jan, 10:00');
    expect(daysText('2027-01-12T10:00', '2027-01-06')).toBe('In 6 days');
    expect(daysText('2027-01-12T10:00', '2027-01-12')).toBe('Today');
    expect(daysText('2027-01-12T10:00', '2027-01-11')).toBe('Tomorrow');
    expect(daysText('2027-01-12T10:00', '2027-01-15')).toBe('3 days ago');
    expect(daysText('', '2027-01-15')).toBe('');
  });
  it('picks the soonest one still to come that has a guide', () => {
    const apps = [app(1, { interview_at: '2027-02-01T10:00' }), app(2, { interview_at: '2027-01-12T10:00' }), app(3, { interview_at: '2027-01-02T10:00' }), app(4, { interview_at: '2027-01-08T10:00' }), app(5, { interview_at: '2027-01-07T10:00', status: 'rejected' })];
    expect(nextWithGuide(apps, [1, 2, 3, 5], '2027-01-06')?.id).toBe(2);
    expect(nextWithGuide(apps, [], '2027-01-06')).toBeNull();
  });
  it('starts writing when there is no guide yet', () => {
    expect(orMake(4, [4])).toBe('');
    expect(orMake(4, [])).toBe('&make=1');
  });
});

describe('questions and stories', () => {
  it('counts written answers and says which questions a story fits', () => {
    const list = [q('a', 'x'), q('b', ' '), q('a')];
    expect(answered(list)).toBe(1);
    expect(fitsText({ title: '', tell: '', fact: fact('a') }, list)).toBe('Fits questions 1 and 3');
    expect(fitsText({ title: '', tell: '', fact: fact('b') }, list)).toBe('Fits question 2');
    expect(fitsText({ title: '', tell: '', fact: fact('c') }, list)).toBe('');
  });
});

describe('the people you will meet', () => {
  it('names one, two or many', () => {
    expect(namesText(['Dana'])).toBe('Dana');
    expect(namesText(['Dana', 'Luis'])).toBe('Dana and Luis');
    expect(namesText(['Dana', 'Luis', 'Kim'])).toBe('Dana and 2 others');
  });
  it('always has one empty row, and known rows keep their key', () => {
    const rows = rowsFor([kept(1, 'Dana')], []);
    expect(rows.map((r) => r.name)).toEqual(['Dana', '']);
    expect(rowsFor([kept(1, 'Dana Reed')], rows).map((r) => r.key)).toEqual(rows.map((r) => r.key));
    expect(withBlank(rows)).toBe(rows);
    rows[1].name = 'Luis';
    expect(withBlank(rows)).toHaveLength(3);
  });
  it('gives new rows their ids, also when typing went on meanwhile', () => {
    const sent = [{ ...blankRow(), id: 1, name: 'Dana' }, { ...blankRow(), name: 'Luis' }, { ...blankRow(), name: 'Kim' }];
    const now = [...sent.map((r) => ({ ...r })), { ...blankRow(), name: 'Ana' }];
    expect(giveIds(now, sent, [kept(1, 'Dana'), kept(7, 'Luis'), kept(8, 'Kim')]).map((r) => r.id)).toEqual([1, 7, 8, null]);
  });
  it('reads and writes them for the chat', () => {
    const rows = rowsFor([kept(1, 'Dana Reed', 'Director, Product'), kept(2, 'Luis')], []);
    expect(peopleValues(rows)).toEqual({ people: ['Dana Reed, Director, Product', 'Luis'] });
    const next = rowsFromChat({ people: ['dana reed', 'Kim Lee, Engineer'] }, rows);
    expect(next.map((r) => [r.id, r.name, r.role])).toEqual([[1, 'dana reed', 'Director, Product'], [null, 'Kim Lee', 'Engineer'], [null, '', '']]);
    expect(rowsFromChat({}, rows)).toBe(rows);
  });
});
