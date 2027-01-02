/** Save an interview as a file any calendar app can open. Returns what went wrong, or nothing. */
import { commands } from './bindings';
import { plainError } from './errors';

export async function saveInterviewFile(application: number): Promise<string> {
  const r = await commands.interviewCalendarFile(application);
  if (r.status !== 'ok') return plainError(r.error).text;
  const url = URL.createObjectURL(new Blob([r.data], { type: 'text/calendar' }));
  const a = document.createElement('a');
  a.href = url;
  a.download = 'interview.ics';
  a.click();
  URL.revokeObjectURL(url);
  return '';
}
