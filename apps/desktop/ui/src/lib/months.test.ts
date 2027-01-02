import { describe, expect, it } from 'vitest';
import { formatMonth, parseMonth, yearChoices } from './months';

describe('months', () => {
  it('reads the common ways a date is written', () => {
    expect(parseMonth('2021-03')).toEqual({ year: '2021', month: '03' });
    expect(parseMonth('2021-3')).toEqual({ year: '2021', month: '03' });
    expect(parseMonth('March 2021')).toEqual({ year: '2021', month: '03' });
    expect(parseMonth('Sept 2020')).toEqual({ year: '2020', month: '09' });
    expect(parseMonth('06/2024')).toEqual({ year: '2024', month: '06' });
    expect(parseMonth('2018')).toEqual({ year: '2018', month: '' });
    expect(parseMonth('')).toEqual({ year: '', month: '' });
  });
  it('leaves what it cannot read alone', () => {
    expect(parseMonth('Present')).toBeNull();
    expect(parseMonth('2021-13')).toBeNull();
  });
  it('stores month and year, or year alone, never a month alone', () => {
    expect(formatMonth({ year: '2021', month: '03' })).toBe('2021-03');
    expect(formatMonth({ year: '2021', month: '' })).toBe('2021');
    expect(formatMonth({ year: '', month: '03' })).toBe('');
  });
  it('offers recent years first', () => {
    const ys = yearChoices(new Date('2026-12-15'));
    expect(ys[0]).toBe('2031');
    expect(ys).toContain('1960');
  });
});
