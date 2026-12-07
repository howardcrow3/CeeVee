/** Labels for the Backups settings panel. Times from the app are local, `YYYY-MM-DDTHH:MM:SS`. */

export const WEEKDAYS = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];

/** "Sun, Dec 13, 2026, 2:00 AM". */
export function whenLabel(local: string | null | undefined): string {
  if (!local) return '';
  const m = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})/.exec(local);
  if (!m) return local;
  const d = new Date(+m[1], +m[2] - 1, +m[3], +m[4], +m[5]);
  return d.toLocaleString('en-US', {
    weekday: 'short',
    month: 'short',
    day: 'numeric',
    year: 'numeric',
    hour: 'numeric',
    minute: '2-digit'
  });
}

export function sizeLabel(bytes: number | null | undefined): string {
  if (bytes == null) return '';
  if (bytes < 1024) return `${bytes} bytes`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export type Schedule = { frequency: string; weekday: number; dayOfMonth: number; hour: number; minute: number };

/** "Every Sunday at 2:00 AM" and the like. */
export function scheduleLabel(s: Schedule): string {
  const time = new Date(2000, 0, 1, s.hour, s.minute).toLocaleTimeString('en-US', { hour: 'numeric', minute: '2-digit' });
  if (s.frequency === 'off') return 'Off. CeeVee backs up only when you press Back up now.';
  if (s.frequency === 'daily') return `Every day at ${time}`;
  if (s.frequency === 'monthly') return `On day ${s.dayOfMonth} of every month at ${time}`;
  return `Every ${WEEKDAYS[s.weekday] ?? 'Sunday'} at ${time}`;
}

/** "02:00" for a time input. */
export function timeValue(hour: number, minute: number): string {
  return `${String(hour).padStart(2, '0')}:${String(minute).padStart(2, '0')}`;
}

/** Hour and minute from a time input's "HH:MM", or null when it isn't a time. */
export function parseTime(value: string): { hour: number; minute: number } | null {
  const m = /^(\d{1,2}):(\d{2})$/.exec(value.trim());
  if (!m) return null;
  const hour = +m[1];
  const minute = +m[2];
  return hour <= 23 && minute <= 59 ? { hour, minute } : null;
}
