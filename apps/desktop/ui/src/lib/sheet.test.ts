import { describe, expect, it } from 'vitest';
import { addLabel, canPick, columnName, defaultPicked, fileProblem, progressMeta, statusWord, toggle, toneOf, watchLabel, whyNotPick } from './sheet';
import type { SheetJob } from './bindings';

const job = (over: Partial<SheetJob>): SheetJob => ({
  index: 0, row: 2, company: 'Acme', title: 'PM', location: '', url: 'https://x.test/1', known: false,
  status: 'live', note: '', keep_url: 'https://x.test/1', selected: true, ...over
});

describe('sheet import helpers', () => {
  it('refuses files that are not a list', () => {
    expect(fileProblem('jobs.xlsx', 1000)).toBeNull();
    expect(fileProblem('JOBS.CSV', 1000)).toBeNull();
    expect(fileProblem('resume.pdf', 1000)).toMatch(/xlsx and .csv/);
    expect(fileProblem('jobs.xlsx', 9 * 1024 * 1024)).toMatch(/too large/);
  });
  it('words each check result and tones it', () => {
    expect(statusWord('expired')).toBe('Closed or gone');
    expect(statusWord('repaired')).toBe('Link repaired');
    expect(toneOf('live')).toBe('ok');
    expect(toneOf('unchecked')).toBe('warn');
    expect(toneOf('expired')).toBe('bad');
    expect(toneOf('waiting')).toBe('idle');
  });
  it('ticks what the check kept', () => {
    const jobs = [job({ index: 0 }), job({ index: 1, selected: false }), job({ index: 2 })];
    expect([...defaultPicked(jobs)]).toEqual([0, 2]);
    const s = toggle(new Set([0]), 1);
    expect([...s]).toEqual([0, 1]);
    expect([...toggle(s, 0)]).toEqual([1]);
  });
  it('labels the buttons', () => {
    expect(addLabel(0)).toBe('Add jobs');
    expect(addLabel(1)).toBe('Add 1 job');
    expect(addLabel(5)).toBe('Add 5 jobs');
    expect(watchLabel(1)).toBe('Watch 1 company');
    expect(watchLabel(3)).toBe('Watch 3 companies');
    expect(progressMeta(12, 35)).toBe('12 of 35 links checked');
  });
  it('says why a row cannot be ticked', () => {
    expect(canPick(job({}))).toBe(true);
    expect(whyNotPick(job({ known: true }))).toMatch(/Already/);
    expect(canPick(job({ status: 'waiting' }))).toBe(false);
    expect(whyNotPick(job({ status: 'no_link' }))).toMatch(/no link/);
    expect(canPick(job({ status: 'expired' }))).toBe(true);
  });
  it('names columns by letter', () => {
    expect(columnName(['Company', 'Title'], 1)).toBe('B: Title');
    expect(columnName(['Company'], 3)).toBe('D: (blank)');
  });
});
