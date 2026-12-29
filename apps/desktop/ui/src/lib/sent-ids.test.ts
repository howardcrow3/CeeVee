import { describe, expect, it } from 'vitest';
import { sentIds } from './jobs';

describe('jobs sent from the browser', () => {
  it('reads the ids in the link, and ignores anything else', () => {
    expect(sentIds('?sent=3,12')).toEqual(new Set([3, 12]));
    expect(sentIds('?sent=')).toEqual(new Set());
    expect(sentIds('?sent=x,-1,2')).toEqual(new Set([2]));
    expect(sentIds('?open=4')).toBeNull();
  });
});
