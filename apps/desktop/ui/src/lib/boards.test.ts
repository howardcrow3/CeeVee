import { describe, expect, it } from 'vitest';
import { searchSummary } from './boards';

describe('searchSummary', () => {
  it('uses plain counts', () => {
    expect(searchSummary({ boards_ok: 1, new: 1, failures: [] })).toBe(
      'Found 1 new job at 1 company.'
    );
    expect(searchSummary({ boards_ok: 3, new: 0, failures: ['x'] })).toBe(
      'Found 0 new jobs at 3 companies. 1 could not be read.'
    );
  });
  it('says how many jobs were left out', () => {
    expect(searchSummary({ boards_ok: 2, new: 1, filtered: 40, failures: [] })).toBe(
      'Found 1 new job at 2 companies. Left out 40 that fit none of your job types.'
    );
  });
});
