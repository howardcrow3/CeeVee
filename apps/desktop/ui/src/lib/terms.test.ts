import { beforeEach, describe, expect, it } from 'vitest';
import { acceptTerms, termsAccepted, TERMS_VERSION } from './terms';

const store = new Map<string, string>();
beforeEach(() => {
  store.clear();
  (globalThis as unknown as { localStorage: Storage }).localStorage = {
    getItem: (k: string) => store.get(k) ?? null,
    setItem: (k: string, v: string) => void store.set(k, v)
  } as Storage;
});

describe('terms', () => {
  it('asks until accepted', () => {
    expect(termsAccepted()).toBe(false);
    acceptTerms();
    expect(termsAccepted()).toBe(true);
  });
  it('asks again when the terms change', () => {
    store.set('ceevee.termsAccepted', 'older');
    expect(termsAccepted()).toBe(false);
    expect(TERMS_VERSION).not.toBe('older');
  });
});
