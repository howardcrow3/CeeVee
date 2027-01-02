import { describe, expect, it } from 'vitest';
import type { AiView, BatchLine, BatchQuestion, BatchView } from './bindings';
import { addedText, documentsCost, GROUPS, inGroup, isTick, lineNote, pickedText, readyIds, sendingNote } from './batch';

const q = (o: Partial<BatchQuestion> = {}): BatchQuestion => ({ label: 'Why us?', required: true, options: [], several: false, agreement: false, answer: 'Maps.', unsupported: [], drafted: false, ...o });
const line = (id: number, state: string, o: Partial<BatchLine> = {}): BatchLine => ({ id, job_id: id, title: 'Analyst', company: 'Acme', url: '', state, note: '', maybe_sent: false, questions: [q()], documents: [], ...o });
const view = (items: BatchLine[], o: Partial<BatchView> = {}): BatchView => ({ items, paused: false, waiting: '', per_day: 10, company_days: 30, ...o });

describe('batch', () => {
  it('puts every state in one group', () => {
    const all = ['queued', 'checking', 'review', 'approved', 'sending', 'sent', 'needs_you', 'failed'].map((s, i) => line(i, s));
    expect(GROUPS.flatMap((g) => inGroup(all, g.group))).toHaveLength(all.length);
  });

  it('approves together only what is complete and has nothing to double-check', () => {
    const items = [line(1, 'review'), line(2, 'review', { questions: [q({ answer: ' ' })] }), line(3, 'review', { questions: [q({ answer: '', required: false })] }), line(4, 'sent'), line(5, 'review', { note: 'Your letter mentions 40%' }), line(6, 'review', { questions: [q({ unsupported: ['40%'] })] })];
    expect(readyIds(items)).toEqual([1, 3]);
  });

  it('says what each one waits for', () => {
    expect(lineNote(line(1, 'review', { questions: [q({ answer: '' })] }))).toBe('1 question for you to answer');
    expect(lineNote(line(1, 'review', { questions: [q({ drafted: true, unsupported: ['Maps'] }), q()] }))).toBe('2 answers, 1 written by CeeVee, open it to double-check');
    expect(lineNote(line(1, 'needs_you', { note: 'Sign in first.' }))).toBe('Sign in first.');
  });

  it('says why approved ones wait', () => {
    const items = [line(1, 'approved')];
    expect(sendingNote(view([]))).toBe('');
    expect(sendingNote(view(items, { paused: true }))).toBe('Sending is paused.');
    expect(sendingNote(view(items, { waiting: 'day_full' }))).toContain('limit of 10');
    expect(sendingNote(view(items, { waiting: 'company_wait' }))).toContain('30 days');
  });

  it('knows a tick box from a list, and reports jobs left out', () => {
    expect(isTick(q({ options: ['yes'] }))).toBe(true);
    expect(isTick(q({ options: ['Yes', 'No'] }))).toBe(false);
    expect(addedText(0, ['Analyst: you already applied for this job.'])).toBe('Nothing was added to the batch. Analyst: you already applied for this job.');
  });

  it('keeps several picked choices in the order of the form', () => {
    const several = q({ several: true, options: ['Dutch', 'English', 'French'] });
    const two = pickedText(several, pickedText(several, '', 'French', true), 'Dutch', true);
    expect(two).toBe('Dutch\nFrench');
    expect(pickedText(several, two, 'Dutch', false)).toBe('French');
    expect(pickedText(several, 'French', 'French', false)).toBe('');
  });

  it('says what the documents cost only when the cloud writes them', () => {
    const features = [{ feature: 'cover_letter', credits: 40 }, { feature: 'tailor', credits: 45 }, { feature: 'chat', credits: 2 }];
    const ai = (engine: string) => ({ settings: { engine, consented: true, cloud_features: ['cover_letter', 'tailor', 'chat'] }, features }) as unknown as AiView;
    expect(documentsCost(3, ai('cloud'))).toBe('Writing the documents for 3 jobs uses about 255 Turtle AI cloud credits.');
    expect(documentsCost(3, ai('local'))).toBe('');
    expect(documentsCost(3, null)).toBe('');
  });
});
