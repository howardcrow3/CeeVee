import { describe, expect, it } from 'vitest';
import { accountHeader, themeChoices } from './account-menu';

describe('account header', () => {
  it('uses the profile name and prefers the Google address', () => {
    expect(accountHeader(' Howard Crow ', 'h@work.test', 'h@gmail.test')).toEqual({ initial: 'H', name: 'Howard Crow', email: 'h@gmail.test' });
  });
  it('falls back to the profile email, then to a generic label', () => {
    expect(accountHeader('Ada', 'ada@x.test', undefined).email).toBe('ada@x.test');
    expect(accountHeader('', '', undefined)).toEqual({ initial: 'C', name: 'Your account', email: '' });
    expect(accountHeader('', 'z@x.test', undefined).initial).toBe('Z');
  });
  it('names every theme button', () => {
    expect(themeChoices.map((t) => t.value)).toEqual(['system', 'light', 'dark']);
    expect(themeChoices.every((t) => t.label.length > 0)).toBe(true);
  });
});
