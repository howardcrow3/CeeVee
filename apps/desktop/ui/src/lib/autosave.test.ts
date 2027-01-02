import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { Autosave } from './autosave.svelte';

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

describe('Autosave', () => {
  it('waits for a pause, then saves once', async () => {
    const save = vi.fn().mockResolvedValue(null);
    const a = new Autosave(save, 500);
    a.touch();
    await vi.advanceTimersByTimeAsync(300);
    a.touch();
    await vi.advanceTimersByTimeAsync(300);
    expect(save).not.toHaveBeenCalled();
    expect(a.state).toBe('pending');
    await vi.advanceTimersByTimeAsync(300);
    expect(save).toHaveBeenCalledTimes(1);
    expect(a.state).toBe('saved');
  });

  it('keeps the error and saves again only on retry', async () => {
    const save = vi.fn().mockResolvedValueOnce('Disk full').mockResolvedValue(null);
    const a = new Autosave(save, 100);
    a.touch();
    await vi.advanceTimersByTimeAsync(200);
    expect(a.state).toBe('error');
    expect(a.error).toBe('Disk full');
    await vi.advanceTimersByTimeAsync(5000);
    expect(save).toHaveBeenCalledTimes(1);
    await a.retry();
    expect(a.state).toBe('saved');
    expect(a.error).toBe('');
  });

  it('turns a thrown error into a message', async () => {
    const a = new Autosave(() => Promise.reject(new Error('offline')), 10);
    a.touch();
    await vi.advanceTimersByTimeAsync(20);
    expect(a.state).toBe('error');
    expect(a.error).toContain('offline');
  });

  it('saves again when a change lands during a save', async () => {
    let n = 0;
    let release: () => void = () => {};
    const save = vi.fn(() => (++n === 1 ? new Promise<null>((r) => (release = () => r(null))) : Promise.resolve(null)));
    const a = new Autosave(save, 10);
    a.touch();
    await vi.advanceTimersByTimeAsync(20);
    expect(a.state).toBe('saving');
    a.touch();
    await vi.advanceTimersByTimeAsync(20);
    release();
    await vi.advanceTimersByTimeAsync(20);
    expect(save).toHaveBeenCalledTimes(2);
    expect(a.state).toBe('saved');
  });

  it('flush saves at once', async () => {
    const save = vi.fn().mockResolvedValue(null);
    const a = new Autosave(save, 10_000);
    a.touch();
    await a.flush();
    expect(save).toHaveBeenCalledTimes(1);
  });
});
