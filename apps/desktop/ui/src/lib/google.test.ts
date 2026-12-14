import { describe, expect, it } from 'vitest';
import { GOOGLE_UNVERIFIED, unverifiedHeadsUp } from './google';

describe('unverified-app heads-up', () => {
  it('is on until Google verifies CeeVee', () => {
    expect(GOOGLE_UNVERIFIED).toBe(true);
    expect(unverifiedHeadsUp()).not.toBeNull();
  });
  it('tells people how to get past the screen', () => {
    expect(unverifiedHeadsUp(true)?.steps).toContain('Go to CeeVee (unsafe)');
  });
  it('disappears when the flag is off', () => {
    expect(unverifiedHeadsUp(false)).toBeNull();
  });
});
