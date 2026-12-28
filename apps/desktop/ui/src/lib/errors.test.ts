import { describe, expect, it } from 'vitest';
import { plainError } from './errors';

const quiet = () => {};

describe('plainError', () => {
  it('turns the Chrome profile lock error into one plain sentence with a retry', () => {
    const raw = 'browser: Failed to create a ProcessSingleton for your profile directory. SingletonLock: File exists (17) /Users/x/Library/Application Support/studio.turtlebox.ceevee/browser-profile';
    const p = plainError(raw, quiet);
    expect(p.text).toBe("CeeVee's browser window is already open somewhere else. Close it, then try again.");
    expect(p.fix).toBe('retry');
    expect(p.text).not.toMatch(/Singleton|Library|browser:/);
  });
  it('logs the raw text, shows none of it', () => {
    const seen: string[] = [];
    const p = plainError('database: error returned from database: (code: 5) database is locked', (m) => seen.push(m));
    expect(seen[0]).toContain('database is locked');
    expect(p.text).not.toMatch(/code: 5/);
  });
  it('never shows long or file-path errors', () => {
    expect(plainError('x'.repeat(300), quiet).text).toMatch(/Something went wrong/);
    expect(plainError('io: No such file /tmp/a/b/c.txt', quiet).text).toMatch(/Something went wrong/);
  });
  it('keeps a short plain message and drops the prefix', () => {
    expect(plainError('invalid input: Pick a job first.', quiet).text).toBe('Pick a job first.');
  });
  it('offers Chrome when there is no browser, and says which article helps', () => {
    const p = plainError('invalid input: Install Google Chrome or Microsoft Edge to apply from CeeVee.', quiet);
    expect(p).toMatchObject({ fix: 'install-browser', fixLabel: 'Get Chrome', help: 'stopped-partway' });
  });
  it('always offers a fix', () => {
    expect(plainError('', quiet).fix).toBe('retry');
  });
});
