import { describe, expect, it } from 'vitest';
import { parseTime, scheduleLabel, sizeLabel, timeValue, whenLabel } from './backups';

describe('backup labels', () => {
  it('formats local times without shifting time zones', () => {
    expect(whenLabel('2026-12-13T02:00:00')).toMatch(/Sun, Dec 13, 2026,? (at )?2:00\s?AM/);
    expect(whenLabel(null)).toBe('');
    expect(whenLabel('soon')).toBe('soon');
  });
  it('formats sizes', () => {
    expect(sizeLabel(512)).toBe('512 bytes');
    expect(sizeLabel(2048)).toBe('2 KB');
    expect(sizeLabel(3 * 1024 * 1024)).toBe('3.0 MB');
    expect(sizeLabel(null)).toBe('');
  });
  it('describes each schedule, defaulting to Sunday', () => {
    const s = { frequency: 'weekly', weekday: 0, dayOfMonth: 1, hour: 2, minute: 0 };
    expect(scheduleLabel(s)).toBe('Every Sunday at 2:00 AM');
    expect(scheduleLabel({ ...s, weekday: 3, hour: 22, minute: 15 })).toBe('Every Wednesday at 10:15 PM');
    expect(scheduleLabel({ ...s, frequency: 'daily' })).toBe('Every day at 2:00 AM');
    expect(scheduleLabel({ ...s, frequency: 'monthly', dayOfMonth: 15 })).toBe('On day 15 of every month at 2:00 AM');
    expect(scheduleLabel({ ...s, frequency: 'off' })).toContain('Back up now');
  });
  it('round-trips the time input', () => {
    expect(timeValue(2, 0)).toBe('02:00');
    expect(parseTime('23:30')).toEqual({ hour: 23, minute: 30 });
    expect(parseTime('24:00')).toBeNull();
    expect(parseTime('')).toBeNull();
  });
});
