import { beforeEach, describe, expect, it, vi } from 'vitest';

const backend = vi.hoisted(() => ({ saved: null as string | null, fail: false }));
vi.mock('$lib/bindings', () => ({
  commands: {
    termsAcceptedVersion: async () => {
      if (backend.fail) throw new Error('no backend');
      return { status: 'ok', data: backend.saved };
    },
    acceptTerms: async (v: string) => {
      backend.saved = v;
      return { status: 'ok', data: null };
    }
  }
}));

import { acceptTerms, syncTerms, termsAccepted, TERMS_VERSION } from './terms';

const store = new Map<string, string>();
beforeEach(() => {
  store.clear();
  backend.saved = null;
  backend.fail = false;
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
  it('asks again when the terms change', async () => {
    store.set('ceevee.termsAccepted', 'older');
    backend.saved = 'older';
    expect(termsAccepted()).toBe(false);
    expect(await syncTerms()).toBe(false);
    expect(TERMS_VERSION).not.toBe('older');
  });
  it('saves the acceptance in the data folder', async () => {
    acceptTerms();
    await Promise.resolve();
    expect(backend.saved).toBe(TERMS_VERSION);
  });
  it('does not ask again after an update empties the webview storage', async () => {
    backend.saved = TERMS_VERSION;
    expect(termsAccepted()).toBe(false);
    expect(await syncTerms()).toBe(true);
    expect(termsAccepted()).toBe(true);
  });
  it('copies an earlier local acceptance into the data folder once', async () => {
    store.set('ceevee.termsAccepted', TERMS_VERSION);
    expect(await syncTerms()).toBe(true);
    expect(backend.saved).toBe(TERMS_VERSION);
  });
  it('falls back to the local copy without a backend', async () => {
    backend.fail = true;
    expect(await syncTerms()).toBe(false);
    store.set('ceevee.termsAccepted', TERMS_VERSION);
    expect(await syncTerms()).toBe(true);
  });
});
